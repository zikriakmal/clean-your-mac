//! Talking to macOS: the home folder, the Trash and free disk space.

use std::path::{Path, PathBuf};
use std::process::Command;
use trash::TrashContext;
use trash::macos::{DeleteMethod, TrashContextExtMacos};

/// Below this much free space the menu bar warns and a notification is shown.
pub const LOW_SPACE: u64 = 10 * 1024 * 1024 * 1024;
/// Free space must climb this far back above `LOW_SPACE` before warning again, so a disk
/// hovering around the limit doesn't notify every minute.
const LOW_SPACE_MARGIN: u64 = 2 * 1024 * 1024 * 1024;

/// True when a low-space notification should be shown now. `warned` remembers that one was.
pub fn low_space_alert(available: u64, warned: &mut bool) -> bool {
    if available >= LOW_SPACE + LOW_SPACE_MARGIN {
        *warned = false;
    }
    let alert = available < LOW_SPACE && !*warned;
    *warned |= alert;
    alert
}

/// Shows a macOS notification.
// shortcut: osascript notifications show the Script Editor icon and can't open the app; use
// UNUserNotificationCenter (needs a signed bundle) once the app is signed.
pub fn notify(title: &str, message: &str) {
    let _ = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 2 of argv) with title (item 1 of argv)",
            "-e",
            "end run",
            title,
            message,
        ])
        .spawn();
}

/// Without Full Disk Access macOS hides some folders (Mail, Safari, other apps' data) and
/// scans silently skip them. `protected` is a folder only readable with that access.
pub fn has_full_disk_access(protected: &Path) -> bool {
    !matches!(
        std::fs::read_dir(protected),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied
    )
}

/// Opens System Settings › Privacy & Security › Full Disk Access.
pub fn open_full_disk_access_settings() {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn();
}

/// Opens System Settings › General › Login Items.
pub fn open_login_items_settings() {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
        .spawn();
}

/// Starts a fresh copy of the app once this one has had a second to quit.
pub fn reopen_after_quit() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let bundle = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"));
    Command::new("sh")
        .args(["-c", "sleep 1; exec open -n \"$0\""])
        .arg(bundle.unwrap_or(&exe))
        .spawn()
        .map(drop)
}

/// LaunchAgent that starts the app (hidden) at login. A plain file: no permission prompt.
fn login_agent() -> PathBuf {
    home().join("Library/LaunchAgents/local.clean-your-mac.plist")
}

pub fn opens_at_login() -> bool {
    login_agent().exists()
}

// shortcut: points at the app's current path; moving the app afterwards needs the option toggled again.
pub fn set_open_at_login(on: bool) -> std::io::Result<()> {
    let agent = login_agent();
    if !on {
        return match std::fs::remove_file(&agent) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    let exe = std::env::current_exe()?
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;");
    std::fs::create_dir_all(agent.parent().unwrap_or(&agent))?;
    std::fs::write(
        &agent,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>local.clean-your-mac</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>{}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#,
            START_HIDDEN
        ),
    )
}

/// Hides the whole app, like ⌘H. Unlike hiding only the window, macOS brings a hidden app
/// back by itself when its Dock icon is clicked or it's opened again from Finder.
pub fn hide_app() {
    if let Some(main_thread) = objc2::MainThreadMarker::new() {
        objc2_app_kit::NSApplication::sharedApplication(main_thread).hide(None);
    }
}

pub fn is_app_hidden() -> bool {
    objc2::MainThreadMarker::new()
        .is_some_and(|mtm| objc2_app_kit::NSApplication::sharedApplication(mtm).isHidden())
}

pub fn show_app() {
    if let Some(main_thread) = objc2::MainThreadMarker::new() {
        objc2_app_kit::NSApplication::sharedApplication(main_thread).unhide(None);
    }
}

/// Argument the login item passes, so the app starts hidden instead of over your desktop.
pub const START_HIDDEN: &str = "--hidden";

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()))
}

/// Moves `paths` to the Trash. Returns the paths that failed.
pub fn move_to_trash(paths: &[&Path]) -> Vec<PathBuf> {
    // The native call needs no permission; Finder needs the Automation one, and every file
    // fails if that was declined. Finder can ask for an admin password though, so it gets the rest.
    let mut native = TrashContext::new();
    native.set_delete_method(DeleteMethod::NsFileManager);
    let rest: Vec<&Path> = paths
        .iter()
        .copied()
        .filter(|p| native.delete(p).is_err() && p.exists())
        .collect();
    // One Finder call is far faster than one per file; retry singly only to find the failures.
    if rest.is_empty() || trash::delete_all(&rest).is_ok() {
        return vec![];
    }
    rest.iter()
        .filter(|p| p.exists() && trash::delete(p).is_err())
        .map(|p| p.to_path_buf())
        .collect()
}

/// Permanently deletes everything in the Trash, via Finder (reading ~/.Trash directly needs Full Disk Access).
pub fn empty_trash() -> Result<(), String> {
    let out = Command::new("osascript")
        .args(["-e", "tell application \"Finder\" to empty trash"])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Opens a Finder window with `path` selected.
pub fn reveal_in_finder(path: &Path) {
    let _ = Command::new("open").arg("-R").arg(path).spawn();
}

/// Size of a disk, in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiskSpace {
    pub total: u64,
    pub available: u64,
}

impl DiskSpace {
    /// The disk holding the home folder.
    pub fn of_home() -> Option<Self> {
        Self::of(&home())
    }

    // shortcut: parses `df` instead of calling statvfs (needs libc + unsafe); switch if df output ever proves unreliable.
    fn of(path: &Path) -> Option<Self> {
        let out = Command::new("df").arg("-k").arg(path).output().ok()?;
        Self::parse_df(&String::from_utf8_lossy(&out.stdout))
    }

    /// Reads the second line of `df -k`: name, 1K-blocks, used, available, ...
    fn parse_df(output: &str) -> Option<Self> {
        let cols: Vec<&str> = output.lines().nth(1)?.split_whitespace().collect();
        let kb_to_bytes = |i: usize| cols.get(i)?.parse::<u64>().ok().map(|kb| kb * 1024);
        Some(Self {
            total: kb_to_bytes(1)?,
            available: kb_to_bytes(3)?,
        })
    }

    /// Everything that isn't free, including what macOS itself uses.
    pub fn used(self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    pub fn fraction_used(self) -> f32 {
        self.used() as f32 / self.total.max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_space_alert_fires_once_per_drop() {
        const GB: u64 = 1024 * 1024 * 1024;
        let mut warned = false;
        let alerts: Vec<bool> = [50, 9, 8, 11, 9, 13, 9]
            .map(|gb| low_space_alert(gb * GB, &mut warned))
            .into();
        // 11 GB is above the limit but within the margin, so 9 GB again stays quiet.
        assert_eq!(alerts, [false, true, false, false, false, false, true]);
    }

    #[test]
    fn parses_df_output() {
        let out = "Filesystem   1024-blocks      Used Available Capacity iused     ifree %iused  Mounted on\n\
                   /dev/disk3s5   482797652 379208352  79020656    83% 4703596 790206560    1%   /System/Volumes/Data\n";
        let disk = DiskSpace::parse_df(out).unwrap();
        assert_eq!(
            disk,
            DiskSpace {
                total: 482797652 * 1024,
                available: 79020656 * 1024
            }
        );
        assert_eq!(disk.used(), (482797652 - 79020656) * 1024);
        assert_eq!(DiskSpace::parse_df(""), None);
        assert!(DiskSpace::of_home().is_some());
    }
}
