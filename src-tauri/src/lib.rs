mod app_update;
mod github;
mod ownership;
mod runners;
fn runner_name(path: &Path) -> Option<&'static str> {
    runners::writable(path)
}
#[tauri::command]
fn discover_vodka(app: tauri::AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    let root = app.path().local_data_dir().ok()?.join("VODKA");
    (runner_name(&root) == Some("VODKA")).then_some(root)
}

#[tauri::command]
fn runner_label(runner: PathBuf) -> Option<&'static str> {
    runner_name(&runner)
}

fn manifests(root: &Path) -> Result<Vec<String>, String> {
    let mut rows = Vec::new();
    for item in WalkDir::new(root.join("mods"))
        .follow_root_links(false)
        .min_depth(2)
        .max_depth(2)
        .into_iter()
        .take(8192)
    {
        let entry = item.map_err(err)?;
        if !entry.file_type().is_file()
            || !entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("mod.json")
        {
            continue;
        }
        let data = std::fs::File::open(entry.path()).map_err(err)?;
        use std::io::Read;
        let parsed = serde_json::from_reader::<_, serde_json::Value>(data.take(1024 * 1024));
        let info = match parsed {
            Ok(v) if v["id"].is_string() => {
                format!("{} · {} · {}", v["id"], v["version"], v["framework"])
            }
            _ => "Unreadable or missing id".into(),
        };
        rows.push(format!("{} — {}", entry.path().display(), info));
    }
    Ok(rows)
}
#[tauri::command]
async fn keystone(app: tauri::AppHandle, doctor: bool) -> Result<String, String> {
    if !doctor {
        let Some(folder) = app
            .dialog()
            .file()
            .set_title("Select game folder containing mods")
            .blocking_pick_folder()
        else {
            return Ok(String::new());
        };
        let rows = manifests(&folder.into_path().map_err(err)?)?;
        return Ok(if rows.is_empty() {
            "No mods/*/mod.json found".into()
        } else {
            rows.join("\n")
        });
    }
    let Some(file) = app
        .dialog()
        .file()
        .set_title("Select trusted keystone.exe")
        .add_filter("Keystone", &["exe"])
        .blocking_pick_file()
    else {
        return Ok(String::new());
    };
    let exe = file.into_path().map_err(err)?;
    if !exe
        .file_name()
        .unwrap_or_default()
        .eq_ignore_ascii_case("keystone.exe")
    {
        return Err("Select keystone.exe".into());
    }
    if !app.dialog().message(format!("Run {} doctor using Keystone’s own configured game and port? Only continue if you trust this executable.",exe.display())).buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel).blocking_show(){return Ok(String::new())}
    tauri::async_runtime::spawn_blocking(move || {
        let out = std::process::Command::new(&exe)
            .arg("doctor")
            .current_dir(exe.parent().ok_or("Missing directory")?)
            .output()
            .map_err(err)?;
        Ok(format!(
            "{}\n{}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    })
    .await
    .map_err(err)?
}
mod install;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri_plugin_dialog::DialogExt;
use walkdir::WalkDir;

#[derive(Debug, Serialize)]
struct Entry {
    framework: bool,
    verified: Option<bool>,
    owner: Option<String>,
    path: String,
    size: u64,
    kind: String,
}

fn scan(root: &Path) -> Result<Vec<Entry>, String> {
    scan_owned(root, &Default::default())
}
fn scan_owned(
    root: &Path,
    owners: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<Entry>, String> {
    scan_claims(root, owners, &ownership::frameworks(root))
}
fn scan_claims(
    root: &Path,
    owners: &std::collections::BTreeMap<String, String>,
    claims: &ownership::Claims,
) -> Result<Vec<Entry>, String> {
    if runner_name(root).is_none() {
        return Err("Select a supported runner folder.".into());
    }
    scan_files(root, owners, claims)
}
fn scan_files(
    root: &Path,
    owners: &std::collections::BTreeMap<String, String>,
    claims: &ownership::Claims,
) -> Result<Vec<Entry>, String> {
    let mut items = vec![];
    for dir in ["mods", "plugins", "scripts"] {
        let base = root.join(dir);
        if !base.try_exists().map_err(err)? {
            continue;
        }
        for item in WalkDir::new(base).follow_root_links(false).max_depth(8) {
            let item = item.map_err(err)?;
            if !item.file_type().is_file() {
                continue;
            }
            let path = item.path();
            let ext = path
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let relative = path
                .strip_prefix(root)
                .map_err(err)?
                .to_string_lossy()
                .replace('\\', "/")
                .to_lowercase();
            let claim = claims.get(&relative);
            let owner = claim
                .map(|c| c.name.clone())
                .or_else(|| owners.get(&relative).cloned());
            let kind = match ext.as_str() {
                "asi" | "dll" | "luau" | "lua" => ext.to_uppercase(),
                "disabled" => "Disabled file".to_owned(),
                _ if owner.is_some() => {
                    if ext.is_empty() {
                        "Data".into()
                    } else {
                        ext.to_uppercase()
                    }
                }
                _ => continue,
            };
            items.push(Entry {
                framework: claim.is_some_and(|c| c.framework),
                verified: claim.map(|c| ownership::matches(path, c)),
                owner,
                path: path
                    .strip_prefix(root)
                    .map_err(err)?
                    .to_string_lossy()
                    .into_owned(),
                size: item.metadata().map_err(err)?.len(),
                kind,
            });
        }
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(items)
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn library_file(folder: &Path) -> PathBuf {
    let current = folder.join("modvi.db");
    let legacy = folder.join("sidelane.db");
    if !current.exists() && legacy.is_file() {
        legacy
    } else {
        current
    }
}

fn database(folder: &Path) -> Result<Connection, String> {
    let resolved = folder.canonicalize().map_err(err)?;
    if resolved.join("snapshot.json").exists() {
        return Err("Restore the backup to a new folder in Settings first.".into());
    }
    for ancestor in resolved.ancestors() {
        if runners::known(ancestor) {
            return Err("Choose a library outside the runner installation.".into());
        }
    }
    if !folder.is_dir() {
        return Err("Library unavailable. Reconnect the drive or select a library.".into());
    }
    let file = library_file(folder);
    let new = !file.try_exists().map_err(err)?;
    if new {
        if std::fs::read_dir(folder).map_err(err)?.next().is_some() {
            return Err("Choose an empty folder or an existing ModVI library.".into());
        }
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&file)
            .map_err(err)?;
    } else if file.is_symlink() || !file.is_file() {
        return Err("Invalid library file.".into());
    }
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
    if new {
        db.execute_batch("BEGIN; PRAGMA application_id=1397310533;
          CREATE TABLE inventory(runner TEXT PRIMARY KEY, snapshot TEXT NOT NULL, scanned INTEGER NOT NULL);
          COMMIT;").map_err(err)?;
    }
    let code: i64 = db
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .map_err(err)?;
    if code != 1397310533 {
        return Err("Unrecognized database. Choose a ModVI library.".into());
    }
    Ok(db)
}

#[tauri::command]
async fn choose_folder(app: tauri::AppHandle, library: bool) -> Result<Option<PathBuf>, String> {
    let Some(folder) = app
        .dialog()
        .file()
        .set_title(if library {
            "Choose an empty folder or ModVI library"
        } else {
            "Select the runner installation folder"
        })
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let path = folder.into_path().map_err(err)?;
    if library {
        database(&path)?;
    } else {
        runners::inspect_runner(path.clone()).await?;
    }
    Ok(Some(path))
}

#[tauri::command]
async fn inventory(runner: PathBuf, library: Option<PathBuf>) -> Result<Vec<Entry>, String> {
    if let Some(dir) = library {
        if !library_file(&dir).is_file() {
            return Err("Library unavailable. Reconnect or reselect the library.".into());
        }
        if dir
            .canonicalize()
            .map_err(err)?
            .starts_with(runner.canonicalize().map_err(err)?)
        {
            return Err("Choose a library outside the runner folder.".into());
        }
        let db = database(&dir)?;
        let owners = install::manage::inventory_owners(&db, &runner)?;
        let items = scan_claims(&runner, &owners, &ownership::load(&runner, &db)?)?;
        db.execute(
            "INSERT OR REPLACE INTO inventory VALUES (?1,?2,unixepoch())",
            (
                runner.to_string_lossy().as_ref(),
                serde_json::to_string(&items).map_err(err)?,
            ),
        )
        .map_err(err)?;
        return Ok(items);
    }
    scan(&runner)
}

fn inventory_folder(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() || runners::inspect(root.to_owned()).is_err() {
        return Err("Choose a runner first.".into());
    }
    let mut parts = relative.components();
    let Some(std::path::Component::Normal(base)) = parts.next() else {
        return Err("Invalid inventory path.".into());
    };
    if base != "mods" && base != "plugins" && base != "scripts" {
        return Err("Not an inventory folder.".into());
    }
    let mut path = root.join(base);
    let root = root.canonicalize().map_err(err)?;
    for part in parts {
        let std::path::Component::Normal(name) = part else {
            return Err("Invalid file path.".into());
        };
        if name.to_string_lossy().contains(':') {
            return Err("Invalid file name.".into());
        }
        path.push(name);
    }
    if !path.is_file() || !path.canonicalize().map_err(err)?.starts_with(&root) {
        return Err("File moved or unavailable. Rescan Inventory.".into());
    }
    let folder = path.parent().ok_or("Missing parent folder.")?;
    if !folder.canonicalize().map_err(err)?.starts_with(root) {
        return Err("Folder outside runner.".into());
    }
    Ok(folder.to_owned())
}
#[tauri::command]
fn open_inventory_folder(runner: PathBuf, path: PathBuf) -> Result<(), String> {
    let folder = inventory_folder(&runner, &path)?;
    let explorer = PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows unavailable")?)
        .join("explorer.exe");
    std::process::Command::new(explorer)
        .arg(folder)
        .spawn()
        .map_err(err)?;
    Ok(())
}
#[test]
fn inventory_links_are_scoped() {
    let r = tempfile::tempdir().unwrap();
    let root = r.path();
    let folder = root.join("mods/sub folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(root.join("vodka.exe"), []).unwrap();
    std::fs::write(folder.join("file.ini"), []).unwrap();
    let items = scan_owned(
        root,
        &[(
            "mods/sub folder/file.ini".to_string(),
            "Example".to_string(),
        )]
        .into(),
    )
    .unwrap();
    assert_eq!(items[0].owner.as_deref(), Some("Example"));
    assert_eq!(
        inventory_folder(root, Path::new("mods/sub folder/file.ini")).unwrap(),
        folder
    );
    for f in ["mods/../vodka.exe", "vodka.exe", "mods/missing.dll"] {
        assert!(inventory_folder(root, Path::new(f)).is_err())
    }
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(install::Pending::default())
        .setup(|app| {
            use tauri::Manager;
            let mut window =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            // Preserve existing preview preferences without moving WebView files.
            let legacy = app.path().local_data_dir()?.join("app.sidelane.desktop");
            if legacy.join("EBWebView").is_dir()
                && !app.path().app_local_data_dir()?.join("EBWebView").exists()
            {
                window = window.data_directory(legacy);
            }
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            choose_folder,
            discover_vodka,
            runners::inspect_runner,
            runners::discover_runners,
            runners::runner_inventory,
            github::runner_readme,
            inventory,
            open_inventory_folder,
            install::inspect_local,
            install::remap,
            install::discard,
            install::install_native,
            install::history,
            install::extras::drop_package,
            install::assisted::stage_setup,
            install::assisted::setup_records,
            install::manage::manage,
            install::manage::shared::shared_library,
            install::manage::logical_inventory,
            runner_label,
            keystone,
            github::dependency,
            github::framework_status,
            github::dependencies::dependency_docs,
            github::vise::install_vise,
            github::vise::uninstall_vise,
            github::vise::review_vise_copies,
            github::zip_link,
            install::snapshot::library_snapshot,
            install::manage::approve,
            install::manage::build_folder,
            install::manage::profile_file,
            github::github_preview,
            github::check_release,
            app_update::app_update_status,
            app_update::download_app_update,
            github::collections::collection_catalog,
            github::collections::install_collection,
            github::github_release
        ])
        .run(tauri::generate_context!())
        .expect("error while running ModVI");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_inventory() {
        let dir = std::env::temp_dir().join(format!(
            "modvi-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        assert!(scan(&dir).is_err());
        let db = database(&dir).unwrap();
        drop(db);
        assert!(database(&dir).is_ok());
        std::fs::rename(dir.join("modvi.db"), dir.join("sidelane.db")).unwrap();
        assert!(database(&dir).is_ok());
        assert!(!dir.join("modvi.db").exists());
        let game = dir.join("test-game");
        std::fs::create_dir_all(game.join("mods")).unwrap();
        for f in ["vodka.exe", "mods/example.DLL", "mods/options.ini"] {
            std::fs::write(game.join(f), b"fixture").unwrap()
        }
        assert!(database(&game).is_err());
        std::fs::create_dir(game.join("empty")).unwrap();
        assert!(database(&game.join("empty")).is_err());
        assert!(!game.join("empty/modvi.db").exists());
        let found = scan(&game).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size, 7);
        assert_eq!(
            std::fs::read(game.join("mods/example.DLL")).unwrap(),
            b"fixture"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn manifest_preview() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("mods/example");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("mod.json"),
        br#"{"id":"test.package","version":"1"}"#,
    )
    .unwrap();
    assert!(manifests(dir.path()).unwrap()[0].contains("test.package"));
    std::fs::write(folder.join("mod.json"), "bad").unwrap();
    assert!(manifests(dir.path()).unwrap()[0].contains("Unreadable"));
}
