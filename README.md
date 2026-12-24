<p align="center">
  <img src="assets/icon.png" width="128" alt="Clean Your Mac icon">
</p>

<h1 align="center">Clean Your Mac</h1>

<p align="center">
  A small, fast, open-source macOS app that finds caches, logs, old downloads and duplicate files you can safely move to the Trash.<br>
  Written in Rust with <a href="https://github.com/emilk/egui">egui</a>.
</p>

<p align="center">
  <a href="https://github.com/zikriakmal/clean-your-mac/releases/latest"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

![Smart Scan](docs/screenshots/smart-scan.png)

## Features

- **Smart Scan.** One click scans caches, logs, duplicates and old files in Downloads. You get a card per category and one list to review. Caches and logs are pre-selected because they're safe to remove; your own files are not.
- **Developer Junk.** Finds Xcode DerivedData, device support files and simulator caches; npm, Yarn, pip, Gradle, Cargo, Go and CocoaPods caches; and Homebrew downloads. It also finds `node_modules` and Rust `target` folders in projects you haven't built for N days. Xcode Archives are listed but never pre-selected, because you need them to read crash reports.
- **App Uninstaller.** Lists every app with its icon and size, biggest first, with search. Click an app to see it plus everything it left in `~/Library` (Application Support, Caches, Containers, Preferences, saved state and more). It matches files by exact name or bundle ID only, so another app's files are never picked up. If the app is running, you're warned and can quit it from there. Apps macOS protects (Safari and other built-ins) are hidden.
- **Large Files.** Lists every file over a size you choose (500 MB by default) in any folder.
- **Duplicates.** Finds files with identical contents. It narrows down by size and hash, then confirms every match byte for byte, and skips hard links. The oldest copy of each file is kept and the other copies are pre-selected.
- **Disk Overview.** See how full your disk is and which folders (Library, Applications, Downloads, Movies…) take the most space.
- **App Caches, Logs and Unused Files.** Browse `~/Library/Caches` and `~/Library/Logs` by size, or find files in any folder you haven't opened or changed for N days.
- **Real sizes.** Sizes are the space files actually take on disk, like Finder shows, so sparse and compressed files aren't overstated and hard links count once.
- **Low-space alert.** When free space drops below 10 GB, you get a macOS notification and the menu bar shows ⚠. Its menu has a **Smart Scan…** shortcut.
- **Menu bar summary.** While the app runs, free space shows in the macOS menu bar. Click it to see used, free and total space, open the app, or turn on **Open at Login**.
- **Stays running.** Closing the window hides the app instead of quitting, so the menu bar and low-space alert keep working. Click the Dock icon or **Open** in the menu bar to bring it back; ⌘Q or **Quit** in the menu bar quits.
- **Remembers your settings.** Folders, days, minimum size and the window size are kept between launches.
- **Update check.** Once a day the app asks GitHub for the latest release (nothing else is sent). When there's a newer version, a link appears under the version number and in the menu bar menu.
- **Full Disk Access hint.** If macOS is hiding protected folders from the app, a banner says so, opens the right Settings page, and goes away once access is on.
- **Safe by design.** Nothing is deleted directly. Files go to the Trash and stay there until you empty it, and every Trash action asks you to confirm first.
- **Live progress.** Every scan shows a percentage and can be cancelled at any time. Right-click any file to show it in Finder.

| Developer Junk | App Uninstaller |
| --- | --- |
| ![Developer Junk](docs/screenshots/developer-junk.png) | ![App Uninstaller](docs/screenshots/uninstaller.png) |

| Large Files | Duplicates |
| --- | --- |
| ![Large Files](docs/screenshots/large-files.png) | ![Duplicates](docs/screenshots/duplicates.png) |

| Disk Overview | Narrow window |
| --- | --- |
| ![Disk Overview](docs/screenshots/disk-overview.png) | ![Compact layout](docs/screenshots/compact.png) |

### Menu bar mini summary

Free space stays visible in the macOS menu bar. Click it for the full disk summary.

<p align="center">
  <img src="docs/screenshots/menu-bar.png" width="420" alt="Clean Your Mac menu bar summary">
</p>

## Install

1. Download `Clean-Your-Mac-<version>.dmg` from the [latest release](https://github.com/zikriakmal/clean-your-mac/releases/latest) and open it. A `.zip` is there too.
2. Drag **Clean Your Mac** onto **Applications**.
3. The app is not signed with an Apple Developer ID. The first time you open it, **right-click → Open**, then choose **Open** again.

Works on both Apple Silicon and Intel Macs (one universal app).

## Build from source

Requirements: macOS and the [Rust toolchain](https://rustup.rs).

```sh
git clone https://github.com/zikriakmal/clean-your-mac.git
cd clean-your-mac
cargo run                 # run in development
./bundle.sh               # build target/Clean Your Mac.app
scripts/dmg.sh            # then pack it into target/Clean-Your-Mac-<version>.dmg
```

## Tests

```sh
cargo test
```

- **Scan tests** (`src/scan.rs`, `src/uninstall.rs`, `src/system.rs`) run each scan on temporary folders. They cover unused files, duplicates (including the byte-for-byte check), on-disk sizes, Smart Scan, developer junk, large files, cancelling, leftover matching, running-app detection and the low-space alert.
- **UI tests** (`src/app/tests.rs`) use [egui_kittest](https://crates.io/crates/egui_kittest) to drive the real app headlessly through its accessibility tree. They click sidebar items, run a scan, press Cancel, and check that Move to Trash and Empty Trash ask before doing anything. They never actually trash files, except one test on throwaway folders that only runs with `cargo test -- --ignored`.

CI runs all of them on every push.

## Releases

Releases are cut from tags. Run the release script from a clean `main`:

```sh
scripts/release.sh 0.2.0
```

It does the following:

1. Sets the version in `Cargo.toml`.
2. Runs the same checks as CI (fmt, clippy, tests).
3. Commits `chore: release v0.2.0` and creates the tag `v0.2.0`.
4. Asks before pushing.

Pushing the tag starts [`.github/workflows/build.yml`](.github/workflows/build.yml), which:

- checks that the tag matches the version in `Cargo.toml`
- builds `Clean Your Mac.app` with that version
- publishes a GitHub Release with a `.dmg` and a `.zip`. The description comes from [`.github/release-notes.md`](.github/release-notes.md), plus a "What's changed" list of the commit messages since the previous tag.

Every other push and pull request runs the same checks and uploads the zipped app as a build artifact.

## Project structure

```
src/
├── main.rs          window setup
├── app.rs           app state and what happens when you click things
├── app/tests.rs     UI tests
├── scan.rs          the scans (caches, logs, unused, duplicates, folder sizes)
├── system.rs        macOS: Trash, Finder, free disk space
├── menu_bar.rs      the menu bar summary
├── uninstall.rs     lists apps and finds their leftover files
├── theme.rs         colors and widget styling
├── components/      reusable UI: Button, SideNav, cards, dialog, progress…
└── pages/           screens built from those components
```

Screenshots are made with the debug-only screenshot mode in `src/devshot.rs`:

```sh
CYM_SHOT=out.png CYM_TAB=disk CYM_SCAN=1 cargo run
```

## Contributing

Issues and pull requests are welcome. Please run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before opening a PR.
