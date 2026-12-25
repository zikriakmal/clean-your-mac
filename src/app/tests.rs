//! UI tests: drive the real app headlessly through its accessibility tree, like a user would.

use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::fs;

fn harness() -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_eframe(|cc| {
            theme::apply(&cc.egui_ctx);
            App::new(None, None)
        })
}

/// Steps frames until the background scan finishes (or panics after ~2 min; CI Macs carry several Xcodes).
fn wait_for_scan(harness: &mut Harness<'_, App>) {
    for _ in 0..12_000 {
        harness.step();
        if !harness.state().is_scanning() {
            harness.run_steps(30); // let the entrance animations settle
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("scan did not finish");
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cym-ui-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sidebar_switches_pages() {
    let mut harness = harness();
    harness.run_steps(30);
    assert!(harness.state().tab == Tab::Smart, "opens on Smart Scan");

    harness
        .get_by_role_and_label(Role::Tab, "App Caches")
        .click();
    harness.run_steps(30);
    assert!(
        harness
            .query_by_label_contains("~/Library/Caches")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Tab, "Duplicates")
        .click();
    harness.run_steps(30);
    assert!(harness.state().tab == Tab::Duplicates);
    assert!(
        harness
            .query_by_label_contains("identical contents")
            .is_some()
    );
    assert!(harness.query_by_label("Browse…").is_some());

    harness
        .get_by_role_and_label(Role::Tab, "Disk Overview")
        .click();
    harness.run_steps(30);
    assert!(harness.query_by_label("Empty Trash").is_some());
}

#[test]
fn duplicate_scan_lists_copies_and_trash_asks_first() {
    let dir = temp_dir("dupes");
    fs::write(dir.join("a.txt"), "same bytes").unwrap();
    fs::write(dir.join("b.txt"), "same bytes").unwrap();
    fs::write(dir.join("other.txt"), "different!").unwrap();

    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Duplicates")
        .click();
    harness.run_steps(5);
    harness.state_mut().folder = dir.to_string_lossy().into();
    harness.get_by_label("Scan").click();
    harness.step();
    assert!(harness.state().is_scanning());
    wait_for_scan(&mut harness);

    assert!(
        harness
            .query_by_label("Scan complete. Found 2 items.")
            .is_some()
    );
    assert!(harness.query_by_label_contains("1 selected · ").is_some());

    // Move to Trash only opens a confirmation; Cancel leaves everything in place.
    harness.get_by_label("Move to Trash").click();
    harness.run_steps(10);
    assert!(harness.query_by_label("Move to Trash?").is_some());
    harness.get_by_label("Cancel").click();
    harness.run_steps(10);
    assert!(harness.query_by_label("Move to Trash?").is_none());
    assert_eq!(harness.state().items.len(), 2);
    assert!(dir.join("a.txt").exists() && dir.join("b.txt").exists());

    fs::remove_dir_all(&dir).unwrap();
}

/// Run with `cargo test -- --ignored`: it leaves two empty folders in your Trash.
#[test]
#[ignore]
fn developer_junk_moves_to_trash() {
    let dir = temp_dir("devjunk");
    let caches = [dir.join(".npm/_cacache"), dir.join("DerivedData")];
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Developer Junk")
        .click();
    harness.run_steps(30);
    for cache in &caches {
        fs::create_dir_all(cache).unwrap();
        let mut item = Item::new(cache.clone(), 1000, true);
        item.selected = true;
        harness.state_mut().items.push(item);
    }
    harness.run_steps(30);
    harness.get_by_label("Move to Trash").click();
    harness.run_steps(10);
    // The dialog's button is drawn after the action bar's.
    let buttons: Vec<_> = harness.get_all_by_label("Move to Trash").collect();
    buttons[buttons.len() - 1].click();
    harness.run_steps(10);

    assert!(harness.query_by_label("Moved to Trash.").is_some());
    assert!(harness.state().items.is_empty());
    assert!(caches.iter().all(|c| !c.exists()));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cancel_button_stops_a_running_scan() {
    let mut harness = harness();
    harness.run_steps(5);
    // A scan that only ends when cancelled, so the test doesn't race a real one.
    harness.state_mut().scan_in_background(|progress| {
        while !progress.is_cancelled() {
            thread::sleep(Duration::from_millis(5));
        }
        vec![]
    });
    harness.step();
    assert!(harness.query_by_label("Scan").is_none());

    harness.get_by_label("Cancel").click();
    harness.run_steps(5);
    assert!(!harness.state().is_scanning());
    assert!(harness.query_by_label("Scan cancelled.").is_some());
    assert!(harness.query_by_label("Scan").is_some());
}

#[test]
fn access_banner_goes_away_once_access_is_granted() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("access");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let mut harness = harness();
    harness.state_mut().protected_folder = dir.clone();
    harness.state_mut().full_disk_access = false;
    harness.run_steps(90);
    assert!(harness.query_by_label("Full Disk Access is off").is_some());

    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    harness.run_steps(90); // past the once-a-second check, without a scan
    assert!(harness.query_by_label("Full Disk Access is off").is_none());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn empty_trash_asks_first() {
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Disk Overview")
        .click();
    harness.run_steps(30);
    harness.get_by_label("Empty Trash").click();
    harness.run_steps(10);
    assert!(harness.query_by_label("Empty Trash?").is_some());
    harness.get_by_label("Cancel").click(); // never actually empties the Trash
    harness.run_steps(10);
    assert!(harness.query_by_label("Empty Trash?").is_none());
}

#[test]
fn smart_scan_shows_a_card_per_category() {
    let item = |name: &str, size, category, selected| Item {
        selected,
        category,
        ..Item::new(PathBuf::from("/tmp").join(name), size, false)
    };
    let mut harness = harness();
    harness.state_mut().items = vec![
        item("Google", 3000, scan::CACHES, true),
        item("old.dmg", 500, scan::OLD_DOWNLOADS, false),
    ];
    harness.run_steps(30);

    for label in ["CACHES", "LOGS", "DUPLICATES", "OLD DOWNLOADS"] {
        assert!(
            harness.query_by_label(label).is_some(),
            "missing card {label}"
        );
    }
    assert!(harness.query_by_label("1 selected · 2.9 KB").is_some());
}

#[test]
fn uninstaller_lists_apps_then_shows_leftovers() {
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Uninstaller")
        .click();
    harness.step();
    assert!(
        harness.state().is_scanning(),
        "measures apps when the page opens"
    );
    wait_for_scan(&mut harness);

    let apps = &harness.state().apps;
    assert!(!apps.is_empty());
    assert!(
        apps.windows(2).all(|w| w[0].size >= w[1].size),
        "biggest first"
    );
    assert!(
        apps.iter().all(|a| a.name() != "Safari.app"),
        "protected apps hidden"
    );

    let first = apps[apps.len() - 1].path.clone(); // smallest app: quickest to measure
    let name = uninstall::app_name(&first);
    harness.state_mut().app_filter = name.clone();
    harness.run_steps(5);
    harness.get_by_label(&name).click();
    harness.step();
    wait_for_scan(&mut harness);
    let items = &harness.state().items;
    assert_eq!(items[0].path, first, "the app itself is listed first");
    assert!(items.iter().all(|i| i.selected));

    harness.get_by_label("All apps").click();
    harness.run_steps(5);
    assert!(harness.state().uninstall_app.is_none());
    assert!(harness.state().items.is_empty());
}

#[test]
fn settings_survive_a_restart() {
    #[derive(Default)]
    struct Memory(std::collections::HashMap<String, String>);
    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    let mut before = App::new(None, None);
    before.folder = "/tmp/a".into();
    before.unused_days = 30;
    before.large_min_mb = 2000;
    before.weekly_reminder = false;
    before.reminded_at = 1234;
    let mut storage = Memory::default();
    before.store(&mut storage);

    let mut after = App::new(None, None);
    after.restore(&storage);
    assert_eq!(after.folder, "/tmp/a");
    assert_eq!((after.unused_days, after.large_min_mb), (30, 2000));
    assert_eq!(after.large_folder, before.large_folder);
    assert_eq!((after.weekly_reminder, after.reminded_at), (false, 1234));

    // A damaged value falls back to the default instead of failing.
    eframe::Storage::set_string(&mut storage, "unused_days", "soon".into());
    after.restore(&storage);
    assert_eq!(after.unused_days, 30);
}

#[test]
fn permanent_deletes_are_named_and_failures_stay_listed() {
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Developer Junk")
        .click();
    harness.run_steps(30);
    // `false` stands in for docker: it runs, deletes nothing and fails.
    let mut cache = Item::new(PathBuf::from("/tmp/docker"), 2048, false);
    cache.label = "Docker build cache".into();
    cache.tool = Some(Tool::DockerBuildCache {
        docker: "/usr/bin/false".into(),
        host: "unix:///none".into(),
    });
    let mut gone = Item::new(PathBuf::from("/tmp/other"), 1024, false);
    gone.label = "Other cache".into();
    gone.tool = Some(Tool::DockerBuildCache {
        docker: "/usr/bin/true".into(),
        host: "unix:///none".into(),
    });
    harness.state_mut().items = vec![cache, gone];
    harness.run_steps(30);
    assert!(harness.query_by_label("Move to Trash").is_some());
    harness.get_by_label("Select all").click();
    harness.run_steps(5);
    harness.get_by_label("Delete…").click();
    harness.run_steps(10);
    assert!(harness.query_by_label("Delete permanently?").is_some());
    assert!(
        harness
            .query_by_label_contains("Docker build cache (2.0 KB)")
            .is_some()
    );
    assert_eq!(harness.state().items.len(), 2, "nothing happens before Yes");

    harness.get_by_label("Delete").click();
    harness.step();
    for _ in 0..500 {
        harness.step();
        if !harness.state().is_busy() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let left: Vec<_> = harness.state().items.iter().map(Item::name).collect();
    assert_eq!(left, ["Docker build cache"]);
    assert!(
        harness
            .state()
            .status
            .starts_with("Could not delete Docker build cache")
    );
    assert_eq!(harness.state().trashed, 0);
}

#[test]
fn disk_overview_opens_folders_and_goes_back() {
    let dir = temp_dir("explore");
    fs::create_dir_all(dir.join("com.example.big/inner")).unwrap();
    fs::write(dir.join("com.example.big/inner/data"), vec![1u8; 50_000]).unwrap();
    fs::write(dir.join("note.txt"), "hi").unwrap();

    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Disk Overview")
        .click();
    harness.run_steps(30);
    harness.state_mut().open_folder(dir.clone());
    harness.step();
    wait_for_scan(&mut harness);
    assert!(
        harness.query_by_label("Look inside note.txt").is_none(),
        "files can't be opened"
    );
    harness.get_by_label("Look inside com.example.big").click();
    harness.step();
    wait_for_scan(&mut harness);
    assert!(harness.query_by_label("Look inside inner").is_some());
    assert!(harness.query_by_label("Move to Trash").is_none());

    harness.get_by_label("Back").click();
    harness.run_steps(30);
    assert!(
        harness
            .query_by_label("Look inside com.example.big")
            .is_some()
    );
    harness.get_by_label("Back").click();
    harness.run_steps(30);
    assert!(harness.state().disk_trail.is_empty());
    assert!(harness.query_by_label("Back").is_none());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_my_startup_items_get_a_switch() {
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Tab, "Startup Items")
        .click();
    harness.run_steps(5);
    let item = |name: &str, mine| StartupItem {
        label: format!("com.{name}"),
        name: name.into(),
        detail: String::new(),
        path: "/tmp/x.plist".into(),
        enabled: true,
        mine,
    };
    harness.state_mut().startup_loader = None;
    harness.state_mut().startup_items = vec![item("Mine", true), item("Shared", false)];
    harness.run_steps(30);
    assert!(harness.query_by_label("Mine starts by itself").is_some());
    assert!(harness.query_by_label("Shared starts by itself").is_none());
    assert!(harness.query_by_label("Login Items Settings").is_some());
    assert!(harness.query_by_label("Scan").is_none());
}

#[test]
fn reminder_comes_once_a_week() {
    let now = unix_now();
    assert!(!reminder_due(now, now));
    assert!(!reminder_due(now - 6 * SECS_PER_DAY, now));
    assert!(reminder_due(now - 7 * SECS_PER_DAY, now));
    assert!(
        reminder_due(now + 400 * SECS_PER_DAY, now),
        "clock was wrong"
    );

    let ctx = egui::Context::default();
    let mut app = App::new(None, None);
    app.drive_weekly_reminder(&ctx);
    assert!(app.reminder_scan.is_none(), "a new install waits a week");
    app.reminded_at = now - 8 * SECS_PER_DAY;
    app.weekly_reminder = false;
    app.drive_weekly_reminder(&ctx);
    assert!(app.reminder_scan.is_none(), "off means no scan");
    app.weekly_reminder = true;
    app.drive_weekly_reminder(&ctx);
    assert!(app.reminder_scan.is_some());
    assert!(!reminder_due(app.reminded_at, unix_now()));
}
