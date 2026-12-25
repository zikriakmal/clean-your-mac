//! App state and what happens when the user acts. Drawing lives in `pages` and `components`.

use crate::components::animation::{entrance, vertical_gradient};
use crate::components::dialog::{self, Answer};
use crate::components::empty_state::empty_state;
use crate::components::page_header::page_header;
use crate::components::side_nav::{NavItem, SideNav};
use crate::devtools::{self, Tool};
use crate::format::format_size;
use crate::menu_bar::{MenuAction, MenuBar};
use crate::pages::uninstaller::DetailClick;
use crate::pages::{
    self,
    scan_controls::{AccessClick, ScanClick, Setting},
};
use crate::scan::{self, Item, Progress};
use crate::startup::{self, StartupItem};
use crate::system::{self, DiskSpace};
use crate::tab::Tab;
use crate::theme;
use crate::uninstall;
use crate::update;
use eframe::egui::{self, Frame};
use egui_phosphor::regular as icon;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const READY: &str = "Run a scan to see what can be cleaned.";
const SECS_PER_DAY: u64 = 86_400;
const REMINDER_EVERY_SECS: u64 = 7 * SECS_PER_DAY;
/// Less than this isn't worth a weekly reminder.
const REMINDER_MIN: u64 = 500 * 1024 * 1024;
/// Below this window width the sidebar shows icons only.
const COMPACT_WIDTH: f32 = 860.0;
/// Height of the transparent title bar. It still takes the clicks (for dragging and the
/// traffic lights), so content starts below it.
const TITLE_BAR: i8 = 28;
/// How often the menu bar's disk numbers are re-read.
const MENU_BAR_REFRESH_SECS: f64 = 60.0;
/// The app can stay open for days in the menu bar, so look for a new release daily.
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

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

/// Permanent deletions running on a background thread.
struct PendingDelete {
    result: Receiver<Vec<(PathBuf, Result<(), String>)>>,
    /// What went wrong with the items that went to the Trash, shown when this is done.
    problem: Option<String>,
}

pub struct App {
    tab: Tab,
    /// Results of the last scan, biggest first.
    items: Vec<Item>,
    /// Set while a scan runs on a background thread.
    pending_scan: Option<PendingScan>,
    pending_delete: Option<PendingDelete>,
    /// Folders opened in Disk Overview, outermost first, each with the list it was opened from.
    disk_trail: Vec<(PathBuf, Vec<Item>)>,
    startup_items: Vec<StartupItem>,
    startup_loader: Option<Receiver<Vec<StartupItem>>>,
    /// Folder for the Unused Files and Duplicates scans.
    folder: String,
    unused_days: u64,
    /// Where Developer Junk looks for projects, and where Large Files looks.
    projects_folder: String,
    large_folder: String,
    large_min_mb: u64,
    /// Installed apps with sizes (measured when the Uninstaller first opens), the search text,
    /// and the app being looked at; while it's set, `items` holds that app and its leftovers.
    apps: Vec<Item>,
    app_filter: String,
    uninstall_app: Option<PathBuf>,
    app_icons: HashMap<PathBuf, egui::TextureHandle>,
    /// Icons being drawn on a background thread.
    icon_loader: Option<Receiver<Vec<(PathBuf, egui::ColorImage)>>>,
    /// Whether that app is running, and when that was last checked.
    app_running: bool,
    app_running_at: f64,
    /// Checked at launch, before every scan and while the banner shows; it explains what's missed without it.
    full_disk_access: bool,
    /// Readable only with Full Disk Access: ~/Library/Safari, protected on every Mac.
    protected_folder: PathBuf,
    access_checked_at: f64,
    /// Whether to say weekly how much can be cleaned, and when that last happened (Unix time).
    weekly_reminder: bool,
    reminded_at: u64,
    reminder_scan: Option<Receiver<u64>>,
    /// Set once the low-space notification was shown, until space recovers.
    low_space_warned: bool,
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
    menu_bar: Option<MenuBar>,
    /// What the menu bar shows now, and when the disk was last read for it.
    menu_bar_shown: Option<(Option<DiskSpace>, u64)>,
    /// Wall clock: egui's clock stops while the window is minimized.
    disk_read_at: Instant,
    /// A newer release's version, once found.
    update: Option<String>,
    update_check: Option<Receiver<Option<String>>>,
    update_checked_at: Option<Instant>,
    /// Started by the login item. eframe shows the window only after its first frames, which
    /// unhides the app, so the hide is repeated for the first 3 s.
    pub hide_on_start: bool,
    /// Set by the menu bar's Quit, so closing really quits instead of minimizing.
    quitting: bool,
    #[cfg(debug_assertions)]
    shot: Option<crate::devshot::Shot>,
}

impl App {
    pub fn new(logo: Option<egui::TextureHandle>, menu_bar: Option<MenuBar>) -> Self {
        let protected_folder = system::home().join("Library/Safari");
        Self {
            tab: Tab::Smart,
            items: vec![],
            pending_scan: None,
            pending_delete: None,
            disk_trail: vec![],
            startup_items: vec![],
            startup_loader: None,
            folder: system::home().join("Downloads").to_string_lossy().into(),
            unused_days: 90,
            projects_folder: system::home().to_string_lossy().into(),
            large_folder: system::home().to_string_lossy().into(),
            large_min_mb: 500,
            apps: vec![],
            app_filter: String::new(),
            uninstall_app: None,
            app_icons: HashMap::new(),
            icon_loader: None,
            app_running: false,
            app_running_at: f64::NEG_INFINITY,
            weekly_reminder: true,
            reminded_at: unix_now(),
            reminder_scan: None,
            low_space_warned: false,
            full_disk_access: system::has_full_disk_access(&protected_folder),
            protected_folder,
            access_checked_at: 0.0,
            status: READY.into(),
            disk: DiskSpace::of_home(),
            trashed: 0,
            confirm: None,
            now: 0.0,
            page_since: 0.0,
            results_since: 0.0,
            logo,
            menu_bar,
            menu_bar_shown: None,
            disk_read_at: Instant::now(),
            update: None,
            update_check: None,
            update_checked_at: None,
            quitting: false,
            hide_on_start: false,
            #[cfg(debug_assertions)]
            shot: crate::devshot::Shot::from_env(),
        }
    }
}

/// Settings kept between launches (eframe saves them, and the window size, on quit and every 30 s).
impl App {
    pub fn restore(&mut self, storage: &dyn eframe::Storage) {
        let number = |key| storage.get_string(key).and_then(|v| v.parse().ok());
        for (key, value) in [
            ("folder", &mut self.folder),
            ("projects_folder", &mut self.projects_folder),
            ("large_folder", &mut self.large_folder),
        ] {
            if let Some(saved) = storage.get_string(key) {
                *value = saved;
            }
        }
        self.unused_days = number("unused_days").unwrap_or(self.unused_days);
        self.large_min_mb = number("large_min_mb").unwrap_or(self.large_min_mb);
        self.reminded_at = number("reminded_at").unwrap_or(self.reminded_at);
        self.weekly_reminder = storage.get_string("weekly_reminder").as_deref() != Some("false");
        if let Some(menu_bar) = &self.menu_bar {
            menu_bar.set_weekly_reminder(self.weekly_reminder);
        }
    }

    fn store(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string("folder", self.folder.clone());
        storage.set_string("projects_folder", self.projects_folder.clone());
        storage.set_string("large_folder", self.large_folder.clone());
        storage.set_string("unused_days", self.unused_days.to_string());
        storage.set_string("large_min_mb", self.large_min_mb.to_string());
        storage.set_string("reminded_at", self.reminded_at.to_string());
        storage.set_string("weekly_reminder", self.weekly_reminder.to_string());
    }
}

impl App {
    fn is_scanning(&self) -> bool {
        self.pending_scan.is_some()
    }

    /// Scanning or deleting; either way the results can't be acted on yet.
    fn is_busy(&self) -> bool {
        self.is_scanning() || self.pending_delete.is_some()
    }

    fn select_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.page_since = self.now;
            self.items.clear();
            self.disk_trail.clear();
            self.status = READY.into();
            if tab == Tab::Uninstall && self.apps.is_empty() {
                self.start_scan();
            }
            if tab == Tab::Startup {
                self.load_startup_items();
            }
        }
    }

    fn start_scan(&mut self) {
        self.full_disk_access = system::has_full_disk_access(&self.protected_folder);
        let cutoff = SystemTime::now() - Duration::from_secs(self.unused_days * SECS_PER_DAY);
        match self.tab {
            Tab::Smart => {
                let downloads = system::home().join("Downloads");
                self.scan_in_background(move |p| scan::smart_scan(&downloads, cutoff, p));
            }
            Tab::Caches => self.scan_in_background(scan::app_caches),
            Tab::Logs => self.scan_in_background(scan::logs),
            Tab::Disk => match self.disk_trail.last().map(|(folder, _)| folder.clone()) {
                None => self.scan_in_background(scan::main_folders),
                Some(folder) => self.scan_in_background(move |p| scan::folder_contents(&folder, p)),
            },
            Tab::Startup => self.load_startup_items(),
            Tab::Duplicates => {
                let folder = PathBuf::from(&self.folder);
                self.scan_in_background(move |p| scan::duplicates(&folder, p));
            }
            Tab::Unused => {
                let folder = PathBuf::from(&self.folder);
                self.scan_in_background(move |p| scan::unused_files(&folder, cutoff, p));
            }
            Tab::DevJunk => {
                let folder = PathBuf::from(&self.projects_folder);
                self.scan_in_background(move |p| scan::developer_junk(&folder, cutoff, p));
            }
            Tab::LargeFiles => {
                let folder = PathBuf::from(&self.large_folder);
                let min_size = self.large_min_mb * 1024 * 1024;
                self.scan_in_background(move |p| scan::large_files(&folder, min_size, p));
            }
            Tab::Uninstall => match self.uninstall_app.clone() {
                None => self.scan_in_background(uninstall::installed_apps),
                Some(app) => {
                    self.scan_in_background(move |p| uninstall::app_with_leftovers(&app, p))
                }
            },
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

    /// Stops the running scan; its thread notices the flag and quits early.
    fn cancel_scan(&mut self) {
        if let Some(scan) = self.pending_scan.take() {
            scan.progress.cancel();
        }
        self.leave_folder();
        self.status = "Scan cancelled.".into();
    }

    /// Looks inside a folder on Disk Overview, keeping the current list for Back.
    fn open_folder(&mut self, folder: PathBuf) {
        self.disk_trail
            .push((folder, std::mem::take(&mut self.items)));
        self.start_scan();
    }

    /// Back to the list the current folder was opened from, if any.
    fn leave_folder(&mut self) {
        if let Some((_, items)) = self.disk_trail.pop() {
            self.items = items;
            self.results_since = self.now;
            self.status = format!("{} items.", self.items.len());
        }
    }

    /// Reads the startup items off the UI thread: it runs a macOS tool per file.
    fn load_startup_items(&mut self) {
        let (send, receive) = mpsc::channel();
        thread::spawn(move || send.send(startup::startup_items()));
        self.startup_loader = Some(receive);
        self.status = "Reading startup items…".into();
    }

    fn check_startup_loaded(&mut self, ctx: &egui::Context) {
        let Some(loader) = &self.startup_loader else {
            return;
        };
        match loader.try_recv() {
            Ok(items) => {
                self.startup_loader = None;
                if self.tab == Tab::Startup {
                    let on = items.iter().filter(|i| i.enabled).count();
                    self.status = format!("{} startup items, {on} turned on.", items.len());
                }
                self.startup_items = items;
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(mpsc::TryRecvError::Disconnected) => self.startup_loader = None,
        }
    }

    fn toggle_startup_item(&mut self, index: usize) {
        let item = &mut self.startup_items[index];
        let on = !item.enabled;
        self.status = match startup::set_enabled(item, on) {
            Ok(()) => {
                item.enabled = on;
                let state = if on { "on" } else { "off" };
                format!("{} is {state} from your next login.", item.name)
            }
            Err(e) => format!("Could not change {}: {e}", item.name),
        };
    }

    /// Picks up finished scan results; keeps repainting while waiting.
    fn check_scan_finished(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_scan else {
            return;
        };
        match pending.result.try_recv() {
            Ok(apps) if self.tab == Tab::Uninstall && self.uninstall_app.is_none() => {
                self.status = format!("{} apps. Click one to see what it left behind.", apps.len());
                let missing: Vec<PathBuf> = apps
                    .iter()
                    .map(|a| a.path.clone())
                    .filter(|p| !self.app_icons.contains_key(p))
                    .collect();
                if !missing.is_empty() {
                    let (send, receive) = mpsc::channel();
                    thread::spawn(move || send.send(uninstall::app_icons(&missing)));
                    self.icon_loader = Some(receive);
                }
                self.apps = apps;
                self.results_since = self.now;
                self.pending_scan = None;
            }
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

    /// Moves selected items to the Trash, then deletes the ones only their own tool can remove
    /// on a background thread. Items that fail stay in the list.
    fn trash_selected(&mut self) {
        let selected = || self.items.iter().filter(|i| i.selected);
        let deletions: Vec<(PathBuf, Tool)> = selected()
            .filter_map(|i| Some((i.path.clone(), i.tool.clone()?)))
            .collect();
        let (running, mut paths): (Vec<PathBuf>, Vec<PathBuf>) = selected()
            .filter(|i| i.tool.is_none())
            .map(|i| i.path.clone())
            .partition(|path| devtools::is_running_emulator(path));
        paths.extend(paths.clone().iter().filter_map(|p| devtools::avd_ini(p)));

        let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
        let mut failed = system::move_to_trash(&paths);
        failed.extend(running.iter().cloned());

        let mut moved = 0;
        self.items.retain(|item| {
            let keep = !item.selected || item.tool.is_some() || failed.contains(&item.path);
            if !keep {
                moved += item.size;
            }
            keep
        });
        self.trashed += moved;
        if self.tab == Tab::Uninstall && failed.is_empty() {
            self.apps.retain(|app| app.path.exists());
            self.uninstall_app = None;
            self.items.clear();
        }
        self.disk = DiskSpace::of_home();
        let problem = if !running.is_empty() {
            Some("An Android emulator is open. Close it first, then try again.".to_string())
        } else if !failed.is_empty() {
            let count = failed.len();
            Some(format!(
                "{count} item(s) could not be moved (still listed)."
            ))
        } else {
            None
        };
        if deletions.is_empty() {
            self.status = problem.unwrap_or("Moved to Trash.".into());
            return;
        }
        self.status = format!("Deleting {} item(s) permanently…", deletions.len());
        let (send, result) = mpsc::channel();
        thread::spawn(move || {
            let results = deletions
                .into_iter()
                .map(|(path, tool)| (path, tool.delete()));
            send.send(results.collect())
        });
        self.pending_delete = Some(PendingDelete { result, problem });
    }

    /// Takes permanently deleted items off the list, and shows why any of them failed.
    fn check_delete_finished(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_delete else {
            return;
        };
        let results = match pending.result.try_recv() {
            Ok(results) => results,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => vec![],
        };
        let mut problem = self.pending_delete.take().and_then(|p| p.problem);
        for (path, result) in results {
            match result {
                Ok(()) => self.items.retain(|i| i.path != path),
                Err(e) => {
                    let item = self.items.iter().find(|i| i.path == path);
                    let name = item.map(Item::name).unwrap_or_default();
                    problem = Some(format!("Could not delete {name}: {e}"));
                }
            }
        }
        self.disk = DiskSpace::of_home();
        self.status = problem.unwrap_or("Done. Deleted permanently.".into());
    }

    fn empty_trash(&mut self) {
        self.status = match system::empty_trash() {
            Ok(()) => {
                self.trashed = 0;
                "Trash emptied.".into()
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
                    "Move {} item(s) ({}) to the Trash? They stay there until you empty it.",
                    selected.len(),
                    format_size(selected.iter().sum())
                );
                if let Some(app) = &self.uninstall_app
                    && self.app_running
                {
                    message += &format!(
                        "\n\n{} {} is still running. It keeps running from the Trash until you quit it.",
                        icon::WARNING,
                        uninstall::app_name(app)
                    );
                }
                let lost = groups_with_every_copy_selected(&self.items);
                if lost > 0 {
                    message += &format!(
                        "\n\n{} Every copy is selected for {lost} file(s), so no copy of them will be left outside the Trash.",
                        icon::WARNING
                    );
                }
                let permanent: Vec<String> = self
                    .items
                    .iter()
                    .filter(|i| i.selected && i.tool.is_some())
                    .map(|i| format!("{} ({})", i.name(), format_size(i.size)))
                    .collect();
                if permanent.is_empty() {
                    ("Move to Trash?", message, "Move to Trash")
                } else {
                    let trashed = selected.len() - permanent.len();
                    ("Delete permanently?", permanent_message(&permanent, trashed), "Delete")
                }
            }
            Confirm::EmptyTrash => (
                "Empty Trash?",
                "Permanently delete everything in the Trash, including files trashed outside this app? This can't be undone.".into(),
                "Empty Trash",
            ),
        };
        match dialog::confirm(ctx, title, &message, yes) {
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

    /// Turns icons drawn in the background into textures.
    fn check_icons_loaded(&mut self, ctx: &egui::Context) {
        let Some(loader) = &self.icon_loader else {
            return;
        };
        match loader.try_recv() {
            Ok(icons) => {
                for (path, image) in icons {
                    let texture = ctx.load_texture(
                        path.to_string_lossy(),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.app_icons.insert(path, texture);
                }
                self.icon_loader = None;
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(mpsc::TryRecvError::Disconnected) => self.icon_loader = None,
        }
    }

    /// Looks for a newer release at launch and then daily, off the UI thread.
    fn check_for_update(&mut self, ctx: &egui::Context) {
        if let Some(check) = &self.update_check
            && let Ok(found) = check.try_recv()
        {
            if let Some(version) = &found
                && let Some(menu_bar) = &mut self.menu_bar
            {
                menu_bar.show_update(version);
            }
            self.update = found.or(self.update.take());
            self.update_check = None;
        }
        if self
            .update_checked_at
            .is_none_or(|at| at.elapsed() >= UPDATE_CHECK_EVERY)
        {
            let (send, receive) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = send.send(update::newer_release());
                ctx.request_repaint();
            });
            self.update_check = Some(receive);
            self.update_checked_at = Some(Instant::now());
        }
    }

    /// Keeps the menu bar's numbers fresh, warns when space runs low, checks for updates, and
    /// handles the menu's items. Runs from `logic`, so also while the window is minimized.
    fn drive_menu_bar(&mut self, ctx: &egui::Context) {
        let Some(action) = self.menu_bar.as_ref().map(MenuBar::poll) else {
            return;
        };
        match action {
            Some(action @ (MenuAction::Open | MenuAction::SmartScan)) => {
                system::show_app();
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                if matches!(action, MenuAction::SmartScan) && !self.is_busy() {
                    self.select_tab(Tab::Smart);
                    self.start_scan();
                }
            }
            Some(MenuAction::ToggleOpenAtLogin) => {
                let _ = system::set_open_at_login(!system::opens_at_login());
                if let Some(menu_bar) = &self.menu_bar {
                    menu_bar.set_open_at_login(system::opens_at_login());
                }
            }
            Some(MenuAction::ToggleWeeklyReminder) => {
                self.weekly_reminder = !self.weekly_reminder;
                // Counts from now, so turning it on doesn't start a scan right away.
                self.reminded_at = unix_now();
                if let Some(menu_bar) = &self.menu_bar {
                    menu_bar.set_weekly_reminder(self.weekly_reminder);
                }
            }
            Some(MenuAction::Update) => ctx.open_url(egui::OpenUrl::new_tab(update::RELEASES_URL)),
            Some(MenuAction::Quit) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
        if self.disk_read_at.elapsed().as_secs_f64() >= MENU_BAR_REFRESH_SECS {
            self.disk = DiskSpace::of_home();
            self.disk_read_at = Instant::now();
        }
        self.check_for_update(ctx);
        self.drive_weekly_reminder(ctx);
        if let Some(disk) = self.disk
            && system::low_space_alert(disk.available, &mut self.low_space_warned)
        {
            system::notify(
                "Your disk is almost full",
                &format!(
                    "Only {} free. Run Smart Scan from the menu bar to clean up.",
                    format_size(disk.available)
                ),
            );
        }
        let shown = Some((self.disk, self.trashed));
        if let Some(menu_bar) = &self.menu_bar
            && self.menu_bar_shown != shown
        {
            menu_bar.update(self.disk, self.trashed);
            self.menu_bar_shown = shown;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(MENU_BAR_REFRESH_SECS));
    }

    /// Once a week, measures caches and logs in the background and says how much can go.
    /// Never removes anything.
    fn drive_weekly_reminder(&mut self, ctx: &egui::Context) {
        if let Some(scan) = &self.reminder_scan
            && let Ok(size) = scan.try_recv()
        {
            self.reminder_scan = None;
            if size >= REMINDER_MIN && self.weekly_reminder {
                system::notify(
                    &format!("{} can be cleaned", format_size(size)),
                    "Run Smart Scan from the menu bar to review it. Nothing was removed.",
                );
            }
        }
        if self.weekly_reminder && reminder_due(self.reminded_at, unix_now()) {
            self.reminded_at = unix_now();
            let (send, receive) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = send.send(scan::safe_to_clean(&Progress::default()));
                ctx.request_repaint();
            });
            self.reminder_scan = Some(receive);
        }
    }

    /// Debug only: sets up the page asked for by `CYM_*` env vars, then saves a screenshot.
    #[cfg(debug_assertions)]
    fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(mut shot) = self.shot.take() else {
            return;
        };
        if shot.frames == 0 {
            if let Some(tab) = shot.tab {
                self.select_tab(tab);
            }
            if let Some(folder) = shot.folder.clone() {
                if self.tab == Tab::Disk {
                    self.disk_trail.push((PathBuf::from(&folder), vec![]));
                }
                self.projects_folder = folder.clone();
                self.folder = folder;
            }
            self.uninstall_app = shot.app.clone().map(PathBuf::from);
            if shot.scan {
                self.start_scan();
            }
        }
        let settled = !self.is_busy()
            && self.startup_loader.is_none()
            && self.now - self.page_since.max(self.results_since) > 1.0;
        shot.tick(ctx, settled);
        self.shot = Some(shot);
    }

    fn main_area(&mut self, ui: &mut egui::Ui, busy: bool) {
        // New page: fade in while sliding up a little.
        let page = entrance(ui.ctx(), self.page_since);
        ui.set_opacity(page);
        ui.add_space((1.0 - page) * 14.0);

        let tab = self.tab;
        let (scan_click, empty_trash) =
            page_header(ui, tab.icon(), tab.title(), tab.description(), |ui| {
                if tab == Tab::Startup {
                    if pages::startup::settings_button(ui) {
                        system::open_login_items_settings();
                    }
                    return (None, false);
                }
                let scanning = self.is_scanning();
                let scan = pages::scan_controls::scan_button(ui, scanning, !busy);
                let empty = tab == Tab::Disk && pages::disk::empty_trash_button(ui, busy);
                (scan, empty)
            });
        match scan_click {
            Some(ScanClick::Start) => self.start_scan(),
            Some(ScanClick::Cancel) => self.cancel_scan(),
            None => {}
        }
        if empty_trash {
            self.confirm = Some(Confirm::EmptyTrash);
        }

        match tab {
            Tab::Disk => match self.disk_trail.last() {
                None => pages::disk::overview(ui, self.disk, self.trashed, page),
                Some((folder, _)) => {
                    if pages::disk::trail(ui, folder, busy) {
                        self.leave_folder();
                    }
                }
            },
            Tab::Unused => pages::scan_controls::folder_options(
                ui,
                &mut self.folder,
                Some(Setting::DaysUnused(&mut self.unused_days)),
                busy,
            ),
            Tab::Duplicates => {
                pages::scan_controls::folder_options(ui, &mut self.folder, None, busy)
            }
            Tab::DevJunk => pages::scan_controls::folder_options(
                ui,
                &mut self.projects_folder,
                Some(Setting::DaysUnused(&mut self.unused_days)),
                busy,
            ),
            Tab::LargeFiles => pages::scan_controls::folder_options(
                ui,
                &mut self.large_folder,
                Some(Setting::MinSizeMb(&mut self.large_min_mb)),
                busy,
            ),
            Tab::Uninstall => {
                if let Some(app) = self.uninstall_app.clone() {
                    // `ps` is cheap but not free; once a second is plenty to notice a quit.
                    if self.now - self.app_running_at >= 1.0 {
                        self.app_running = uninstall::is_running(&app);
                        self.app_running_at = self.now;
                    }
                    if self.app_running {
                        ui.ctx().request_repaint_after(Duration::from_secs(1));
                    }
                    match pages::uninstaller::detail_header(ui, &app, self.app_running, busy) {
                        Some(DetailClick::Back) => {
                            self.uninstall_app = None;
                            self.items.clear();
                            self.status = READY.into();
                        }
                        Some(DetailClick::Quit) => uninstall::quit(&app),
                        None => {}
                    }
                }
            }
            Tab::Smart | Tab::Caches | Tab::Logs | Tab::Startup => {}
        }
        if !self.full_disk_access && !matches!(tab, Tab::Disk | Tab::Startup) {
            // Access is switched on in System Settings, so look again while the banner shows.
            if self.now - self.access_checked_at >= 1.0 {
                self.full_disk_access = system::has_full_disk_access(&self.protected_folder);
                self.access_checked_at = self.now;
            }
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            match pages::scan_controls::full_disk_access_banner(ui) {
                Some(AccessClick::OpenSettings) => system::open_full_disk_access_settings(),
                // Closing the window only hides the app, so a real restart needs its own button.
                Some(AccessClick::Reopen) => match system::reopen_after_quit() {
                    Ok(()) => {
                        self.quitting = true;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.status = format!("Could not reopen the app: {e}"),
                },
                None => {}
            }
        }
        let progress = self.pending_scan.as_ref().map(|s| s.progress.snapshot());
        pages::scan_controls::status(ui, progress, &self.status);

        if tab == Tab::Startup {
            if let Some(index) = pages::startup::list(ui, &self.startup_items) {
                self.toggle_startup_item(index);
            }
            return;
        }
        if tab == Tab::Uninstall && self.uninstall_app.is_none() {
            if !self.apps.is_empty() {
                let apps = entrance(ui.ctx(), self.results_since);
                ui.multiply_opacity(apps);
                if let Some(app) = pages::uninstaller::app_list(
                    ui,
                    &self.apps,
                    &self.app_icons,
                    &mut self.app_filter,
                ) && !busy
                {
                    self.uninstall_app = Some(app);
                    self.start_scan();
                }
            }
            return;
        }
        if self.items.is_empty() {
            if !busy && !self.disk_trail.is_empty() {
                empty_state(
                    ui,
                    icon::FOLDER_OPEN,
                    "Nothing to see here",
                    "The folder is empty, or macOS keeps it hidden from the app.",
                );
            } else if !busy {
                empty_state(
                    ui,
                    icon::SPARKLE,
                    "Nothing to show yet",
                    "Press Scan to look for things you can clean up.",
                );
            }
            return;
        }

        // New results: fade in, numbers count up, bars grow.
        let results = entrance(ui.ctx(), self.results_since);
        ui.multiply_opacity(results);
        if tab == Tab::Disk {
            let opened = pages::disk::breakdown(ui, &self.items, self.disk, results);
            if let Some(folder) = opened
                && !busy
            {
                self.open_folder(folder);
            }
        } else {
            if tab == Tab::Smart {
                pages::cleanup::smart_summary(ui, &self.items, results);
            } else {
                pages::cleanup::summary(ui, &self.items, results);
            }
            ui.add_enabled_ui(!busy, |ui| pages::cleanup::list(ui, &mut self.items));
        }
    }
}

impl eframe::App for App {
    /// Runs before every frame and also while the window is minimized.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // With the menu bar item, closing the window hides the app instead of quitting, so the
        // menu bar keeps working; the Dock icon brings it back. ⌘Q and the menu's Quit still quit.
        if self.hide_on_start {
            if self.disk_read_at.elapsed() > Duration::from_secs(3) {
                self.hide_on_start = false;
            } else {
                if !system::is_app_hidden() {
                    system::hide_app();
                }
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        if self.menu_bar.is_some()
            && !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            system::hide_app();
        }
        self.drive_menu_bar(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.store(storage);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.now = ui.ctx().input(|i| i.time);
        self.check_scan_finished(ui.ctx());
        self.check_icons_loaded(ui.ctx());
        self.check_startup_loaded(ui.ctx());
        self.check_delete_finished(ui.ctx());
        #[cfg(debug_assertions)]
        self.drive_screenshot(ui.ctx());
        let busy = self.is_busy();
        let compact = ui.ctx().content_rect().width() < COMPACT_WIDTH;
        let margin = if compact { 16 } else { 24 };

        egui::Panel::left("nav")
            .exact_size(if compact { 68.0 } else { 210.0 })
            .resizable(false)
            .frame(Frame::new().fill(theme::SIDEBAR).inner_margin({
                let side = if compact { 10 } else { 16 };
                egui::Margin {
                    top: side + TITLE_BAR,
                    ..egui::Margin::same(side)
                }
            }))
            .show(ui, |ui| {
                let items = Tab::ALL.map(|t| NavItem {
                    icon: t.icon(),
                    label: t.title(),
                    group: t.group(),
                });
                let clicked = SideNav {
                    title: "Clean Your Mac",
                    subtitle: "Free up disk space",
                    version: concat!("v", env!("CARGO_PKG_VERSION")),
                    update: self.update.as_deref().map(|v| (v, update::RELEASES_URL)),
                    logo: self.logo.as_ref(),
                    items: &items,
                    selected: Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0),
                    enabled: !busy,
                    compact,
                }
                .show(ui);
                if let Some(index) = clicked {
                    self.select_tab(Tab::ALL[index]);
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
                    if busy {
                        ui.disable(); // the selection is being deleted
                    }
                    if pages::cleanup::action_bar(ui, &mut self.items) {
                        self.confirm = Some(Confirm::TrashSelected);
                    }
                });
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin {
                        top: margin + TITLE_BAR,
                        ..egui::Margin::same(margin)
                    }),
            )
            .show(ui, |ui| {
                // Same top-to-bottom lightening as the icon's background.
                let painter = ui.ctx().layer_painter(ui.layer_id());
                let rect = ui.max_rect().expand(margin as f32);
                let rect = rect.with_min_y(rect.min.y - f32::from(TITLE_BAR));
                vertical_gradient(&painter, rect, theme::BACKGROUND_TOP, theme::BACKGROUND);
                self.main_area(ui, busy)
            });

        if let Some(action) = self.confirm {
            self.confirm_dialog(&ui.ctx().clone(), action);
        }
    }
}

fn unix_now() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}

/// `abs_diff`, so a clock that was once set wrong can't silence the reminder for years.
fn reminder_due(last: u64, now: u64) -> bool {
    now.abs_diff(last) >= REMINDER_EVERY_SECS
}

/// Names what will be gone for good, so nothing is lost by surprise.
fn permanent_message(names: &[String], trashed: usize) -> String {
    const SHOWN: usize = 6;
    let mut message = format!(
        "{} These skip the Trash and can't be brought back:\n\n{}",
        icon::WARNING,
        names[..names.len().min(SHOWN)].join("\n")
    );
    if names.len() > SHOWN {
        message += &format!("\nand {} more", names.len() - SHOWN);
    }
    if trashed > 0 {
        message += &format!("\n\nThe other {trashed} item(s) go to the Trash.");
    }
    message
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

#[cfg(test)]
mod tests;
