Clean Your Mac {{VERSION}} — a small, fast, open-source app that finds what's filling your Mac and moves it to the Trash, safely.

## Install

1. Download **Clean-Your-Mac-{{VERSION}}.dmg** below and open it.
2. Drag **Clean Your Mac** onto **Applications**.
3. The first time, **right-click the app → Open**, then **Open** again. The app isn't signed with an Apple Developer ID yet, so macOS asks once.
4. Optional: turn on **Full Disk Access** (System Settings › Privacy & Security) so scans can see every folder.

Runs natively on both Apple Silicon and Intel Macs.

## What it does

- **Smart Scan:** caches, logs, duplicates and old downloads in one click
- **Developer Junk:** Xcode DerivedData, npm / Yarn / Gradle / Cargo / Homebrew caches, old `node_modules` and `target` folders, Android emulators, iOS simulators and Docker's build cache
- **Startup Items:** see what starts by itself and switch off your own
- **Uninstaller:** every app with its size; removes an app together with the files it left in your Library
- **Large Files, Unused Files and Duplicates** in any folder, with duplicates checked byte for byte
- **Disk Overview** you can click through folder by folder, a **menu bar** summary that warns when space runs low, and a weekly cleanup reminder

Files go to the Trash and stay there until you empty it. Only iOS simulators and Docker's build cache are deleted permanently, and the app asks first.
