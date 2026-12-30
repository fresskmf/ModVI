use super::*;
use std::fs;
use std::time::UNIX_EPOCH;

struct Definition {
    name: &'static str,
    exe: &'static str,
    locations: &'static [&'static str],
    mode: &'static str,
}
const DEFINITIONS: &[Definition] = &[
    Definition {
        name: "VODKA Continued",
        exe: "vodka-continued.exe",
        locations: &["VODKA-Continued", "VODKA Continued"],
        mode: "Experimental",
    },
    Definition {
        name: "LARP",
        exe: "larp-launcher.exe",
        locations: &["LARP", "LARP More Better"],
        mode: "Experimental",
    },
    Definition {
        name: "VODKA",
        exe: "vodka.exe",
        locations: &["VODKA"],
        mode: "Managed",
    },
    Definition {
        name: "Tequila",
        exe: "tequila.exe",
        locations: &["tequila-n", "tequila"],
        mode: "Inventory only",
    },
];
fn file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !install::linked(&m))
}
fn identify(path: &Path) -> Option<&'static Definition> {
    let mut found = DEFINITIONS.iter().filter(|d| file(&path.join(d.exe)));
    let first = found.next()?;
    if found.next().is_some() {
        return None;
    }
    Some(first)
}
pub(super) fn known(path: &Path) -> bool {
    DEFINITIONS.iter().any(|d| file(&path.join(d.exe)))
}
fn safe(path: &Path) -> bool {
    ["", "mods", "plugins", "scripts"]
        .iter()
        .all(|d| match fs::symlink_metadata(path.join(d)) {
            Ok(m) => m.is_dir() && !install::linked(&m),
            Err(e) => !d.is_empty() && e.kind() == std::io::ErrorKind::NotFound,
        })
}
pub(crate) fn is_tequila(p: &Path) -> bool {
    safe(p) && identify(p).is_some_and(|d| d.name == "Tequila")
}
pub(super) fn writable(path: &Path) -> Option<&'static str> {
    let d = identify(path)?;
    (d.mode != "Inventory only" && safe(path)).then_some(d.name)
}
#[derive(Serialize)]
pub struct Report {
    path: PathBuf,
    name: String,
    mode: String,
    exe: String,
    stamp: String,
    folders: Vec<String>,
    signals: Vec<String>,
    identity: String,
}
pub(super) fn inspect(path: PathBuf) -> Result<Report, String> {
    if !path.is_absolute() || !path.is_dir() || !safe(&path) {
        return Err("Folder unavailable or linked. Select a separate installation with ordinary mod folders.".into());
    }
    let root = path.canonicalize().map_err(err)?;
    let d = identify(&path);
    let exe = if let Some(d) = d {
        d.exe.to_string()
    } else {
        fs::read_dir(&path)
            .map_err(err)?
            .flatten()
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
                    && file(&e.path())
            })
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .min()
            .ok_or("Choose the installation folder containing the runner executable.")?
    };
    let meta = fs::metadata(path.join(&exe)).map_err(err)?;
    let stamp = format!(
        "{}-{}",
        meta.len(),
        meta.modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |t| t.as_nanos())
    );
    let folders = ["mods", "plugins", "scripts", "mods/disabled"]
        .into_iter()
        .filter(|s| path.join(s).is_dir())
        .map(String::from)
        .collect();
    let mut signals = vec![];
    for (f, label) in [
        ("vise_core.dll", "VISE core present"),
        ("ViceHook.dll", "ViceHook DLL present"),
        ("tequila-launcher.exe", "Tequila launcher present"),
        ("tequila.json", "Tequila configuration"),
        ("mods/all-off.txt", "Global off marker present"),
        ("settings.ini", "Settings file present"),
    ] {
        if file(&path.join(f)) {
            signals.push(label.into())
        }
    }
    if known(&path) && d.is_none() {
        signals.push("Multiple runner signatures".into())
    }
    if d.is_some_and(|d| d.name == "Tequila") {
        signals.push("Manage VISE in ModVI Frameworks".into())
    }
    for f in ["README.md", "README.txt", "INSTALL.txt"] {
        let p = path.join(f);
        if file(&p)
            && fs::metadata(&p).is_ok_and(|m| m.len() <= 524288)
            && let Ok(text) = fs::read_to_string(p)
        {
            signals.extend(hints(&text).into_iter().map(|s| format!("{f} · {s}")));
            break;
        }
    }
    Ok(Report {
        identity: root.to_string_lossy().to_lowercase(),
        path,
        name: d.map_or("Custom runner", |d| d.name).into(),
        mode: d.map_or("Inventory only", |d| d.mode).into(),
        exe,
        stamp,
        folders,
        signals,
    })
}
pub(super) fn hints(text: &str) -> Vec<String> {
    let text = text.to_ascii_lowercase().replace('\\', "/");
    [
        "plugins/",
        "mods/",
        "scripts/",
        "vise",
        "vicehook",
        ".disabled",
    ]
    .into_iter()
    .filter(|s| text.contains(s))
    .map(|s| format!("Mentions {s}"))
    .collect()
}
#[tauri::command]
pub async fn inspect_runner(path: PathBuf) -> Result<Report, String> {
    inspect(path)
}
#[tauri::command]
pub async fn discover_runners(app: tauri::AppHandle) -> Result<Vec<Report>, String> {
    use tauri::Manager;
    let base = app.path().local_data_dir().map_err(err)?;
    let mut reports = vec![];
    for dir in [
        base.clone(),
        base.join("Programs"),
        app.path().data_dir().map_err(err)?,
    ] {
        for d in DEFINITIONS {
            for name in d.locations {
                let p = dir.join(name);
                if file(&p.join(d.exe))
                    && let Ok(r) = inspect(p)
                    && !reports.iter().any(|x: &Report| x.identity == r.identity)
                {
                    reports.push(r)
                }
            }
        }
    }
    #[cfg(windows)]
    for path in registered() {
        if known(&path)
            && let Ok(r) = inspect(path)
            && !reports.iter().any(|x| x.identity == r.identity)
        {
            reports.push(r)
        }
    }
    Ok(reports)
}
#[tauri::command]
pub async fn runner_inventory(runner: PathBuf) -> Result<Vec<Entry>, String> {
    inspect(runner.clone())?;
    scan_files(&runner, &Default::default(), &Default::default())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_modes() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path();
        for (exe, mode) in [
            ("other.exe", "Inventory only"),
            ("tequila.exe", "Inventory only"),
            ("vodka.exe", "Managed"),
            ("larp-launcher.exe", "Experimental"),
            ("vodka-continued.exe", "Experimental"),
        ] {
            let root = p.join(exe);
            fs::create_dir_all(root.join("mods")).unwrap();
            fs::write(root.join(exe), []).unwrap();
            fs::write(root.join("mods/demo.asi"), []).unwrap();
            let r = inspect(root.clone()).unwrap();
            assert_eq!(r.mode, mode);
            assert_eq!(writable(&root).is_some(), mode != "Inventory only");
            assert_eq!(
                scan_files(&root, &Default::default(), &Default::default())
                    .unwrap()
                    .len(),
                1
            );
            assert!(!root.join("modvi.db").exists());
        }
        let mixed = p.join("vodka.exe");
        fs::write(mixed.join("tequila.exe"), []).unwrap();
        assert!(writable(&mixed).is_none());
        assert!(inspect(p.join("missing")).is_err());
    }
}

#[cfg(windows)]
fn registered() -> Vec<PathBuf> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };
    let mut paths = vec![];
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let root = RegKey::predef(hive);
        for def in DEFINITIONS {
            let key = format!(
                r"Software\Microsoft\Windows\CurrentVersion\App Paths\{}",
                def.exe
            );
            if let Ok(value) = root
                .open_subkey(key)
                .and_then(|k| k.get_value::<String, _>(""))
                && let Some(path) = Path::new(value.trim_matches('"')).parent()
            {
                paths.push(path.to_owned());
            }
        }
        for key in [
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(list) = root.open_subkey(key) else {
                continue;
            };
            for id in list.enum_keys().flatten() {
                let Ok(app) = list.open_subkey(id) else {
                    continue;
                };
                let Ok(name) = app.get_value::<String, _>("DisplayName") else {
                    continue;
                };
                if DEFINITIONS
                    .iter()
                    .any(|d| name.to_lowercase().starts_with(&d.name.to_lowercase()))
                    && let Ok(folder) = app.get_value::<String, _>("InstallLocation")
                {
                    paths.push(PathBuf::from(folder.trim_matches('"')));
                }
            }
        }
    }
    paths.retain(|p| p.is_absolute() && !p.to_string_lossy().starts_with(['\\', '/']));
    paths
}

#[test]
#[ignore = "Checks only the two user-selected installations for detection. No writes."]
fn installed_detection() {
    for (dir, name, mode) in [
        ("VODKA", "VODKA", "Managed"),
        ("tequila-n", "Tequila", "Inventory only"),
    ] {
        let root = PathBuf::from(std::env::var_os("MODVI_DISCOVERY_BASE").unwrap()).join(dir);
        let r = inspect(root).unwrap();
        assert_eq!(r.name, name);
        assert_eq!(r.mode, mode);
        println!("{} {} {:?}", r.name, r.mode, r.folders);
    }
}
