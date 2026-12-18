//! Talking to macOS: the home folder, the Trash and free disk space.

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()))
}

/// Moves `paths` to the Trash through Finder, so "Put Back" works. Returns the paths that failed.
pub fn move_to_trash(paths: &[&Path]) -> Vec<PathBuf> {
    // One Finder call is far faster than one per file; retry singly only to find the failures.
    if trash::delete_all(paths).is_ok() {
        return vec![];
    }
    paths
        .iter()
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
