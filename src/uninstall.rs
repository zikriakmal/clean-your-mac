//! App uninstaller: an app bundle plus the files it left in ~/Library.

use crate::scan::{Item, Progress, measure_each};
use crate::system::home;
use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where apps keep their per-user data, relative to home.
const LEFTOVER_DIRS: [&str; 11] = [
    "Library/Application Support",
    "Library/Caches",
    "Library/Containers",
    "Library/Group Containers",
    "Library/Preferences",
    "Library/Saved Application State",
    "Library/HTTPStorages",
    "Library/WebKit",
    "Library/Logs",
    "Library/LaunchAgents",
    "Library/Cookies",
];

/// Every removable app in /Applications and ~/Applications, measured. Apps macOS protects
/// (Safari and friends are restricted links into the system volume) are left out.
pub fn installed_apps(progress: &Progress) -> Vec<Item> {
    let apps = [PathBuf::from("/Applications"), home().join("Applications")]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "app") && !is_protected(path))
        .collect();
    measure_each(apps, progress)
}

/// Links (Safari points into the sealed system volume) and SIP-restricted bundles.
fn is_protected(path: &Path) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_RESTRICTED: u32 = 0x0008_0000;
    fs::symlink_metadata(path).map_or(true, |m| {
        m.is_symlink() || m.st_flags() & SF_RESTRICTED != 0
    })
}

/// Asks macOS (NSWorkspace) to draw each app's icon, the way Finder shows it, at 64 px.
/// One osascript run for all apps, about 0.3 s for 30.
pub fn app_icons(apps: &[PathBuf]) -> Vec<(PathBuf, egui::ColorImage)> {
    const SCRIPT: &str = r#"
ObjC.import('AppKit');
function run(argv) {
    const dir = argv[0], px = 64;
    for (let i = 1; i < argv.length; i++) {
        const icon = $.NSWorkspace.sharedWorkspace.iconForFile(argv[i]);
        const rep = $.NSBitmapImageRep.alloc.initWithBitmapDataPlanesPixelsWidePixelsHighBitsPerSampleSamplesPerPixelHasAlphaIsPlanarColorSpaceNameBytesPerRowBitsPerPixel(null, px, px, 8, 4, true, false, $.NSDeviceRGBColorSpace, 0, 0);
        $.NSGraphicsContext.saveGraphicsState;
        $.NSGraphicsContext.setCurrentContext($.NSGraphicsContext.graphicsContextWithBitmapImageRep(rep));
        icon.drawInRectFromRectOperationFraction($.NSMakeRect(0, 0, px, px), $.NSZeroRect, $.NSCompositingOperationSourceOver, 1);
        $.NSGraphicsContext.restoreGraphicsState;
        rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $()).writeToFileAtomically(dir + '/' + i + '.png', true);
    }
}"#;
    let dir = std::env::temp_dir().join(format!("cym-icons-{}", std::process::id()));
    if fs::create_dir_all(&dir).is_err() {
        return vec![];
    }
    let _ = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", SCRIPT])
        .arg(&dir)
        .args(apps)
        .output();
    let icons = apps
        .iter()
        .enumerate()
        .filter_map(|(i, app)| {
            let png = image::open(dir.join(format!("{}.png", i + 1)))
                .ok()?
                .to_rgba8();
            let size = [png.width() as usize, png.height() as usize];
            Some((
                app.clone(),
                egui::ColorImage::from_rgba_unmultiplied(size, &png),
            ))
        })
        .collect();
    let _ = fs::remove_dir_all(&dir);
    icons
}

/// "Visual Studio Code" for /Applications/Visual Studio Code.app.
pub fn app_name(app: &Path) -> String {
    app.file_stem().unwrap_or_default().to_string_lossy().into()
}

/// True while anything runs from inside `app`: the app itself or one of its helpers.
pub fn is_running(app: &Path) -> bool {
    let Ok(out) = Command::new("ps").args(["-axo", "comm="]).output() else {
        return false;
    };
    let inside = format!("{}/", app.display());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|exe| exe.starts_with(&inside))
}

/// Asks the app to quit, like Quit in its menu (it may ask to save documents first).
pub fn quit(app: &Path) {
    let _ = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "tell application (item 1 of argv) to quit",
            "-e",
            "end run",
        ])
        .arg(app)
        .spawn();
}

/// The app and everything it left in ~/Library, all pre-selected.
pub fn app_with_leftovers(app: &Path, progress: &Progress) -> Vec<Item> {
    let bundle_id = bundle_id(app);
    let name = app_name(app);
    let home = home();
    let mut paths = vec![app.to_path_buf()];
    for dir in LEFTOVER_DIRS {
        for path in fs::read_dir(home.join(dir)).into_iter().flatten().flatten() {
            let entry = path.file_name().to_string_lossy().into_owned();
            if is_leftover(&entry, bundle_id.as_deref(), &name) {
                paths.push(path.path());
            }
        }
    }
    let mut items = measure_each(paths, progress);
    items.iter_mut().for_each(|item| item.selected = true);
    items
}

fn bundle_id(app: &Path) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    let out = Command::new("plutil")
        .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
        .arg(plist)
        .output()
        .ok()?;
    let id = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !id.is_empty()).then_some(id)
}

/// Exact matches only, so another app's data with a similar name is never picked up:
/// `Slack`, `com.tinyspeck.slackmacgap`, `com.tinyspeck.slackmacgap.plist` / `.savedState`
/// / `.helper`, and group containers like `TEAMID.com.tinyspeck.slackmacgap`.
fn is_leftover(entry: &str, bundle_id: Option<&str>, app_name: &str) -> bool {
    let entry = entry.to_lowercase();
    if entry == app_name.to_lowercase() {
        return true;
    }
    let Some(id) = bundle_id.map(str::to_lowercase) else {
        return false;
    };
    entry == id || entry.starts_with(&format!("{id}.")) || entry.ends_with(&format!(".{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_this_apps_files() {
        let id = Some("com.tinyspeck.slackmacgap");
        for entry in [
            "Slack",
            "com.tinyspeck.slackmacgap",
            "com.tinyspeck.slackmacgap.plist",
            "com.tinyspeck.slackmacgap.savedState",
            "TEAMID.com.tinyspeck.slackmacgap",
        ] {
            assert!(is_leftover(entry, id, "Slack"), "{entry}");
        }
        for entry in [
            "Slack Helper Data",
            "com.tinyspeck.slackmacgapx",
            "Google",
            "com.tinyspeck",
        ] {
            assert!(!is_leftover(entry, id, "Slack"), "{entry}");
        }
        assert!(!is_leftover("com.x.y", None, "Slack"));
    }

    #[test]
    fn draws_app_icons() {
        let finder = PathBuf::from("/System/Library/CoreServices/Finder.app");
        let icons = app_icons(&[finder.clone(), PathBuf::from("/nope.app")]);
        // A missing path still gets macOS's generic icon; what matters is size and order.
        assert_eq!(icons[0].0, finder);
        assert_eq!(icons[0].1.resolution(), [64, 64]);
    }

    #[test]
    fn notices_a_running_app() {
        // This test runs from inside target/debug, so that folder counts as a running "app".
        let exe = std::env::current_exe().unwrap();
        assert!(is_running(exe.parent().unwrap()));
        assert!(!is_running(Path::new("/Applications/No Such App.app")));
    }

    #[test]
    fn hides_apps_macos_protects() {
        assert!(is_protected(Path::new("/Applications/Safari.app")));
        let app = std::env::temp_dir().join(format!("cym-{}.app", std::process::id()));
        fs::create_dir_all(&app).unwrap();
        assert!(!is_protected(&app));
        fs::remove_dir_all(&app).unwrap();
    }
}
