//! Removing chess-rs from this computer: the program and chess-cli, the
//! app-menu entry and icon on Linux, what the one-line installers added
//! (Start-menu entry on Windows, the copies on macOS), saved games and settings.
//!
//! [`plan`] works out what to delete without touching anything (so it can be
//! shown first and tested); [`run`] deletes it. Only files chess-rs put there
//! are removed: folders go only when they are empty afterwards.

use std::path::{Path, PathBuf};

/// Where chess-rs keeps its files on this computer.
#[derive(Clone, Debug, Default)]
pub struct DataFiles {
    /// The saved-games folder.
    pub games_dir: Option<PathBuf>,
    /// The settings file.
    pub settings: Option<PathBuf>,
    /// Linux: the data folder that holds `applications/` and `icons/`
    /// (`$XDG_DATA_HOME`, usually `~/.local/share`), where `install.sh` put the
    /// app-menu entry and icon.
    pub share_dir: Option<PathBuf>,
    /// Where the one-line installers (`install.sh`, `install.ps1` at the top
    /// of the repository) may have put things. Missing ones are skipped.
    pub installed: Vec<PathBuf>,
}

impl DataFiles {
    /// The places this computer's chess-rs uses.
    pub fn this_computer() -> Self {
        DataFiles {
            games_dir: Some(crate::default_games_dir()),
            settings: Some(crate::settings::default_settings_path()),
            share_dir: linux_share_dir(),
            installed: installer_files(),
        }
    }
}

/// What the one-line installers add outside the program's own folder:
/// on macOS chess-rs.app (in /Applications or ~/Applications) and chess-cli in
/// ~/.local/bin; on Windows the Start-menu entry. (On Linux the installer is
/// the package's `install.sh`, found through the app-menu entry instead.)
pub fn installer_files() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        let mut v = vec![PathBuf::from("/Applications/chess-rs.app")];
        if let Some(home) = home {
            v.push(home.join("Applications/chess-rs.app"));
            v.push(home.join(".local/bin/chess-cli"));
        }
        v
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\chess-rs.lnk"))
            .into_iter()
            .collect()
    } else {
        Vec::new()
    }
}

/// Linux: where `install.sh` puts the app-menu entry and icon
/// (`$XDG_DATA_HOME`, or `~/.local/share`). `None` on other systems.
pub fn linux_share_dir() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// What uninstalling will delete.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Files to delete.
    pub files: Vec<PathBuf>,
    /// A macOS app bundle (a folder) to delete.
    pub bundle: Option<PathBuf>,
    /// Folders to delete afterwards, in order, if they are empty by then.
    pub dirs: Vec<PathBuf>,
    /// How many saved games are among the files.
    pub games: usize,
    /// Why the program itself stays, when it does.
    pub note: Option<String>,
    /// The running program (Windows can only delete it once it has exited).
    pub running: PathBuf,
}

impl Plan {
    /// Everything that will go, files and the app bundle, for showing the user.
    pub fn items(&self) -> Vec<PathBuf> {
        self.bundle.iter().chain(self.files.iter()).cloned().collect()
    }
}

/// The result of [`run`].
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub removed: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
    /// Windows: these go a moment after chess-rs exits.
    pub after_exit: Vec<PathBuf>,
}

const EXE: &str = std::env::consts::EXE_SUFFIX;

fn program(name: &str) -> String {
    format!("{name}{EXE}")
}

/// Files that come with a download, deleted when the program runs from the
/// unpacked download folder (`chess-rs-<version>-<system>`).
const PACKAGE_FILES: [&str; 6] =
    ["README.txt", "LICENSE", "THIRD-PARTY-LICENSES.txt", "install.sh", "chess-rs.desktop", "chess-rs.png"];

/// Is `dir` a Cargo build folder (`target/release`)? Then this is a
/// development build, and the program files are left alone.
fn is_dev_build(dir: &Path) -> bool {
    dir.join(".fingerprint").is_dir() || (dir.join("deps").is_dir() && dir.join("build").is_dir())
}

fn named(p: &Path, name: &str) -> bool {
    p.file_name().is_some_and(|n| n == name)
}

/// Work out what uninstalling deletes. `exe` is the running program (chess-rs
/// or chess-cli). With `keep_games`, saved games stay.
pub fn plan(exe: &Path, data: &DataFiles, keep_games: bool) -> Plan {
    let exe = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let mut plan = Plan { running: exe.clone(), ..Plan::default() };
    fn add_file(plan: &mut Plan, p: PathBuf) {
        if p.is_file() && !plan.files.contains(&p) {
            plan.files.push(p);
        }
    }

    // ---- the program ----
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
    if let Some(bundle) = bundle.filter(|_| named(&dir, "MacOS")) {
        // macOS: chess-rs.app, and chess-cli if it was copied next to it.
        if let Some(parent) = bundle.parent() {
            add_file(&mut plan, parent.join("chess-cli"));
        }
        plan.bundle = Some(bundle);
    } else if is_dev_build(&dir) {
        plan.note = Some(format!(
            "This is a development build ({}), so the program files stay; delete the build folder yourself.",
            dir.display()
        ));
    } else {
        for name in ["chess-rs", "chess-cli"] {
            add_file(&mut plan, dir.join(program(name)));
        }
        if dir.file_name().is_some_and(|n| n.to_string_lossy().starts_with("chess-rs")) {
            for name in PACKAGE_FILES {
                add_file(&mut plan, dir.join(name));
            }
            plan.dirs.push(dir.clone());
        }
    }

    // ---- what the one-line installers added ----
    for p in &data.installed {
        if p.extension().is_some_and(|e| e == "app") {
            let p = p.canonicalize().unwrap_or_else(|_| p.clone());
            if p.join("Contents/MacOS").is_dir() && plan.bundle.is_none() {
                plan.bundle = Some(p);
            }
        } else {
            add_file(&mut plan, p.clone());
        }
    }

    // ---- Linux app-menu entry and icon, and the copy install.sh made ----
    if let Some(share) = &data.share_dir {
        let entry = share.join("applications/chess-rs.desktop");
        if let Ok(text) = std::fs::read_to_string(&entry) {
            let exec = text.lines().find_map(|l| l.strip_prefix("Exec=")).map(|e| PathBuf::from(e.trim()));
            if let Some(installed) = exec.filter(|p| p.is_absolute() && named(p, "chess-rs")) {
                add_file(&mut plan, installed.clone());
                if let Some(bin) = installed.parent() {
                    add_file(&mut plan, bin.join("chess-cli"));
                }
            }
            add_file(&mut plan, entry);
        }
        add_file(&mut plan, share.join("icons/hicolor/512x512/apps/chess-rs.png"));
    }

    // ---- saved games and settings ----
    let mut data_dirs: Vec<PathBuf> = Vec::new();
    if let Some(games) = &data.games_dir {
        if !keep_games {
            let mut pgns: Vec<PathBuf> = std::fs::read_dir(games)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgn")))
                .collect();
            pgns.sort();
            plan.games = pgns.len();
            for p in pgns {
                add_file(&mut plan, p);
            }
            plan.dirs.push(games.clone());
        }
        data_dirs.extend(games.parent().map(Path::to_path_buf));
    }
    if let Some(settings) = &data.settings {
        add_file(&mut plan, settings.clone());
        data_dirs.extend(settings.parent().map(Path::to_path_buf));
    }
    // The data folder itself, and on Windows its `chess-rs` parent (…\chess-rs\data).
    for d in data_dirs {
        let mut at = Some(d.as_path());
        while let Some(p) = at {
            let ours = named(p, "chess-rs") || (named(p, "data") && p.parent().is_some_and(|q| named(q, "chess-rs")));
            if !ours {
                break;
            }
            if !plan.dirs.iter().any(|x| x == p) {
                plan.dirs.push(p.to_path_buf());
            }
            at = p.parent();
        }
    }
    plan
}

/// Delete what `plan` lists. Folders are only removed when empty.
pub fn run(plan: &Plan) -> Report {
    let mut report = Report::default();
    for f in &plan.files {
        if cfg!(windows) && *f == plan.running {
            report.after_exit.push(f.clone());
            continue;
        }
        match std::fs::remove_file(f) {
            Ok(()) => report.removed.push(f.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => report.failed.push((f.clone(), e.to_string())),
        }
    }
    if let Some(b) = &plan.bundle {
        match std::fs::remove_dir_all(b) {
            Ok(()) => report.removed.push(b.clone()),
            Err(e) => report.failed.push((b.clone(), e.to_string())),
        }
    }
    for d in &plan.dirs {
        // Not empty (something else lives there) or already gone: leave it.
        if std::fs::remove_dir(d).is_ok() {
            report.removed.push(d.clone());
        } else if cfg!(windows) && !report.after_exit.is_empty() {
            report.after_exit.push(d.clone());
        }
    }
    if !report.after_exit.is_empty() {
        delete_after_exit(&report.after_exit);
    }
    report
}

/// Windows won't delete a running program: ask a hidden command prompt to
/// delete it (and then its empty folders) a couple of seconds after we exit.
#[cfg(windows)]
fn delete_after_exit(paths: &[PathBuf]) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut script = String::from("ping 127.0.0.1 -n 3 > NUL");
    for p in paths {
        let cmd = if p.is_dir() { "rmdir" } else { "del /F /Q" };
        script.push_str(&format!(" & {cmd} \"{}\"", p.display()));
    }
    let _ =
        std::process::Command::new("cmd").raw_arg(format!("/C \"{script}\"")).creation_flags(CREATE_NO_WINDOW).spawn();
}

#[cfg(not(windows))]
fn delete_after_exit(_paths: &[PathBuf]) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chess-rs-uninstall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "x").unwrap();
    }

    #[test]
    fn a_download_folder_is_planned_whole_on_every_system() {
        let root = tmp("package");
        let pkg = root.join("chess-rs-0.1.0-any");
        for f in [program("chess-rs"), program("chess-cli"), "README.txt".into(), "mine.txt".into()] {
            touch(&pkg.join(f));
        }
        let p = plan(&pkg.join(program("chess-cli")), &DataFiles::default(), false);
        let pkg = pkg.canonicalize().unwrap();
        for f in [program("chess-rs"), program("chess-cli"), "README.txt".into()] {
            assert!(p.files.contains(&pkg.join(&f)), "{f} is missing in {p:?}");
        }
        assert!(!p.files.contains(&pkg.join("mine.txt")));
        assert_eq!(p.running, pkg.join(program("chess-cli")), "Windows deletes this one after exit");
        assert_eq!(p.dirs, [pkg]);
        let _ = fs::remove_dir_all(&root);
    }

    // Linux program names have no .exe, so Windows wouldn't recognise these files.
    #[cfg(not(windows))]
    #[test]
    fn removes_an_installed_linux_copy_and_only_ours() {
        let root = tmp("linux");
        // The unpacked download, run from where it was unpacked.
        let pkg = root.join("Downloads/chess-rs-0.1.0-linux-x86_64");
        for f in PACKAGE_FILES.iter().chain(&["chess-rs", "chess-cli"]) {
            touch(&pkg.join(f));
        }
        // What install.sh copied, next to someone else's program.
        let bin = root.join("bin");
        for f in ["chess-rs", "chess-cli", "other-tool"] {
            touch(&bin.join(f));
        }
        let share = root.join("share");
        touch(&share.join("applications/chess-rs.desktop"));
        fs::write(
            share.join("applications/chess-rs.desktop"),
            format!("[Desktop Entry]\nName=chess-rs\nExec={}\n", bin.join("chess-rs").display()),
        )
        .unwrap();
        touch(&share.join("applications/other.desktop"));
        touch(&share.join("icons/hicolor/512x512/apps/chess-rs.png"));
        // Saved games and settings.
        let data = share.join("chess-rs");
        touch(&data.join("games/a.pgn"));
        touch(&data.join("games/b.pgn"));
        touch(&data.join("settings.json"));
        let files = DataFiles {
            games_dir: Some(data.join("games")),
            settings: Some(data.join("settings.json")),
            share_dir: Some(share.clone()),
            installed: Vec::new(),
        };

        let p = plan(&pkg.join("chess-rs"), &files, false);
        assert_eq!(p.games, 2);
        assert_eq!(p.note, None);
        let items = p.items();
        assert!(items.contains(&bin.join("chess-rs")) && items.contains(&bin.join("chess-cli")));
        assert!(!items.iter().any(|i| i.ends_with("other-tool") || i.ends_with("other.desktop")));
        let kept = plan(&pkg.join("chess-rs"), &files, true);
        assert_eq!(kept.games, 0);
        assert!(!kept.items().iter().any(|i| i.extension().is_some_and(|e| e == "pgn")));

        let report = run(&p);
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(!pkg.exists(), "the download folder is empty, so it goes too");
        assert!(!bin.join("chess-rs").exists() && !bin.join("chess-cli").exists());
        assert!(bin.join("other-tool").exists(), "someone else's file stays");
        assert!(share.join("applications/other.desktop").exists());
        assert!(!share.join("applications/chess-rs.desktop").exists());
        assert!(!share.join("icons/hicolor/512x512/apps/chess-rs.png").exists());
        assert!(!data.exists(), "games, settings and the data folder are gone");
        assert!(share.join("icons/hicolor/512x512/apps").exists(), "shared folders stay");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn folders_with_other_files_stay() {
        let root = tmp("keep");
        let data = root.join("chess-rs");
        touch(&data.join("games/a.pgn"));
        touch(&data.join("games/notes.txt"));
        let files = DataFiles { games_dir: Some(data.join("games")), ..DataFiles::default() };
        let p = plan(&root.join("elsewhere/chess-rs"), &files, false);
        assert_eq!(p.games, 1);
        run(&p);
        assert!(!data.join("games/a.pgn").exists());
        assert!(data.join("games/notes.txt").exists(), "only games are deleted");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn development_builds_and_mac_apps() {
        let root = tmp("dev");
        let target = root.join("target/release");
        fs::create_dir_all(target.join(".fingerprint")).unwrap();
        touch(&target.join("chess-rs"));
        let p = plan(&target.join("chess-rs"), &DataFiles::default(), false);
        assert!(p.note.is_some() && p.files.is_empty(), "{p:?}");

        let app = root.join("Applications/chess-rs.app");
        touch(&app.join("Contents/MacOS/chess-rs"));
        touch(&app.join("Contents/Info.plist"));
        touch(&root.join("Applications/chess-cli"));
        let p = plan(&app.join("Contents/MacOS/chess-rs"), &DataFiles::default(), false);
        let app = app.canonicalize().unwrap();
        assert_eq!(p.bundle.as_ref(), Some(&app));
        run(&p);
        assert!(!app.exists() && !root.join("Applications/chess-cli").exists());
        assert!(root.join("Applications").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn what_the_one_line_installers_added() {
        // macOS: chess-cli in ~/.local/bin is the one running; the app is in Applications.
        let root = tmp("installer");
        let app = root.join("Applications/chess-rs.app");
        touch(&app.join("Contents/MacOS/chess-rs"));
        let bin = root.join(".local/bin");
        touch(&bin.join("chess-cli"));
        touch(&bin.join("other-tool"));
        let menu = root.join("Start Menu/Programs/chess-rs.lnk");
        touch(&menu);
        let files = DataFiles {
            installed: vec![app.clone(), root.join("elsewhere/chess-rs.app"), bin.join("chess-cli"), menu.clone()],
            ..DataFiles::default()
        };
        let p = plan(&bin.join("chess-cli"), &files, false);
        assert_eq!(p.bundle, Some(app.canonicalize().unwrap()), "{p:?}");
        run(&p);
        assert!(!app.exists() && !bin.join("chess-cli").exists() && !menu.exists());
        assert!(bin.join("other-tool").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
