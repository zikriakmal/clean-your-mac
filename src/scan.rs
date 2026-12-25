//! Finding things to clean: walking folders, measuring sizes, spotting unused and duplicate files.

use crate::devtools::{self, Tool};
use crate::system::home;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, Metadata};
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, SystemTime};

/// Bytes read for the quick first-pass duplicate check.
const PREFIX_BYTES: u64 = 64 * 1024;
/// Folders measured at the same time.
const MEASURE_THREADS: usize = 6;
const ICLOUD_TIMEOUT: Duration = Duration::from_secs(10);

/// A file or folder found by a scan.
pub struct Item {
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub selected: bool,
    /// Which set of identical files this belongs to (duplicate scan only).
    pub group: Option<usize>,
    /// Which part of Smart Scan found it; empty for the single-purpose scans.
    pub category: &'static str,
    /// Shown instead of the file name and its folder, when those say little. Empty if unused.
    pub label: String,
    pub note: String,
    /// Set when only this tool can remove it, permanently; everything else goes to the Trash.
    pub tool: Option<Tool>,
}

impl Item {
    pub(crate) fn new(path: PathBuf, size: u64, is_dir: bool) -> Self {
        Self {
            path,
            size,
            is_dir,
            selected: false,
            group: None,
            category: "",
            label: String::new(),
            note: String::new(),
            tool: None,
        }
    }

    pub fn name(&self) -> String {
        if !self.label.is_empty() {
            return self.label.clone();
        }
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into()
    }

    pub fn parent(&self) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        self.path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }
}

/// Live progress of a scan, written by the scan thread and read by the UI.
#[derive(Default)]
pub struct Progress {
    step: Mutex<&'static str>,
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

/// A point-in-time copy of `Progress` for drawing.
pub struct ProgressSnapshot {
    pub step: &'static str,
    pub done: u64,
    pub total: u64,
}

impl ProgressSnapshot {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f32 / self.total as f32).min(1.0)
        }
    }
}

impl Progress {
    /// Starts a new step made of `total` units of work.
    pub(crate) fn begin(&self, step: &'static str, total: usize) {
        *self.step.lock().unwrap_or_else(|e| e.into_inner()) = step;
        self.done.store(0, Relaxed);
        self.total.store(total as u64, Relaxed);
    }

    /// Asks the scan to stop; it checks this between files and folders.
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    fn advance(&self, units: usize) {
        self.done.fetch_add(units as u64, Relaxed);
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        let step = *self.step.lock().unwrap_or_else(|e| e.into_inner());
        ProgressSnapshot {
            step: if step.is_empty() { "Starting" } else { step },
            done: self.done.load(Relaxed),
            total: self.total.load(Relaxed),
        }
    }
}

/// One item per app cache folder in ~/Library/Caches.
pub fn app_caches(progress: &Progress) -> Vec<Item> {
    entries_with_sizes(&home().join("Library/Caches"), progress)
}

/// One item per entry in ~/Library/Logs.
pub fn logs(progress: &Progress) -> Vec<Item> {
    entries_with_sizes(&home().join("Library/Logs"), progress)
}

/// Developer tool caches under home that the tools rebuild on demand, and whether they're
/// safe enough to pre-select.
const DEV_CACHES: [(&str, bool); 12] = [
    ("Library/Developer/Xcode/DerivedData", true),
    ("Library/Developer/Xcode/iOS DeviceSupport", true),
    // Needed to symbolicate crash reports of builds you shipped.
    ("Library/Developer/Xcode/Archives", false),
    ("Library/Developer/CoreSimulator/Caches", true),
    ("Library/Caches/Homebrew", true),
    ("Library/Caches/Yarn", true),
    ("Library/Caches/pip", true),
    ("Library/Caches/CocoaPods", true),
    ("Library/Caches/go-build", true),
    (".npm/_cacache", true),
    (".gradle/caches", true),
    (".cargo/registry/cache", true),
];
/// Build-output folder names, and the file that marks the folder next to them as a project.
const BUILD_DIRS: [(&str, &str); 2] = [("node_modules", "package.json"), ("target", "Cargo.toml")];
/// How deep to look for projects; keeps the walk quick on big home folders.
const PROJECT_DEPTH: usize = 6;

/// Developer tool caches, plus `node_modules` / Rust `target` folders under `projects`
/// that haven't changed since `cutoff` (reinstall or rebuild them when needed), Android
/// emulators, simulators and Docker's build cache.
pub fn developer_junk(projects: &Path, cutoff: SystemTime, progress: &Progress) -> Vec<Item> {
    let mut found = developer_junk_in(&home(), projects, cutoff, progress);
    found.extend(devtools::simulators(progress));
    found.extend(devtools::docker_build_cache(progress));
    if progress.is_cancelled() {
        return vec![];
    }
    found
}

fn developer_junk_in(
    home: &Path,
    projects: &Path,
    cutoff: SystemTime,
    progress: &Progress,
) -> Vec<Item> {
    let caches: Vec<_> = DEV_CACHES
        .iter()
        .map(|(dir, select)| (home.join(dir), *select))
        .filter(|(path, _)| path.exists())
        .collect();

    let mut builds = vec![];
    let entries = top_level(projects);
    progress.begin("Looking for project build folders", entries.len());
    for path in entries {
        if progress.is_cancelled() {
            return vec![];
        }
        find_build_dirs(&path, PROJECT_DEPTH, progress, &mut builds);
        progress.advance(1);
    }
    builds.retain(|path: &PathBuf| {
        fs::metadata(path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < cutoff)
    });

    let pre_select: HashSet<_> = caches.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
    let paths = caches.into_iter().map(|c| c.0).chain(builds);
    let mut found: Vec<Item> = paths.map(|path| Item::new(path, 0, true)).collect();
    found.extend(devtools::android(home));
    let mut found = measure_items(found, progress);
    for item in &mut found {
        item.selected = pre_select.contains(&item.path);
    }
    found
}

/// Collects build-output folders under `dir`, without looking inside them.
fn find_build_dirs(dir: &Path, depth: usize, progress: &Progress, found: &mut Vec<PathBuf>) {
    let Some(name) = dir.file_name().map(|n| n.to_string_lossy()) else {
        return;
    };
    let is_plain_dir = fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir());
    let skip = name.starts_with('.') || name == "Library" || dir.extension().is_some();
    if depth == 0 || !is_plain_dir || skip || progress.is_cancelled() {
        return;
    }
    let parent = dir.parent().unwrap_or(dir);
    if BUILD_DIRS
        .iter()
        .any(|(build, marker)| name == *build && parent.join(marker).exists())
    {
        found.push(dir.to_path_buf());
        return;
    }
    for child in top_level(dir) {
        find_build_dirs(&child, depth - 1, progress, found);
    }
}

/// Files under `dir` of at least `min_size` bytes.
pub fn large_files(dir: &Path, min_size: u64, progress: &Progress) -> Vec<Item> {
    let mut found = vec![];
    walk_files_with_progress(
        dir,
        "Looking for large files",
        progress,
        &mut |path, meta| {
            if on_disk(meta) >= min_size {
                found.push(Item::new(path, on_disk(meta), false));
            }
        },
    );
    found
}

/// Files under `dir` not modified or accessed since `cutoff`.
pub fn unused_files(dir: &Path, cutoff: SystemTime, progress: &Progress) -> Vec<Item> {
    let mut found = vec![];
    walk_files_with_progress(dir, "Checking files", progress, &mut |path, meta| {
        let last_used = meta.modified().into_iter().chain(meta.accessed()).max();
        if last_used.is_some_and(|t| t < cutoff) {
            found.push(Item::new(path, on_disk(meta), false));
        }
    });
    found
}

/// Smart Scan categories, in the order they're scanned and shown.
pub const CACHES: &str = "Caches";
pub const LOGS: &str = "Logs";
pub const DUPLICATES: &str = "Duplicates";
pub const OLD_DOWNLOADS: &str = "Old Downloads";
pub const SMART_CATEGORIES: [&str; 4] = [CACHES, LOGS, DUPLICATES, OLD_DOWNLOADS];

/// Everything at once: caches and logs (pre-selected, apps rebuild them), plus duplicates and
/// files unused since `cutoff` in `downloads` (only extra duplicate copies are pre-selected).
/// A file found twice is listed once, under the first category.
pub fn smart_scan(downloads: &Path, cutoff: SystemTime, progress: &Progress) -> Vec<Item> {
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut add = |category, select_all: bool, items: Vec<Item>| {
        for mut item in items {
            if seen.insert(item.path.clone()) {
                item.category = category;
                item.selected |= select_all;
                found.push(item);
            }
        }
    };
    add(CACHES, true, app_caches(progress));
    add(LOGS, true, logs(progress));
    add(DUPLICATES, false, duplicates(downloads, progress));
    add(
        OLD_DOWNLOADS,
        false,
        unused_files(downloads, cutoff, progress),
    );
    if progress.is_cancelled() {
        return vec![];
    }
    found
}

/// Files under `dir` with identical contents, grouped and listed group by group.
/// The oldest copy in each group is left unselected (kept); the other copies are pre-selected.
pub fn duplicates(dir: &Path, progress: &Progress) -> Vec<Item> {
    // Step 1: same size is a cheap first filter. Hard links share an inode, so they are one file, not copies.
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut seen_inodes = HashSet::new();
    walk_files_with_progress(dir, "Finding files", progress, &mut |path, meta| {
        if meta.len() > 0 && seen_inodes.insert((meta.dev(), meta.ino())) {
            by_size.entry(meta.len()).or_default().push(path);
        }
    });
    if progress.is_cancelled() {
        return vec![];
    }
    let same_size: Vec<(u64, Vec<PathBuf>)> = by_size
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .collect();

    // Step 2: compare the first 64 KB.
    progress.begin("Comparing file starts", count(&same_size));
    let mut same_start = vec![];
    for (size, paths) in same_size {
        let groups = group_by(paths, |p| {
            progress.advance(1);
            if progress.is_cancelled() {
                return None;
            }
            hash_file(p, PREFIX_BYTES)
        });
        same_start.extend(groups.into_iter().map(|g| (size, g)));
    }

    // Step 3: compare full contents. Files no bigger than the prefix were already fully compared.
    progress.begin("Comparing full contents", count(&same_start));
    let mut found = vec![];
    for (size, paths) in same_start {
        let groups = if size <= PREFIX_BYTES {
            progress.advance(paths.len());
            vec![paths]
        } else {
            group_by(paths, |p| {
                progress.advance(1);
                if progress.is_cancelled() {
                    return None;
                }
                hash_file(p, u64::MAX)
            })
        };
        // Hashes can collide; what gets trashed must be proven identical byte for byte.
        for mut copies in groups.into_iter().flat_map(split_identical) {
            if progress.is_cancelled() {
                return vec![];
            }
            copies.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
            let group = found.len();
            for (i, path) in copies.into_iter().enumerate() {
                let freed = fs::metadata(&path).map_or(size, |m| on_disk(&m));
                let mut item = Item::new(path, freed, false);
                item.selected = i > 0;
                item.group = Some(group);
                found.push(item);
            }
        }
    }
    found
}

/// Applications and everything directly in the home folder, hidden folders included, for the disk overview.
pub fn main_folders(progress: &Progress) -> Vec<Item> {
    let mut paths = on_same_disk(&home());
    paths.push(PathBuf::from("/Applications"));
    measure_each(paths, progress)
}

/// Everything directly in `dir` with its size, for looking inside a folder.
pub fn folder_contents(dir: &Path, progress: &Progress) -> Vec<Item> {
    entries_with_sizes(dir, progress)
}

/// Bytes in app caches and logs: what Smart Scan always pre-selects.
// shortcut: leaves out duplicates, because reading Downloads unasked can make macOS show a
// permission prompt; add them if the reminder should match Smart Scan's total.
pub fn safe_to_clean(progress: &Progress) -> u64 {
    let found = app_caches(progress).into_iter().chain(logs(progress));
    found.map(|item| item.size).sum()
}

/// Total size of a file or folder; symlinks are not followed. Stops early (returning a partial size) if cancelled.
pub fn size_of(path: &Path, progress: &Progress) -> u64 {
    disk_usage(path, disks_of(path), progress, &mut HashSet::new())
}

/// Space a file really takes: sparse and compressed files count only their stored blocks,
/// like Finder does.
// shortcut: APFS clones share blocks but each still counts in full; stat can't tell them apart.
fn on_disk(meta: &Metadata) -> u64 {
    meta.blocks() * 512
}

/// Ids of the disks a scan may enter: the one it starts on and the home folder's (they differ
/// when it starts at `/`). Others can be mounted anywhere, even in ~/Library: connected
/// iPhones, network drives. Their files take no space here and can take forever to list.
type Disks = [u64; 2];

fn disks_of(start: &Path) -> Disks {
    let home_disk = fs::metadata(home()).map_or(0, |m| m.dev());
    [
        fs::metadata(start).map_or(home_disk, |m| m.dev()),
        home_disk,
    ]
}

/// `size_of`, counting a file with several hard links once (`seen` holds their inodes).
fn disk_usage(
    path: &Path,
    disks: Disks,
    progress: &Progress,
    seen: &mut HashSet<(u64, u64)>,
) -> u64 {
    if progress.is_cancelled() {
        return 0;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        let linked_again = meta.nlink() > 1 && !seen.insert((meta.dev(), meta.ino()));
        return if linked_again { 0 } else { on_disk(&meta) };
    }
    if !disks.contains(&meta.dev()) {
        return 0;
    }
    top_level(path)
        .iter()
        .map(|child| disk_usage(child, disks, progress, seen))
        .sum()
}

/// Each top-level entry of `dir` with its total size.
fn entries_with_sizes(dir: &Path, progress: &Progress) -> Vec<Item> {
    measure_each(on_same_disk(dir), progress)
}

/// Measures each path, one progress unit per path.
pub(crate) fn measure_each(paths: Vec<PathBuf>, progress: &Progress) -> Vec<Item> {
    let items = paths.into_iter().map(|path| {
        let is_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
        Item::new(path, 0, is_dir)
    });
    measure_items(items.collect(), progress)
}

/// Fills in the size of each item, one progress unit per item.
pub(crate) fn measure_items(mut items: Vec<Item>, progress: &Progress) -> Vec<Item> {
    progress.begin("Measuring folders", items.len());
    // Mostly waiting for the disk, so a few folders at a time finish much sooner than one by one.
    let queue = Mutex::new(items.iter_mut());
    let next = || queue.lock().unwrap_or_else(|e| e.into_inner()).next();
    thread::scope(|scope| {
        for _ in 0..MEASURE_THREADS {
            scope.spawn(|| {
                while let Some(item) = next() {
                    item.size = size_of(&item.path, progress);
                    progress.advance(1);
                }
            });
        }
    });
    items
}

/// `top_level` without other disks mounted in `dir`.
fn on_same_disk(dir: &Path) -> Vec<PathBuf> {
    let disks = disks_of(dir);
    let mut paths = top_level(dir);
    paths.retain(|p| fs::symlink_metadata(p).is_ok_and(|m| disks.contains(&m.dev())));
    paths
}

/// Whether `dir` can be opened in time. A stuck attempt can't be stopped, only left behind.
fn answers_within(limit: Duration, dir: &Path) -> bool {
    let (send, receive) = mpsc::channel();
    let dir = dir.to_path_buf();
    thread::spawn(move || send.send(fs::read_dir(dir).is_ok()));
    receive.recv_timeout(limit).unwrap_or(false)
}

fn top_level(dir: &Path) -> Vec<PathBuf> {
    // macOS can leave a request to open iCloud Drive unanswered, which would hang the scan.
    if dir.ends_with("Library/Mobile Documents") && !answers_within(ICLOUD_TIMEOUT, dir) {
        return vec![];
    }
    fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn count(groups: &[(u64, Vec<PathBuf>)]) -> usize {
    groups.iter().map(|(_, paths)| paths.len()).sum()
}

/// Like `walk_files`, with one progress unit per top-level entry of `dir`.
fn walk_files_with_progress(
    dir: &Path,
    step: &'static str,
    progress: &Progress,
    visit: &mut impl FnMut(PathBuf, &Metadata),
) {
    let disks = disks_of(dir);
    let entries = top_level(dir);
    progress.begin(step, entries.len());
    for path in entries {
        if progress.is_cancelled() {
            return;
        }
        visit_path(path, disks, progress, visit);
        progress.advance(1);
    }
}

/// Calls `visit` for every regular file under `dir`.
fn walk_files(
    dir: &Path,
    disks: Disks,
    progress: &Progress,
    visit: &mut impl FnMut(PathBuf, &Metadata),
) {
    for path in top_level(dir) {
        if progress.is_cancelled() {
            return;
        }
        visit_path(path, disks, progress, visit);
    }
}

/// Visits a file, or walks into a folder. Skips hidden entries, symlinks, app bundles and other disks.
fn visit_path(
    path: PathBuf,
    disks: Disks,
    progress: &Progress,
    visit: &mut impl FnMut(PathBuf, &Metadata),
) {
    let hidden = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return;
    };
    if hidden {
        return;
    }
    if meta.is_dir() {
        // Dirs with an extension are macOS bundles (.app, .photoslibrary); removing files inside breaks them.
        if path.extension().is_none() && disks.contains(&meta.dev()) {
            walk_files(&path, disks, progress, visit);
        }
    } else if meta.is_file() {
        visit(path, &meta);
    }
}

/// Splits `paths` by `key`, keeping only groups with 2+ members. Unreadable files are dropped.
fn group_by(paths: Vec<PathBuf>, mut key: impl FnMut(&Path) -> Option<u64>) -> Vec<Vec<PathBuf>> {
    let mut groups: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for path in paths {
        if let Some(k) = key(&path) {
            groups.entry(k).or_default().push(path);
        }
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}

/// Hash of the first `limit` bytes of a file.
/// Splits files into sets with exactly the same bytes; files without a twin are dropped.
fn split_identical(paths: Vec<PathBuf>) -> Vec<Vec<PathBuf>> {
    let mut sets: Vec<Vec<PathBuf>> = vec![];
    for path in paths {
        match sets.iter_mut().find(|set| same_bytes(&set[0], &path)) {
            Some(set) => set.push(path),
            None => sets.push(vec![path]),
        }
    }
    sets.retain(|set| set.len() > 1);
    sets
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let (mut buf_a, mut buf_b) = (vec![0u8; 256 * 1024], vec![0u8; 256 * 1024]);
    loop {
        let Ok(n) = read_full(&mut a, &mut buf_a) else {
            return false;
        };
        if read_full(&mut b, &mut buf_b).ok() != Some(n) || buf_a[..n] != buf_b[..n] {
            return false;
        }
        if n == 0 {
            return true;
        }
    }
}

/// Reads until `buf` is full or the file ends, so both files are compared in equal chunks.
fn read_full(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

fn hash_file(path: &Path, limit: u64) -> Option<u64> {
    let mut reader = File::open(path).ok()?.take(limit);
    let mut hasher = DefaultHasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            return Some(hasher.finish());
        }
        hasher.write(&buf[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, FileTimes};
    use std::time::Duration;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mac-cleaner-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn set_age(path: &Path, days: u64) {
        let t = SystemTime::now() - Duration::from_secs(days * 86_400);
        let times = FileTimes::new().set_accessed(t).set_modified(t);
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(times)
            .unwrap();
    }

    fn assert_finished(progress: &Progress) {
        let snap = progress.snapshot();
        assert_eq!(snap.done, snap.total, "step {:?} did not finish", snap.step);
    }

    #[test]
    fn finds_only_old_files_and_sizes_dirs() {
        let dir = temp_dir("unused");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(dir.join("Foo.app")).unwrap();
        fs::write(dir.join("new.txt"), "new").unwrap();
        fs::write(dir.join("sub/old.txt"), "old!!").unwrap();
        fs::write(dir.join("Foo.app/old_in_bundle"), "x").unwrap();
        set_age(&dir.join("sub/old.txt"), 200);
        set_age(&dir.join("Foo.app/old_in_bundle"), 200);

        let progress = Progress::default();
        let cutoff = SystemTime::now() - Duration::from_secs(90 * 86_400);
        let found = unused_files(&dir, cutoff, &progress);
        let names: Vec<_> = found.iter().map(Item::name).collect();
        assert_eq!(names, ["old.txt"]);
        let on_disk_of = |p: &str| on_disk(&fs::metadata(dir.join(p)).unwrap());
        let expected =
            on_disk_of("new.txt") + on_disk_of("sub/old.txt") + on_disk_of("Foo.app/old_in_bundle");
        assert_eq!(size_of(&dir, &Progress::default()), expected);
        assert_eq!(progress.snapshot().total, 3); // new.txt, sub, Foo.app
        assert_finished(&progress);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_old_build_folders_and_large_files() {
        let dir = temp_dir("dev");
        fs::create_dir_all(dir.join("web/node_modules/left-pad")).unwrap();
        fs::write(dir.join("web/package.json"), "{}").unwrap();
        fs::create_dir_all(dir.join("rust/target/debug")).unwrap();
        fs::write(dir.join("rust/Cargo.toml"), "").unwrap();
        fs::write(dir.join("rust/target/debug/app"), vec![1u8; 200_000]).unwrap();
        fs::create_dir_all(dir.join("notes/target")).unwrap(); // no Cargo.toml: not a build folder

        let progress = Progress::default();
        let mine = |found: Vec<Item>| -> Vec<String> {
            let mut names: Vec<_> = found
                .iter()
                .filter(|i| i.path.starts_with(&dir))
                .map(|i| i.path.strip_prefix(&dir).unwrap().display().to_string())
                .collect();
            names.sort();
            names
        };
        fs::create_dir_all(dir.join("home/Library/Developer/Xcode/DerivedData/App-x")).unwrap();
        fs::create_dir_all(dir.join("home/Library/Developer/Xcode/Archives")).unwrap();
        let home = dir.join("home");

        // Everything is brand new, so no build folder is old enough yet...
        let past = SystemTime::now() - Duration::from_secs(86_400);
        let found = developer_junk_in(&home, &dir, past, &progress);
        let summary: Vec<_> = found.iter().map(|i| (i.name(), i.selected)).collect();
        assert_eq!(
            summary,
            [
                ("DerivedData".to_string(), true),
                ("Archives".to_string(), false)
            ]
        );
        // ...but with a cutoff in the future both build folders count.
        let future = SystemTime::now() + Duration::from_secs(86_400);
        let found = developer_junk_in(&home, &dir, future, &progress);
        assert_eq!(
            mine(found),
            [
                "home/Library/Developer/Xcode/Archives",
                "home/Library/Developer/Xcode/DerivedData",
                "rust/target",
                "web/node_modules"
            ]
        );
        assert_finished(&progress);

        let big = large_files(&dir, 100_000, &progress);
        assert_eq!(mine(big), ["rust/target/debug/app"]);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sizes_count_real_disk_use() {
        let dir = temp_dir("sizes");
        // A 100 MB sparse file stores almost nothing; Finder would show a few KB.
        File::create(dir.join("sparse"))
            .unwrap()
            .set_len(100 << 20)
            .unwrap();
        fs::write(dir.join("data"), vec![1u8; 64 * 1024]).unwrap();
        fs::hard_link(dir.join("data"), dir.join("data_link")).unwrap();

        let size = size_of(&dir, &Progress::default());
        let data = on_disk(&fs::metadata(dir.join("data")).unwrap());
        assert!(data >= 64 * 1024);
        assert!(
            size >= data && size < data + (1 << 20),
            "sparse counted in full or link twice: {size}"
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stays_off_other_disks() {
        // /dev is a file system of its own on every Mac.
        let start = disks_of(Path::new("/"));
        assert!(start.contains(&fs::metadata("/Applications").unwrap().dev()));
        assert!(!start.contains(&fs::metadata("/dev").unwrap().dev()));
        let inside = on_same_disk(Path::new("/"));
        assert!(inside.contains(&PathBuf::from("/Applications")));
        assert!(!inside.contains(&PathBuf::from("/dev")));
        assert!(answers_within(Duration::from_secs(10), Path::new("/")));
        assert!(!answers_within(
            Duration::from_secs(10),
            Path::new("/no/such/folder")
        ));
        let progress = Progress::default();
        assert_eq!(
            disk_usage(Path::new("/dev"), start, &progress, &mut HashSet::new()),
            0
        );
    }

    #[test]
    fn only_byte_identical_files_are_duplicates() {
        let dir = temp_dir("bytes");
        fs::write(dir.join("a"), "same").unwrap();
        fs::write(dir.join("b"), "same").unwrap();
        fs::write(dir.join("c"), "diff").unwrap();
        fs::write(dir.join("d"), "diff!").unwrap();
        let sets = split_identical(["a", "c", "b", "d"].map(|n| dir.join(n)).to_vec());
        assert_eq!(sets, [vec![dir.join("a"), dir.join("b")]]);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_duplicates_and_keeps_oldest() {
        let dir = temp_dir("dupes");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), "hello").unwrap();
        fs::write(dir.join("sub/b.txt"), "hello").unwrap();
        fs::write(dir.join("c.txt"), "world").unwrap(); // same size, different content
        fs::write(dir.join("empty1"), "").unwrap();
        fs::write(dir.join("empty2"), "").unwrap();
        fs::hard_link(dir.join("c.txt"), dir.join("c_link.txt")).unwrap();
        set_age(&dir.join("sub/b.txt"), 10);

        let progress = Progress::default();
        let found = duplicates(&dir, &progress);
        let summary: Vec<_> = found.iter().map(|i| (i.name(), i.selected)).collect();
        assert_eq!(
            summary,
            [("b.txt".to_string(), false), ("a.txt".to_string(), true)]
        );
        assert!(found.iter().all(|i| i.group == Some(0)));
        assert_finished(&progress);

        // Smart Scan lists a file that is both old and a duplicate once, under Duplicates.
        set_age(&dir.join("a.txt"), 200);
        let cutoff = SystemTime::now() - Duration::from_secs(90 * 86_400);
        let smart = smart_scan(&dir, cutoff, &progress);
        let mine: Vec<_> = smart
            .iter()
            .filter(|i| i.path.starts_with(&dir))
            .map(|i| (i.name(), i.category, i.selected))
            .collect();
        assert_eq!(
            mine,
            [
                ("a.txt".to_string(), DUPLICATES, false), // now the oldest copy, so kept
                ("b.txt".to_string(), DUPLICATES, true),
            ]
        );
        assert!(
            smart
                .iter()
                .filter(|i| i.category == CACHES)
                .all(|i| i.selected)
        );

        // A cancelled scan stops and reports nothing.
        let cancelled = Progress::default();
        cancelled.cancel();
        assert!(duplicates(&dir, &cancelled).is_empty());
        assert!(unused_files(&dir, SystemTime::now(), &cancelled).is_empty());

        fs::remove_dir_all(&dir).unwrap();
    }
}
