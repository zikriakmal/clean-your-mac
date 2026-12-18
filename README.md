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
- **Disk Overview.** See how full your disk is and which folders (Library, Applications, Downloads, Movies…) take the most space.
- **App Caches.** Lists everything in `~/Library/Caches` by size. Apps rebuild their caches, so these are safe to remove.
- **Logs.** Finds old log folders in `~/Library/Logs`.
- **Unused Files.** Finds files in any folder that you haven't opened or changed for N days.
- **Duplicates.** Finds files with identical contents. It compares sizes, then a quick hash, then a full hash, and skips hard links. The oldest copy of each file is kept and the other copies are pre-selected.
- **Menu bar summary.** While the app runs, free space shows in the macOS menu bar. Click it to see used, free and total space, or to open the app.
- **Safe by design.** Nothing is deleted directly. Files go to the Trash through Finder, so **Put Back** works, and every Trash action asks you to confirm first.
- **Live progress.** Every scan shows a percentage and can be cancelled at any time.
- **Show in Finder.** Right-click any file or folder.

| Disk Overview | App Caches |
| --- | --- |
| ![Disk Overview](docs/screenshots/disk-overview.png) | ![App Caches](docs/screenshots/app-caches.png) |

| Unused Files | Duplicates |
| --- | --- |
| ![Unused Files](docs/screenshots/unused-files.png) | ![Duplicates](docs/screenshots/duplicates.png) |

<p align="center"><img src="docs/screenshots/compact.png" width="480" alt="Compact layout"><br><sub>Narrow windows switch to an icon-only sidebar.</sub></p>

### Menu bar mini summary

Free space stays visible in the macOS menu bar. Click it for the full disk summary.

<p align="center">
  <img src="docs/screenshots/menu-bar.png" width="420" alt="Clean Your Mac menu bar summary">
</p>

## Install

1. Download `Clean-Your-Mac-macOS.zip` from the [latest release](https://github.com/zikriakmal/clean-your-mac/releases/latest) and unzip it.
2. Move **Clean Your Mac.app** to `/Applications`.
3. The app is not signed with an Apple Developer ID. The first time you open it, **right-click → Open**, then choose **Open** again.

Release builds are made for Apple Silicon Macs.

## Build from source

Requirements: macOS and the [Rust toolchain](https://rustup.rs).

```sh
git clone https://github.com/zikriakmal/clean-your-mac.git
cd clean-your-mac
cargo run                 # run in development
./bundle.sh               # build target/Clean Your Mac.app
```

## Tests

```sh
cargo test
```

- **Scan tests** (`src/scan.rs`) run each scan on temporary folders: unused files, duplicates, Smart Scan and cancelling.
- **UI tests** (`src/app/tests.rs`) use [egui_kittest](https://crates.io/crates/egui_kittest) to drive the real app headlessly through its accessibility tree. They click sidebar items, run a scan, press Cancel, and check that Move to Trash and Empty Trash ask before doing anything. They never actually trash files.

CI runs all of them on every push.

## Releases

GitHub Actions ([`.github/workflows/build.yml`](.github/workflows/build.yml)) does two things:

- **On every push and pull request:** checks formatting, runs clippy and the tests, and uploads the zipped app as a build artifact.
- **When you push a version tag:** also publishes a GitHub Release with the app attached.

```sh
git tag v0.1.0
git push origin v0.1.0
```

## Project structure

```
src/
├── main.rs          window setup
├── app.rs           app state and what happens when you click things
├── app/tests.rs     UI tests
├── scan.rs          the scans (caches, logs, unused, duplicates, folder sizes)
├── system.rs        macOS: Trash, Finder, free disk space
├── menu_bar.rs      the menu bar summary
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
