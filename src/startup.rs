//! What apps have set to start by themselves: launchd's agent and daemon files.

use crate::system::home;
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct StartupItem {
    /// launchd's name for it, like `com.google.GoogleUpdater.wake`.
    pub label: String,
    /// The app it belongs to, or `label` when that isn't known.
    pub name: String,
    /// Second line: `label`, or the program when `label` is already the name.
    pub detail: String,
    pub path: PathBuf,
    pub enabled: bool,
    /// Set up for this account only, so it can be switched here without an admin password.
    pub mine: bool,
}

/// Every startup item outside macOS itself: yours first, then by name.
pub fn startup_items() -> Vec<StartupItem> {
    let off = launchctl(&["print-disabled", &domain()])
        .map(|out| disabled_labels(&out))
        .unwrap_or_default();
    let mut items = items_in(&home().join("Library/LaunchAgents"), true, &off);
    items.extend(items_in(Path::new("/Library/LaunchAgents"), false, &off));
    // Daemons belong to the system, which this account's off switches don't reach.
    let daemons = Path::new("/Library/LaunchDaemons");
    items.extend(items_in(daemons, false, &HashSet::new()));
    items.sort_by_key(|i| (!i.mine, i.name.to_lowercase()));
    items
}

/// Lets `item` start by itself or not, from the next login on; what runs now keeps running.
pub fn set_enabled(item: &StartupItem, on: bool) -> Result<(), String> {
    let action = if on { "enable" } else { "disable" };
    launchctl(&[action, &format!("{}/{}", domain(), item.label)]).map(drop)
}

/// launchd's name for this user's login session.
fn domain() -> String {
    format!("gui/{}", fs::metadata(home()).map_or(0, |m| m.uid()))
}

fn launchctl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("launchctl")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Reads `print-disabled` lines like `"com.example.agent" => disabled`.
fn disabled_labels(output: &str) -> HashSet<String> {
    output
        .lines()
        .filter_map(|line| line.trim().strip_suffix(" => disabled"))
        .map(|label| label.trim_matches('"').to_string())
        .collect()
}

// shortcut: a `Disabled` key inside the file itself is ignored; read it if an item ever shows
// as on while macOS keeps it off.
fn items_in(dir: &Path, mine: bool, off: &HashSet<String>) -> Vec<StartupItem> {
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    files
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "plist"))
        .filter_map(|path| {
            // Some updaters leave empty files behind; without a label nothing starts.
            let label = plist_value(&path, "Label")?;
            // This app's own switch is "Open at Login" in the menu bar.
            if label == "local.clean-your-mac" {
                return None;
            }
            let program = plist_value(&path, "Program")
                .or_else(|| plist_value(&path, "ProgramArguments.0"))
                .unwrap_or_default();
            let (name, detail) = match app_of(&program) {
                Some(app) => (app, label.clone()),
                None => (label.clone(), program),
            };
            Some(StartupItem {
                name,
                detail,
                enabled: !off.contains(&label),
                label,
                path,
                mine,
            })
        })
        .collect()
}

fn plist_value(plist: &Path, key: &str) -> Option<String> {
    let out = Command::new("plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(plist)
        .output()
        .ok()?;
    let value = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !value.is_empty()).then_some(value)
}

/// "OneDrive" for /Applications/OneDrive.app/Contents/StandaloneUpdater.app/…
fn app_of(program: &str) -> Option<String> {
    let app = Path::new(program)
        .components()
        .map(|c| Path::new(c.as_os_str()))
        .find(|c| c.extension().is_some_and(|e| e == "app"))?;
    Some(app.file_stem()?.to_string_lossy().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_startup_files() {
        let dir = std::env::temp_dir().join(format!("cym-startup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let plist = |body: &str| format!("<plist version=\"1.0\"><dict>{body}</dict></plist>");
        let agent = |label: &str, program: &str| {
            plist(&format!(
                "<key>Label</key><string>{label}</string><key>ProgramArguments</key>\
                 <array><string>{program}</string></array>"
            ))
        };
        let updater = "/Applications/Big.app/Contents/Updater.app/Contents/MacOS/Updater";
        fs::write(dir.join("a.plist"), agent("com.big.updater", updater)).unwrap();
        fs::write(
            dir.join("b.plist"),
            agent("org.tool", "/usr/local/bin/tool"),
        )
        .unwrap();
        fs::write(dir.join("empty.plist"), plist("")).unwrap();
        fs::write(dir.join("me.plist"), agent("local.clean-your-mac", "/x")).unwrap();
        fs::write(dir.join("notes.txt"), "").unwrap();

        let off = disabled_labels(
            "\tdisabled services = {\n\t\t\"org.tool\" => disabled\n\t\t\"com.big.updater\" => enabled\n\t}\n",
        );
        let mut items = items_in(&dir, true, &off);
        items.sort_by_key(|i| i.label.clone());
        let found: Vec<_> = items.iter().map(|i| (i.name.as_str(), i.enabled)).collect();
        assert_eq!(found, [("Big", true), ("org.tool", false)]);
        assert_eq!(items[1].detail, "/usr/local/bin/tool");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Run with `cargo test -- --ignored`: it switches this app's own login item off and on.
    #[test]
    #[ignore]
    fn macos_remembers_the_switch() {
        let item = StartupItem {
            label: "local.clean-your-mac".into(),
            name: String::new(),
            detail: String::new(),
            path: PathBuf::new(),
            enabled: true,
            mine: true,
        };
        let is_off = || {
            let out = launchctl(&["print-disabled", &domain()]).unwrap();
            disabled_labels(&out).contains(&item.label)
        };
        set_enabled(&item, false).unwrap();
        let off = is_off();
        set_enabled(&item, true).unwrap();
        assert!(off && !is_off());
    }
}
