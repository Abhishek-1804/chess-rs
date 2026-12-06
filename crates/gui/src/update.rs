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

/// `"v1.2.3"` or `"1.2.3"` -> (1, 2, 3). Pre-release tags like "1.2.3-rc1" are
/// not offered as updates, so they don't parse.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = s.split('.');
    let v = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    parts.next().is_none().then_some(v)
}

/// Is `latest` a newer version than `current`?
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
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
    parse_version(tag)?;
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
    fn versions_compare_by_number() {
        assert_eq!(parse_version("v0.10.2"), Some((0, 10, 2)));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3-rc1"), None);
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
