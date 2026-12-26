mod github;
mod install;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri_plugin_dialog::DialogExt;
use walkdir::WalkDir;

#[derive(Debug, Serialize)]
struct Entry {
    path: String,
    size: u64,
    kind: String,
}

fn scan(root: &Path) -> Result<Vec<Entry>, String> {
    if !root.join("vodka.exe").is_file() {
        return Err("Select the original VODKA folder containing vodka.exe.".into());
    }
    let mut items = vec![];
    for dir in ["mods", "plugins"] {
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
            let kind = match ext.as_str() {
                "asi" | "dll" | "luau" | "lua" => ext.to_uppercase(),
                "disabled" => "Disabled file".to_owned(),
                _ => continue,
            };
            items.push(Entry {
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
    for ancestor in resolved.ancestors() {
        if ancestor.join("vodka.exe").try_exists().map_err(err)? {
            return Err("Choose a library outside the VODKA installation.".into());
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
            "Select the folder containing vodka.exe"
        })
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let path = folder.into_path().map_err(err)?;
    if library {
        database(&path)?;
    } else if !path.join("vodka.exe").is_file() {
        return Err("Choose the folder containing vodka.exe.".into());
    }
    Ok(Some(path))
}

#[tauri::command]
async fn inventory(runner: PathBuf, library: Option<PathBuf>) -> Result<Vec<Entry>, String> {
    let items = scan(&runner)?;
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
        db.execute(
            "INSERT OR REPLACE INTO inventory VALUES (?1,?2,unixepoch())",
            (
                runner.to_string_lossy().as_ref(),
                serde_json::to_string(&items).map_err(err)?,
            ),
        )
        .map_err(err)?;
    }
    Ok(items)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            inventory,
            install::inspect_local,
            install::discard,
            install::install_native,
            install::history,
            install::extras::drop_package,
            install::extras::guide,
            install::manage::manage,
            install::manage::approve,
            install::manage::build_folder,
            install::manage::profile_file,
            github::github_preview,
            github::check_release,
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
