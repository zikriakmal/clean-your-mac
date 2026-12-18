//! The sections listed in the sidebar.

use egui_phosphor::regular as icon;

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Smart,
    Caches,
    Logs,
    Unused,
    Duplicates,
    Disk,
}

impl Tab {
    /// Sidebar order.
    pub const ALL: [Tab; 6] = [
        Tab::Smart,
        Tab::Caches,
        Tab::Logs,
        Tab::Unused,
        Tab::Duplicates,
        Tab::Disk,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Smart => "Smart Scan",
            Tab::Caches => "App Caches",
            Tab::Logs => "Logs",
            Tab::Unused => "Unused Files",
            Tab::Duplicates => "Duplicates",
            Tab::Disk => "Disk Overview",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Tab::Smart => icon::MAGIC_WAND,
            Tab::Caches => icon::DATABASE,
            Tab::Logs => icon::FILE_TEXT,
            Tab::Unused => icon::HOURGLASS,
            Tab::Duplicates => icon::COPY,
            Tab::Disk => icon::HARD_DRIVES,
        }
    }

    /// Sidebar section heading.
    pub fn group(self) -> &'static str {
        match self {
            Tab::Smart => "SMART",
            Tab::Disk => "INSIGHTS",
            _ => "CLEAN UP",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Tab::Smart => {
                "Caches, logs, duplicates and old downloads in one scan. Review the list, then move what you don't need to the Trash."
            }
            Tab::Caches => {
                "Temporary data apps keep in ~/Library/Caches. Safe to remove; apps rebuild it."
            }
            Tab::Logs => "Diagnostic logs in ~/Library/Logs that pile up over time.",
            Tab::Unused => "Files you haven't opened or changed in a long time.",
            Tab::Duplicates => {
                "Files with identical contents. The oldest copy of each is kept; the other copies are pre-selected."
            }
            Tab::Disk => {
                "How full your disk is, and which of your main folders take the most space."
            }
        }
    }
}
