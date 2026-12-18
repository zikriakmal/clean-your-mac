//! App state and what happens when the user acts. Drawing lives in `views`.

use crate::scan::{self, Item, Progress};
use crate::system::{self, DiskSpace};
use crate::tab::Tab;
use crate::theme;
use crate::views::{self, dialogs::Answer};
use eframe::egui::{self, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, SystemTime};

const READY: &str = "Run a scan to see what can be cleaned.";
const SECS_PER_DAY: u64 = 86_400;
/// Below this window width the sidebar shows icons only.
const COMPACT_WIDTH: f32 = 860.0;

/// A destructive action waiting for the user to confirm it.
#[derive(Clone, Copy)]
enum Confirm {
    TrashSelected,
    EmptyTrash,
}

/// A scan running on a background thread.
struct PendingScan {
    result: Receiver<Vec<Item>>,
    progress: Arc<Progress>,
}

pub struct App {
    tab: Tab,
    /// Results of the last scan, biggest first.
    items: Vec<Item>,
    /// Set while a scan runs on a background thread.
    pending_scan: Option<PendingScan>,
    /// Folder for the Unused Files and Duplicates scans.
    folder: String,
    unused_days: u64,
    status: String,
    disk: Option<DiskSpace>,
    /// Bytes moved to Trash this session.
    trashed: u64,
    confirm: Option<Confirm>,
    /// egui time of this frame, and when the page / scan results last appeared (for entrance animations).
    now: f64,
    page_since: f64,
    results_since: f64,
    /// The app icon, shown at the top of the sidebar.
    logo: Option<egui::TextureHandle>,
}

impl App {
    pub fn new(logo: Option<egui::TextureHandle>) -> Self {
        Self {
            tab: Tab::Caches,
            items: vec![],
            pending_scan: None,
            folder: system::home().join("Downloads").to_string_lossy().into(),
            unused_days: 90,
            status: READY.into(),
            disk: DiskSpace::of_home(),
            trashed: 0,
            confirm: None,
            now: 0.0,
            page_since: 0.0,
            results_since: 0.0,
            logo,
        }
    }
}

impl App {
    fn is_scanning(&self) -> bool {
        self.pending_scan.is_some()
    }

    fn select_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.page_since = self.now;
            self.items.clear();
            self.status = READY.into();
        }
    }

    fn start_scan(&mut self) {
        match self.tab {
            Tab::Caches => self.scan_in_background(scan::app_caches),
            Tab::Logs => self.scan_in_background(scan::logs),
            Tab::Disk => self.scan_in_background(scan::main_folders),
            Tab::Duplicates => {
                let folder = PathBuf::from(&self.folder);
                self.scan_in_background(move |p| scan::duplicates(&folder, p));
            }
            Tab::Unused => {
                let folder = PathBuf::from(&self.folder);
                let cutoff =
                    SystemTime::now() - Duration::from_secs(self.unused_days * SECS_PER_DAY);
                self.scan_in_background(move |p| scan::unused_files(&folder, cutoff, p));
            }
        }
    }

    /// Runs `scan` off the UI thread so the window stays responsive.
    fn scan_in_background(&mut self, scan: impl FnOnce(&Progress) -> Vec<Item> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        let worker_progress = Arc::clone(&progress);
        thread::spawn(move || {
            let mut items = scan(&worker_progress);
            items.sort_by_key(|i| std::cmp::Reverse(i.size));
            let _ = tx.send(items);
        });
        self.pending_scan = Some(PendingScan {
            result: rx,
            progress,
        });
        self.items.clear();
        self.status = "Scanning…".into();
    }

    /// Picks up finished scan results; keeps repainting while waiting.
    fn check_scan_finished(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_scan else {
            return;
        };
        match pending.result.try_recv() {
            Ok(items) => {
                self.status = format!("Scan complete. Found {} items.", items.len());
                self.items = items;
                self.results_since = self.now;
                self.pending_scan = None;
                self.disk = DiskSpace::of_home();
            }
            Err(_) => ctx.request_repaint_after(Duration::from_millis(100)),
        }
    }

    /// Moves selected items to Trash. Items that fail stay in the list.
    fn trash_selected(&mut self) {
        let selected: Vec<&Path> = self
            .items
            .iter()
            .filter(|i| i.selected)
            .map(|i| i.path.as_path())
            .collect();
        let failed = system::move_to_trash(&selected);

        let mut moved = 0;
        self.items.retain(|item| {
            let keep = !item.selected || failed.contains(&item.path);
            if !keep {
                moved += item.size;
            }
            keep
        });
        self.trashed += moved;
        self.disk = DiskSpace::of_home();
        self.status = if failed.is_empty() {
            "Moved to Trash. ✔".into()
        } else {
            format!(
                "{} item(s) could not be moved (still listed).",
                failed.len()
            )
        };
    }

    fn empty_trash(&mut self) {
        self.status = match system::empty_trash() {
            Ok(()) => {
                self.trashed = 0;
                "Trash emptied. ✔".into()
            }
            Err(e) => format!("Could not empty the Trash: {e}"),
        };
        self.disk = DiskSpace::of_home();
    }

    /// Shows the pending confirmation and runs the action if the user agrees.
    fn confirm_dialog(&mut self, ctx: &egui::Context, action: Confirm) {
        let (title, message, yes) = match action {
            Confirm::TrashSelected => {
                let selected: Vec<u64> =
                    self.items.iter().filter(|i| i.selected).map(|i| i.size).collect();
                let mut message = format!(
                    "Move {} item(s) ({}) to the Trash? You can restore them with Put Back in Finder.",
                    selected.len(),
                    views::format_size(selected.iter().sum())
                );
                let lost = groups_with_every_copy_selected(&self.items);
                if lost > 0 {
                    message += &format!(
                        "\n\n⚠ Every copy is selected for {lost} file(s), so no copy of them will be left outside the Trash."
                    );
                }
                ("Move to Trash?", message, "Move to Trash")
            }
            Confirm::EmptyTrash => (
                "Empty Trash?",
                "Permanently delete everything in the Trash, including files trashed outside this app? This can't be undone.".into(),
                "Empty Trash",
            ),
        };
        match views::dialogs::confirm(ctx, title, &message, yes) {
            Answer::Waiting => {}
            Answer::No => self.confirm = None,
            Answer::Yes => {
                self.confirm = None;
                match action {
                    Confirm::TrashSelected => self.trash_selected(),
                    Confirm::EmptyTrash => self.empty_trash(),
                }
            }
        }
    }

    fn main_area(&mut self, ui: &mut egui::Ui, busy: bool) {
        // New page: fade in while sliding up a little.
        let page = views::entrance(ui.ctx(), self.page_since);
        ui.set_opacity(page);
        ui.add_space((1.0 - page) * 14.0);

        views::header(ui, self.tab);
        match self.tab {
            Tab::Disk => {
                if views::disk::overview(ui, self.disk, self.trashed, busy, page) {
                    self.confirm = Some(Confirm::EmptyTrash);
                }
            }
            Tab::Unused => views::controls::folder_options(
                ui,
                &mut self.folder,
                Some(&mut self.unused_days),
                busy,
            ),
            Tab::Duplicates => views::controls::folder_options(ui, &mut self.folder, None, busy),
            Tab::Caches | Tab::Logs => {}
        }
        let progress = self.pending_scan.as_ref().map(|s| s.progress.snapshot());
        if views::controls::scan_bar(ui, progress, &self.status) {
            self.start_scan();
        }

        if self.items.is_empty() {
            if !busy {
                views::empty_state(ui);
            }
            return;
        }

        // New results: fade in, numbers count up, bars grow.
        let results = views::entrance(ui.ctx(), self.results_since);
        ui.multiply_opacity(results);
        if self.tab == Tab::Disk {
            views::disk::breakdown(ui, &self.items, self.disk, results);
        } else {
            views::results::summary(ui, &self.items, results);
            views::results::list(ui, &mut self.items);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.now = ui.ctx().input(|i| i.time);
        self.check_scan_finished(ui.ctx());
        let busy = self.is_scanning();
        let compact = ui.ctx().content_rect().width() < COMPACT_WIDTH;
        let margin = if compact { 16 } else { 24 };

        egui::Panel::left("nav")
            .exact_size(if compact { 68.0 } else { 210.0 })
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::SIDEBAR)
                    .inner_margin(if compact { 10 } else { 16 }),
            )
            .show(ui, |ui| {
                if let Some(tab) =
                    views::sidebar::show(ui, self.tab, busy, compact, self.logo.as_ref())
                {
                    self.select_tab(tab);
                }
            });

        // Disk Overview is read-only, so it never gets the Trash bar.
        if !self.items.is_empty() && self.tab != Tab::Disk {
            egui::Panel::bottom("actions")
                .frame(
                    Frame::new()
                        .fill(theme::SIDEBAR)
                        .inner_margin(egui::Margin::symmetric(margin, 12)),
                )
                .show(ui, |ui| {
                    if views::results::action_bar(ui, &mut self.items) {
                        self.confirm = Some(Confirm::TrashSelected);
                    }
                });
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::BACKGROUND).inner_margin(margin))
            .show(ui, |ui| self.main_area(ui, busy));

        if let Some(action) = self.confirm {
            self.confirm_dialog(&ui.ctx().clone(), action);
        }
    }
}

/// Number of duplicate groups where every copy is selected, i.e. nothing would be kept.
fn groups_with_every_copy_selected(items: &[Item]) -> usize {
    let mut all_selected: std::collections::HashMap<usize, bool> = Default::default();
    for item in items {
        if let Some(group) = item.group {
            *all_selected.entry(group).or_insert(true) &= item.selected;
        }
    }
    all_selected.values().filter(|&&all| all).count()
}
