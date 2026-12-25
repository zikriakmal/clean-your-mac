//! Space held by Docker, iOS simulators and Android emulators. Android files go to the Trash;
//! Docker and simulators can only be cleaned by their own tools, which delete permanently.

use crate::scan::{Item, Progress, measure_items};
use crate::system::home;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Docker can hang when its engine is stuck; give up on reading its sizes after this long.
const DOCKER_TIMEOUT: Duration = Duration::from_secs(30);

/// Something only its own tool can remove. This skips the Trash, so it can't be undone.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    /// The engine's address is kept, so only the engine that was measured is ever cleaned.
    DockerBuildCache {
        docker: PathBuf,
        host: String,
    },
    Simulator {
        udid: String,
    },
}

impl Tool {
    /// Deletes it for good. Can take minutes, so call it off the UI thread.
    pub fn delete(&self) -> Result<(), String> {
        match self {
            Tool::DockerBuildCache { docker, host } => {
                run(Command::new(docker)
                    .args(["--host", host, "builder", "prune", "--all", "--force"]))
            }
            Tool::Simulator { udid } => {
                let list = simctl_list().ok_or("Could not ask Xcode about its simulators.")?;
                if parse_simulators(&list)
                    .iter()
                    .any(|s| s.udid == *udid && s.booted)
                {
                    return Err("The simulator is running. Shut it down first.".into());
                }
                run(Command::new("xcrun").args(["simctl", "delete", udid]))
            }
        }
    }
}

fn run(command: &mut Command) -> Result<(), String> {
    let out = command.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Docker's build cache, if Docker is running on this Mac and has any.
pub fn docker_build_cache(progress: &Progress) -> Option<Item> {
    // Apps opened from Finder don't get the shell's PATH.
    let docker = [
        PathBuf::from("/usr/local/bin/docker"),
        PathBuf::from("/opt/homebrew/bin/docker"),
        home().join(".docker/bin/docker"),
        home().join(".orbstack/bin/docker"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin/docker"),
    ]
    .into_iter()
    .find(|p| p.exists())?;
    docker_build_cache_of(docker, progress)
}

fn docker_build_cache_of(docker: PathBuf, progress: &Progress) -> Option<Item> {
    progress.begin("Asking Docker about its build cache", 0);
    let context = ["context", "inspect", "-f", "{{.Endpoints.docker.Host}}"];
    let host = output(Command::new(&docker).args(context), progress)?;
    let host = host.trim().to_string();
    // Anything else is another machine: its cache takes no space here and may be shared.
    if !host.starts_with("unix://") {
        return None;
    }
    let df = ["system", "df", "--format", "{{.Type}}\t{{.Reclaimable}}"];
    let table = output(
        Command::new(&docker).args(["--host", &host]).args(df),
        progress,
    )?;
    let size = parse_build_cache(&table).filter(|&size| size > 0)?;

    let mut item = Item::new(
        home().join("Library/Containers/com.docker.docker"),
        size,
        false,
    );
    item.label = "Docker build cache".into();
    item.note = "Docker rebuilds it when needed. Deletes permanently.".into();
    item.tool = Some(Tool::DockerBuildCache { docker, host });
    Some(item)
}

/// The command's output, or None if it failed, took too long or the scan was cancelled.
fn output(command: &mut Command, progress: &Progress) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if progress.is_cancelled() || started.elapsed() > DOCKER_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Reclaimable bytes from the "Build Cache" line: `20.53GB` or `611MB (41%)`.
fn parse_build_cache(table: &str) -> Option<u64> {
    let size = table
        .lines()
        .find_map(|line| line.strip_prefix("Build Cache\t"))?
        .split_whitespace()
        .next()?;
    let (number, unit) = size.split_at(size.find(|c: char| c.is_ascii_alphabetic())?);
    let scale = match unit {
        "B" => 1e0,
        "kB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((number.parse::<f64>().ok()? * scale) as u64)
}

struct Simulator {
    name: String,
    runtime: String,
    udid: String,
    booted: bool,
}

/// Every simulator with the space its data takes.
pub fn simulators(progress: &Progress) -> Vec<Item> {
    let devices = home().join("Library/Developer/CoreSimulator/Devices");
    // Without developer tools, calling xcrun would pop up an offer to install them.
    if !devices.exists() {
        return vec![];
    }
    progress.begin("Looking for simulators", 0);
    let found = parse_simulators(&simctl_list().unwrap_or_default());
    let items = found
        .into_iter()
        .map(|sim| {
            let mut item = Item::new(devices.join(&sim.udid), 0, true);
            item.label = sim.name;
            let running = if sim.booted { "Running now. " } else { "" };
            item.note = format!("{} simulator. {running}Deletes permanently.", sim.runtime);
            item.tool = Some(Tool::Simulator { udid: sim.udid });
            item
        })
        .collect();
    measure_items(items, progress)
}

fn simctl_list() -> Option<String> {
    let out = Command::new("xcrun")
        .args(["simctl", "list", "devices"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Reads `simctl list devices`: `-- iOS 27.3 --` headings, then `iPad mini (A20 Pro) (UDID) (Shutdown)`.
fn parse_simulators(list: &str) -> Vec<Simulator> {
    let mut runtime = "";
    let mut found = vec![];
    for line in list.lines() {
        if let Some(heading) = line.strip_prefix("-- ") {
            runtime = heading.trim_end_matches(" --");
            if runtime.starts_with("Unavailable") {
                runtime = "Unavailable";
            }
            continue;
        }
        // Names can contain brackets too, so look for the one that holds an id.
        let Some((name, udid, state)) = line.match_indices(" (").find_map(|(at, open)| {
            let (udid, state) = line[at + open.len()..].split_once(')')?;
            let is_udid =
                udid.len() == 36 && udid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
            is_udid.then_some((&line[..at], udid, state))
        }) else {
            continue;
        };
        found.push(Simulator {
            name: name.trim().into(),
            runtime: runtime.into(),
            udid: udid.into(),
            booted: !state.trim_start().starts_with("(Shutdown)"),
        });
    }
    found
}

/// Android emulators and the system images they start from, not measured yet.
pub fn android(home: &Path) -> Vec<Item> {
    let subfolders = |dir: PathBuf| -> Vec<PathBuf> {
        let entries = fs::read_dir(dir).into_iter().flatten().flatten();
        entries.map(|e| e.path()).filter(|p| p.is_dir()).collect()
    };
    let avds: Vec<PathBuf> = subfolders(home.join(".android/avd"))
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "avd"))
        .collect();
    let configs: Vec<(String, String)> = avds
        .iter()
        .map(|avd| {
            let config = fs::read_to_string(avd.join("config.ini")).unwrap_or_default();
            (avd_name(avd), config)
        })
        .collect();

    let mut items = vec![];
    for avd in avds {
        let mut item = Item::new(avd.clone(), 0, true);
        item.label = avd_name(&avd);
        item.note = "Android emulator, with the apps and data on it.".into();
        items.push(item);
    }
    // <sdk>/system-images/android-35/google_apis/arm64-v8a
    let images = home.join("Library/Android/sdk/system-images");
    let variants = subfolders(images.clone()).into_iter().flat_map(subfolders);
    for image in variants.flat_map(subfolders) {
        let id = image.strip_prefix(&images).unwrap_or(&image);
        let id = id.display().to_string();
        let users: Vec<&str> = configs
            .iter()
            .filter(|(_, config)| config.contains(&format!("system-images/{id}")))
            .map(|(name, _)| name.as_str())
            .collect();
        let mut item = Item::new(image, 0, true);
        item.note = if users.is_empty() {
            "Android system image. No emulator uses it.".into()
        } else {
            format!("Android system image. Needed by {}.", users.join(", "))
        };
        item.label = id;
        items.push(item);
    }
    items
}

fn avd_name(avd: &Path) -> String {
    avd.file_stem().unwrap_or_default().to_string_lossy().into()
}

/// The small file next to an emulator's folder that lists it in Android Studio.
pub fn avd_ini(path: &Path) -> Option<PathBuf> {
    let ini = path.with_extension("ini");
    (path.extension()? == "avd" && ini.exists()).then_some(ini)
}

/// True if `path` is an Android emulator that's open: moving its disk away would break it.
pub fn is_running_emulator(path: &Path) -> bool {
    if path.extension().is_none_or(|e| e != "avd") {
        return false;
    }
    let Ok(out) = Command::new("ps").args(["-axo", "args="]).output() else {
        return true; // can't tell, so leave it alone
    };
    runs_emulator(&String::from_utf8_lossy(&out.stdout), &avd_name(path))
}

/// Emulators are started as `emulator -avd Pixel_9` or `emulator @Pixel_9`.
fn runs_emulator(processes: &str, name: &str) -> bool {
    processes.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (line.contains("emulator") || line.contains("qemu-system"))
            && (words.contains(&format!("@{name}").as_str())
                || words.windows(2).any(|w| w == ["-avd", name]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cym-tools-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A stand-in for `docker` that logs what it was asked to do.
    fn fake_docker(dir: &Path, host: &str) -> PathBuf {
        let docker = dir.join("docker");
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{}/log'\ncase \"$*\" in\n\
             context*) echo '{host}';;\n\
             *'system df'*) printf 'Images\\t611MB (41%%)\\nBuild Cache\\t20.53GB\\n';;\nesac\n",
            dir.display()
        );
        fs::write(&docker, script).unwrap();
        fs::set_permissions(&docker, fs::Permissions::from_mode(0o755)).unwrap();
        docker
    }

    #[test]
    fn docker_cleans_only_the_build_cache_it_measured() {
        let dir = temp_dir("docker");
        let docker = fake_docker(&dir, "unix:///run/me.sock");
        let item = docker_build_cache_of(docker, &Progress::default()).unwrap();
        assert_eq!(item.size, 20_530_000_000);
        assert!(!item.selected);
        item.tool.unwrap().delete().unwrap();
        let log = fs::read_to_string(dir.join("log")).unwrap();
        assert_eq!(
            log.lines().last(),
            Some("--host unix:///run/me.sock builder prune --all --force")
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn docker_on_another_machine_is_left_alone() {
        let dir = temp_dir("remote");
        let docker = fake_docker(&dir, "ssh://me@server");
        assert!(docker_build_cache_of(docker, &Progress::default()).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_docker_sizes() {
        let size = |s: &str| parse_build_cache(&format!("Images\t1GB\nBuild Cache\t{s}\n"));
        assert_eq!(size("0B"), Some(0));
        assert_eq!(size("1.5kB (3%)"), Some(1500));
        assert_eq!(size("lots"), None);
        assert_eq!(parse_build_cache("Images\t1GB\n"), None);
    }

    #[test]
    fn reads_simulators() {
        let list = "== Devices ==\n-- iOS 27.3 --\n\
            \x20   iPhone 17 (0A1B2C3D-0000-1111-2222-333344445555) (Booted) \n\
            \x20   iPad mini (A20 Pro) (AAAAAAAA-0000-1111-2222-333344445555) (Shutdown) \n\
            -- Unavailable: com.apple.CoreSimulator.SimRuntime.iOS-18-0 --\n\
            \x20   Old (BBBBBBBB-0000-1111-2222-333344445555) (Shutdown) (unavailable, runtime missing)\n";
        let found: Vec<_> = parse_simulators(list)
            .into_iter()
            .map(|s| (s.name, s.runtime, s.booted))
            .collect();
        let expect = |n: &str, r: &str, b| (n.to_string(), r.to_string(), b);
        assert_eq!(
            found,
            [
                expect("iPhone 17", "iOS 27.3", true),
                expect("iPad mini (A20 Pro)", "iOS 27.3", false),
                expect("Old", "Unavailable", false),
            ]
        );
    }

    #[test]
    fn lists_emulators_and_who_needs_each_image() {
        let home = temp_dir("android");
        let avd = home.join(".android/avd/Pixel_9.avd");
        let images = home.join("Library/Android/sdk/system-images");
        fs::create_dir_all(&avd).unwrap();
        fs::write(home.join(".android/avd/Pixel_9.ini"), "").unwrap();
        fs::write(
            avd.join("config.ini"),
            "image.sysdir.1=system-images/android-37/google_apis/arm64-v8a/\n",
        )
        .unwrap();
        fs::create_dir_all(images.join("android-37/google_apis/arm64-v8a")).unwrap();
        fs::create_dir_all(images.join("android-33/google_apis/arm64-v8a")).unwrap();

        let mut items = android(&home);
        items.sort_by_key(|i| i.name());
        assert!(items.iter().all(|i| !i.selected && i.tool.is_none()));
        let found: Vec<_> = items.iter().map(|i| (i.name(), i.note.as_str())).collect();
        assert_eq!(found[0].0, "Pixel_9");
        assert_eq!(found[1].0, "android-33/google_apis/arm64-v8a");
        assert!(found[1].1.contains("No emulator uses it"));
        assert!(found[2].1.contains("Needed by Pixel_9"));

        assert_eq!(avd_ini(&avd), Some(home.join(".android/avd/Pixel_9.ini")));
        assert_eq!(avd_ini(&images), None);
        fs::remove_dir_all(&home).unwrap();
    }

    /// Run with `cargo test -- --ignored`: needs Xcode. Creates a simulator and deletes only that one.
    #[test]
    #[ignore]
    fn deletes_one_simulator() {
        let out = Command::new("xcrun")
            .args(["simctl", "create", "cym-test", "iPhone 17"])
            .output()
            .unwrap();
        let udid = String::from_utf8(out.stdout).unwrap().trim().to_string();
        assert_eq!(udid.len(), 36, "could not create a simulator");
        let ids = || -> Vec<String> {
            let list = parse_simulators(&simctl_list().unwrap());
            list.into_iter().map(|s| s.udid).collect()
        };
        let mut before = ids();
        assert!(before.contains(&udid));
        Tool::Simulator { udid: udid.clone() }.delete().unwrap();
        before.retain(|id| *id != udid);
        assert_eq!(ids(), before);
    }

    #[test]
    fn notices_a_running_emulator() {
        let ps = "/sdk/emulator/qemu/darwin-aarch64/qemu-system-aarch64 -avd Pixel_9 -no-window\n\
                  /sdk/emulator/emulator @Pixel_Tablet\nvim -avd Pixel_7\n";
        assert!(runs_emulator(ps, "Pixel_9"));
        assert!(runs_emulator(ps, "Pixel_Tablet"));
        assert!(!runs_emulator(ps, "Pixel"));
        assert!(!runs_emulator(ps, "Pixel_7"));
    }
}
