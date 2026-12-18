//! Checks GitHub for a newer release. The app is unsigned, so nothing else would tell users.

use std::process::Command;

pub const RELEASES_URL: &str = "https://github.com/zikriakmal/clean-your-mac/releases/latest";
const API_URL: &str = "https://api.github.com/repos/zikriakmal/clean-your-mac/releases/latest";

/// The latest release's version ("0.2.0") when it's newer than this build; None when up to date
/// or offline. Blocks for up to 10 s, so call it off the UI thread.
pub fn newer_release() -> Option<String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "10", API_URL])
        .output()
        .ok()?;
    let latest = tag_name(&String::from_utf8_lossy(&out.stdout))?;
    is_newer(&latest, env!("CARGO_PKG_VERSION")).then_some(latest)
}

// shortcut: finds "tag_name" by text instead of parsing JSON; use serde_json if more fields are needed.
fn tag_name(json: &str) -> Option<String> {
    let value = json.split("\"tag_name\"").nth(1)?.split('"').nth(1)?;
    Some(value.trim_start_matches('v').to_string())
}

/// Plain X.Y.Z only; anything else (e.g. "0.3.0-beta") never counts as newer.
fn is_newer(latest: &str, current: &str) -> bool {
    let parts = |v: &str| {
        v.split('.')
            .map(|p| p.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()
    };
    matches!((parts(latest), parts(current)), (Some(l), Some(c)) if l > c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tag_and_compares_versions() {
        let json = r#"{"url":"x","tag_name": "v0.10.0","name":"Clean Your Mac v0.10.0"}"#;
        assert_eq!(tag_name(json).as_deref(), Some("0.10.0"));
        assert_eq!(tag_name("Not Found"), None);
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(!is_newer("0.2.0-beta", "0.1.1"));
    }
}
