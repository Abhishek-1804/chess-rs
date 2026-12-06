//! "A new version is out" notice.
//!
//! On start the app asks GitHub for the latest published release of this
//! project (one small HTTPS request, nothing stored). If it is newer than the
//! running version, the app shows a notice with a link to the download page.
//! It never downloads or installs anything itself.
//!
//! Turn it off with `--no-update-check` or `CHESS_RS_NO_UPDATE_CHECK=1`.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

/// The version of this build, e.g. "0.1.0".
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Environment variable that turns the check off (any non-empty value).
pub const DISABLE_ENV: &str = "CHESS_RS_NO_UPDATE_CHECK";

/// The project's page, from `Cargo.toml` (`https://github.com/<owner>/<repo>`).
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

const TIMEOUT: Duration = Duration::from_secs(8);

/// A published release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// "0.2.0" (without the leading "v" of the tag).
    pub version: String,
    /// The release's download page.
    pub url: String,
}

/// Is the update check turned off by the environment?
pub fn disabled_by_env() -> bool {
    std::env::var_os(DISABLE_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}

/// A Semantic Versioning (semver.org) version: MAJOR.MINOR.PATCH with an
/// optional pre-release part, e.g. `1.2.3` or `1.2.3-rc.1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Dot-separated pre-release identifiers ("rc.1" -> ["rc", "1"]); empty for a release.
    pub pre: Vec<String>,
}

impl Version {
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

/// Parse `"v1.2.3"`, `"1.2.3"` or `"1.2.3-rc.1"`. Build metadata (`+...`) is ignored.
pub fn parse_version(s: &str) -> Option<Version> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let s = s.split_once('+').map_or(s, |(v, _)| v);
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let num = |p: &str| -> Option<u64> {
        // No leading zeros, as semver requires.
        if p.is_empty() || (p.len() > 1 && p.starts_with('0')) { None } else { p.parse().ok() }
    };
    let mut parts = core.split('.');
    let (major, minor, patch) = (num(parts.next()?)?, num(parts.next()?)?, num(parts.next()?)?);
    if parts.next().is_some() {
        return None;
    }
    let pre: Vec<String> = match pre {
        Some(p) => {
            let ids: Vec<String> = p.split('.').map(str::to_string).collect();
            let valid = |id: &String| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            if !ids.iter().all(valid) {
                return None;
            }
            ids
        }
        None => Vec::new(),
    };
    Some(Version { major, minor, patch, pre })
}

impl Ord for Version {
    /// Semver precedence: numbers first; a pre-release comes before its release;
    /// pre-release identifiers compare numerically when numeric, else as text, and
    /// numeric ones come first.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        let core = (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch));
        if core != Equal {
            return core;
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => return Equal,
            (true, false) => return Greater,
            (false, true) => return Less,
            _ => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let ord = match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(x), Ok(y)) => x.cmp(&y),
                (Ok(_), Err(_)) => Less,
                (Err(_), Ok(_)) => Greater,
                _ => a.cmp(b),
            };
            if ord != Equal {
                return ord;
            }
        }
        self.pre.len().cmp(&other.pre.len())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Should `latest` be offered to someone running `current`? Only a newer, final
/// (not pre-release) version is.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => !l.is_prerelease() && l > c,
        _ => false,
    }
}

/// The GitHub API address of the latest release.
fn latest_release_api() -> String {
    let path = REPOSITORY.trim_end_matches('/').trim_start_matches("https://github.com/");
    format!("https://api.github.com/repos/{path}/releases/latest")
}

/// Read the GitHub API's answer. `None` if it isn't a usable release.
pub fn parse_release(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = v["tag_name"].as_str()?;
    if parse_version(tag)?.is_prerelease() {
        return None;
    }
    Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        url: v["html_url"].as_str().map_or_else(|| format!("{REPOSITORY}/releases/latest"), str::to_string),
    })
}

/// Ask GitHub for the latest release. `Ok(None)`: there is no published
/// release yet.
pub fn fetch_latest() -> Result<Option<Release>, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let tls = iroh::tls::CaTlsConfig::embedded()
            .client_config(iroh::tls::default_provider())
            .map_err(|e| e.to_string())?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .user_agent(concat!("chess-rs/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .get(latest_release_api())
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("could not reach GitHub: {e}"))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(format!("GitHub answered {}", resp.status()));
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;
        Ok(parse_release(&body))
    })
}

/// A release newer than this build, if there is one.
pub fn newer_release() -> Result<Option<Release>, String> {
    Ok(fetch_latest()?.filter(|r| is_newer(&r.version, CURRENT)))
}

/// Check in the background. The receiver gets one answer: a newer release, or
/// nothing (no update, no network, or any error: the app stays quiet).
pub fn check_in_background() -> Receiver<Option<Release>> {
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
        let _ = tx.send(newer_release().ok().flatten());
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_follow_semver() {
        let v = parse_version("v0.10.2").unwrap();
        assert_eq!((v.major, v.minor, v.patch, v.is_prerelease()), (0, 10, 2, false));
        assert_eq!(parse_version("1.2.3-rc.1").unwrap().pre, ["rc", "1"]);
        assert_eq!(parse_version("1.2.3+build.5"), parse_version("1.2.3"));
        for bad in ["1.2", "1.2.3.4", "01.2.3", "1.2.3-", "1.2.3-rc..1", "x.y.z", ""] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
        // The precedence example from semver.org, in order.
        let order = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        for w in order.windows(2) {
            assert!(parse_version(w[0]) < parse_version(w[1]), "{} < {}", w[0], w[1]);
        }
        // Someone on a test version hears about the final release; test versions are never offered.
        assert!(is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.3.0-rc.1", "0.2.0"));
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"), "compared as numbers, not text");
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
    }

    #[test]
    fn reads_githubs_answer() {
        let json = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/o/r/releases/tag/v0.2.0","draft":false,"prerelease":false,"assets":[]}"#;
        assert_eq!(
            parse_release(json),
            Some(Release { version: "0.2.0".into(), url: "https://github.com/o/r/releases/tag/v0.2.0".into() })
        );
        assert_eq!(parse_release(r#"{"tag_name":"v0.3.0","prerelease":true}"#), None);
        assert_eq!(parse_release(r#"{"tag_name":"v0.3.0-rc.1","prerelease":false}"#), None);
        assert_eq!(parse_release(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_release("not json"), None);
        assert!(latest_release_api().starts_with("https://api.github.com/repos/"));
        assert!(latest_release_api().ends_with("/chess-rs/releases/latest"));
    }

    /// Talks to the real GitHub. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn asks_github() {
        let r = fetch_latest().expect("GitHub reachable");
        if let Some(r) = r {
            assert!(parse_version(&r.version).is_some(), "{r:?}");
        }
    }
}
