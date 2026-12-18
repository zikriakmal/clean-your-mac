//! Item in the macOS menu bar (top right): shows free space, and a disk summary when clicked.

use crate::format::format_size;
use crate::system::{DiskSpace, LOW_SPACE};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct MenuBar {
    // Kept alive: dropping it removes the item from the menu bar.
    tray: TrayIcon,
    used: MenuItem,
    free: MenuItem,
    total: MenuItem,
    trashed: MenuItem,
    open: MenuItem,
    smart_scan: MenuItem,
    quit: MenuItem,
    clicks: Receiver<MenuEvent>,
}

/// What the user picked from the menu.
pub enum MenuAction {
    Open,
    SmartScan,
    Quit,
}

impl MenuBar {
    /// Must run on the main thread after the event loop started (eframe's app creator does).
    pub fn new(ctx: &egui::Context, icon: &egui::IconData) -> Option<Self> {
        let used = MenuItem::new("", false, None);
        let free = MenuItem::new("", false, None);
        let total = MenuItem::new("", false, None);
        let trashed = MenuItem::new("", false, None);
        let open = MenuItem::new("Open Clean Your Mac", true, None);
        let smart_scan = MenuItem::new("Smart Scan…", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::with_items(&[
            &used,
            &free,
            &total,
            &trashed,
            &PredefinedMenuItem::separator(),
            &open,
            &smart_scan,
            &quit,
        ])
        .ok()?;
        let icon = Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height).ok();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(icon?)
            .with_tooltip("Clean Your Mac")
            .build()
            .ok()?;

        // Menu clicks arrive while the window may be idle, so wake egui to handle them.
        let (sender, clicks) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        })));

        Some(Self {
            tray,
            used,
            free,
            total,
            trashed,
            open,
            smart_scan,
            quit,
            clicks,
        })
    }

    /// Updates the title ("76 GB free") and the summary lines.
    pub fn update(&self, disk: Option<DiskSpace>, trashed: u64) {
        let Some(disk) = disk else {
            self.tray.set_title(Some("Disk ?"));
            return;
        };
        self.tray.set_title(Some(format!(
            "{}{} free",
            if disk.available < LOW_SPACE {
                "⚠ "
            } else {
                ""
            },
            format_size(disk.available)
        )));
        self.used.set_text(format!(
            "Used: {} ({:.0}%)",
            format_size(disk.used()),
            disk.fraction_used() * 100.0
        ));
        self.free
            .set_text(format!("Free: {}", format_size(disk.available)));
        self.total
            .set_text(format!("Total: {}", format_size(disk.total)));
        self.trashed
            .set_text(format!("Moved to Trash: {}", format_size(trashed)));
    }

    /// The next menu click not handled yet, if any.
    pub fn poll(&self) -> Option<MenuAction> {
        while let Ok(event) = self.clicks.try_recv() {
            if event.id() == self.open.id() {
                return Some(MenuAction::Open);
            }
            if event.id() == self.smart_scan.id() {
                return Some(MenuAction::SmartScan);
            }
            if event.id() == self.quit.id() {
                return Some(MenuAction::Quit);
            }
        }
        None
    }
}
