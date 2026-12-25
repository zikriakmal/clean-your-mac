//! Item in the macOS menu bar (top right): shows free space, and a disk summary when clicked.

use crate::format::format_size;
use crate::system::{self, DiskSpace, LOW_SPACE};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct MenuBar {
    // Kept alive: dropping it removes the item from the menu bar.
    tray: TrayIcon,
    menu: Menu,
    used: MenuItem,
    free: MenuItem,
    total: MenuItem,
    trashed: MenuItem,
    open: MenuItem,
    smart_scan: MenuItem,
    open_at_login: CheckMenuItem,
    weekly_reminder: CheckMenuItem,
    /// Added to the menu once a newer release is found.
    update: Option<MenuItem>,
    quit: MenuItem,
    clicks: Receiver<MenuEvent>,
}

/// What the user picked from the menu.
pub enum MenuAction {
    Open,
    SmartScan,
    ToggleOpenAtLogin,
    ToggleWeeklyReminder,
    Update,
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
        let open_at_login =
            CheckMenuItem::new("Open at Login", true, system::opens_at_login(), None);
        let weekly_reminder = CheckMenuItem::new("Weekly Cleanup Reminder", true, true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::with_items(&[
            &used,
            &free,
            &total,
            &trashed,
            &PredefinedMenuItem::separator(),
            &open,
            &smart_scan,
            &open_at_login,
            &weekly_reminder,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .ok()?;
        let icon = Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height).ok();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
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
            menu,
            used,
            free,
            total,
            trashed,
            open,
            smart_scan,
            open_at_login,
            weekly_reminder,
            update: None,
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
    /// Shows the real login-item state (the click toggles the checkmark even if saving failed).
    pub fn set_open_at_login(&self, on: bool) {
        self.open_at_login.set_checked(on);
    }

    pub fn set_weekly_reminder(&self, on: bool) {
        self.weekly_reminder.set_checked(on);
    }

    /// Adds "Update available: vX" above Open, once.
    pub fn show_update(&mut self, version: &str) {
        if self.update.is_none() {
            let item = MenuItem::new(format!("Update available: v{version}…"), true, None);
            // Index 5: after the four summary lines and their separator.
            if self.menu.insert(&item, 5).is_ok() {
                self.update = Some(item);
            }
        }
    }

    pub fn poll(&self) -> Option<MenuAction> {
        while let Ok(event) = self.clicks.try_recv() {
            if event.id() == self.open.id() {
                return Some(MenuAction::Open);
            }
            if event.id() == self.smart_scan.id() {
                return Some(MenuAction::SmartScan);
            }
            if event.id() == self.open_at_login.id() {
                return Some(MenuAction::ToggleOpenAtLogin);
            }
            if event.id() == self.weekly_reminder.id() {
                return Some(MenuAction::ToggleWeeklyReminder);
            }
            if self.update.as_ref().is_some_and(|u| event.id() == u.id()) {
                return Some(MenuAction::Update);
            }
            if event.id() == self.quit.id() {
                return Some(MenuAction::Quit);
            }
        }
        None
    }
}
