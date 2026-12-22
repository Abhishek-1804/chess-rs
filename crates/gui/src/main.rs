//! chess-rs: play chess against a fast engine.

use std::process::ExitCode;

use chess_rs::library::GameLibrary;
use chess_rs::selfplay::{SelfPlay, generate};
use chess_rs::{AppConfig, ChessApp, Mode, SidePick, Tab, default_games_dir};

const USAGE: &str = "\
chess-rs — play chess against a multi-threaded alpha-beta engine

USAGE:
  chess-rs [OPTIONS]                 open the game
  chess-rs selfplay [SELFPLAY OPTS]  play bot-vs-bot games headlessly into the games folder
  chess-rs online host|join ...      play someone over the internet from the terminal
                                     (chess-rs online --help for details)

OPTIONS:
  -d, --depth <N>      Bot search depth in plies (1-40)            [default: 12]
                       Strength: depth 1 ≈ 1300 Elo, 4 ≈ 1650, 6 ≈ 2000, 8 ≈ 2400,
                       12 ≈ 2750
                       (chess-rs --elo lists every depth)
  -c, --color <C>      Your side: white | black | random           [default: white]
  -m, --mode <M>       human-vs-bot | bot-vs-bot | human-vs-human | online
                                                                   [default: human-vs-bot]
  -t, --threads <N>    Search threads                              [default: all cores]
      --hash <MB>      Transposition table size in MiB             [default: 1024]
      --fen <FEN>      Start from a custom position
      --clock <TC>     Play with a clock: minutes+seconds per move, e.g. 3+2, 10, 15+10;
                       or off for none                  [default: your last choice]
      --games-dir <P>  Where games are saved    [default: see SAVED GAMES below]
      --no-games       Do not save games
      --no-sounds      Start with move sounds off (this run only)
      --no-update-check  Don't ask GitHub whether a newer version is out
                       (or set CHESS_RS_NO_UPDATE_CHECK=1)
      --review-depth <N>  Search depth for Game Review (1-40)   [default: 14]
      --elo            List the estimated Elo of every depth
  -V, --version        Show the version
  -h, --help           Show this help

SELFPLAY OPTS:
      --games <N>      Number of games                             [default: 6]
  -d, --depth <N>      Search depth for both sides                 [default: 4]
  -t, --threads <N>    Search threads                              [default: all cores]
      --games-dir <P>  Output folder              [default: the games folder]

SAVED GAMES:
  Games are saved as PGN files in your user folder:
    Linux    ~/.local/share/chess-rs/games
    macOS    ~/Library/Application Support/chess-rs/games
    Windows  %APPDATA%\\chess-rs\\data\\games
  Set CHESS_RS_DATA_DIR=<folder> to use <folder>/games instead.
  Your preferences (board options, clock) are kept in settings.json next to
  the games folder.
";

fn parse_args() -> Result<AppConfig, String> {
    let mut cfg = AppConfig {
        games_dir: Some(default_games_dir()),
        settings: Some(chess_rs::settings::default_settings_path()),
        check_updates: !chess_rs::update::disabled_by_env(),
        ..AppConfig::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                std::process::exit(0);
            }
            "-d" | "--depth" => {
                cfg.depth = val("--depth")?.parse().map_err(|_| "depth must be a number")?;
                if !(1..=chess_rs::app::MAX_DEPTH).contains(&cfg.depth) {
                    return Err(format!("depth must be between 1 and {}", chess_rs::app::MAX_DEPTH));
                }
            }
            "-c" | "--color" => {
                cfg.side = SidePick::parse(&val("--color")?)?;
                cfg.start_tab = Tab::Play;
            }
            "-m" | "--mode" => {
                cfg.mode = Mode::parse(&val("--mode")?)?;
                cfg.start_tab = Tab::Play;
            }
            "-t" | "--threads" => cfg.threads = val("--threads")?.parse().map_err(|_| "threads must be a number")?,
            "--hash" => cfg.hash_mb = val("--hash")?.parse().map_err(|_| "hash must be a number (MiB)")?,
            "--fen" => {
                cfg.fen = Some(val("--fen")?);
                cfg.start_tab = Tab::Play;
            }
            "--clock" => {
                let v = val("--clock")?;
                cfg.time_control = Some(match v.to_lowercase().as_str() {
                    "off" | "none" | "no" => None,
                    _ => Some(chess_rs::clock::TimeControl::parse(&v).map_err(|e| format!("--clock: {e}"))?),
                });
            }
            "--games-dir" => cfg.games_dir = Some(val("--games-dir")?.into()),
            "--no-games" => cfg.games_dir = None,
            "--no-sounds" => cfg.sounds = false,
            "--no-update-check" => cfg.check_updates = false,
            "--review-depth" => {
                cfg.review_depth = val("--review-depth")?.parse().map_err(|_| "review depth must be a number")?
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if cfg.threads > chess_rs::MAX_THREADS {
        return Err(format!("threads can be at most {}", chess_rs::MAX_THREADS));
    }
    if cfg.hash_mb > chess_rs::MAX_HASH_MB {
        return Err(format!("hash can be at most {} (MiB)", chess_rs::MAX_HASH_MB));
    }
    if let Some(f) = &cfg.fen {
        chess_engine::Position::from_fen(f).map_err(|e| format!("invalid --fen: {e}"))?;
    }
    Ok(cfg)
}

fn selfplay(args: &[String]) -> Result<(), String> {
    let mut cfg = SelfPlay {
        games: 6,
        depth: 4,
        threads: chess_engine::default_threads(),
        seed: chess_rs::Rng::from_time().next_u64(),
    };
    let mut dir = default_games_dir();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut num = |name: &str| -> Result<u64, String> {
            it.next().ok_or(format!("{name} needs a value"))?.parse().map_err(|_| format!("{name} must be a number"))
        };
        match a.as_str() {
            "--games" => cfg.games = num("--games")? as usize,
            "-d" | "--depth" => cfg.depth = num("--depth")?.clamp(1, 40) as u32,
            "-t" | "--threads" => cfg.threads = num("--threads")?.max(1) as usize,
            "--games-dir" => dir = it.next().ok_or("--games-dir needs a value")?.into(),
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown selfplay argument '{other}'")),
        }
    }
    let lib = GameLibrary::new(&dir);
    println!("Playing {} games at depth {} into {}", cfg.games, cfg.depth, dir.display());
    generate(&lib, &cfg, |i, path, summary| {
        println!("  game {}: {summary} -> {}", i + 1, path.file_name().unwrap_or_default().to_string_lossy());
    })
    .map_err(|e| e.to_string())?;
    println!("Done. Open the Games tab in chess-rs to browse and review them.");
    Ok(())
}

/// On Windows, chess-rs is a console program so that `--help`, `online` and `selfplay`
/// work in a terminal. When it is started by double-clicking, Windows opens a console
/// window just for it; close that window so only the game shows.
#[cfg(windows)]
fn hide_console_if_double_clicked() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut ids = [0u32; 2];
    // SAFETY: plain Win32 calls; `ids` outlives the call and its length is passed.
    unsafe {
        // Only this process attached to the console: nobody else (no shell) is using it.
        if GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) == 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn hide_console_if_double_clicked() {}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--elo") {
        use std::io::Write;
        let mut out = String::from("depth  estimated Elo\n");
        for d in 1..=chess_rs::app::MAX_DEPTH {
            out += &format!("{d:>5}  {}\n", chess_rs::app::strength_label(d).trim_start_matches("≈ "));
        }
        let _ = std::io::stdout().write_all(out.as_bytes()); // ignore a closed pipe (| head)
        return ExitCode::SUCCESS;
    }
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("chess-rs {}", chess_rs::update::CURRENT);
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("online") {
        return match chess_rs::online_cli::run(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().map(String::as_str) == Some("selfplay") {
        return match selfplay(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}\n\n{USAGE}");
                ExitCode::FAILURE
            }
        };
    }
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    hide_console_if_double_clicked();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("chess-rs")
        .with_app_id("chess-rs")
        .with_inner_size([1180.0, 820.0])
        .with_min_inner_size([760.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result =
        eframe::run_native("chess-rs", options, Box::new(move |cc| Ok(Box::new(ChessApp::new(&cc.egui_ctx, cfg)))));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
