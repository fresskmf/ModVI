use super::*;
use std::collections::BTreeMap;
type Index = BTreeMap<String, String>;

fn stamp() -> Result<u128> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(err)?
        .as_nanos())
}

fn hash(p: &Path) -> Result<String> {
    let meta = fs::symlink_metadata(p).map_err(err)?;
    if linked(&meta) || !meta.is_file() {
        return Err("Expected a plain backup file".into());
    }
    let mut sha = Sha256::new();
    std::io::copy(&mut fs::File::open(p).map_err(err)?, &mut sha).map_err(err)?;
    Ok(format!("{:x}", sha.finalize()))
}

fn index(base: &Path) -> Result<Index> {
    let mut map = Index::new();
    map.insert("modvi.db".into(), hash(&library_file(base))?);
    let packages = base.join("packages");
    if packages.try_exists().map_err(err)? {
        for item in WalkDir::new(&packages).follow_root_links(false) {
            let e = item.map_err(err)?;
            if linked(&fs::symlink_metadata(e.path()).map_err(err)?) {
                return Err("Linked package folder or file".into());
            }
            if e.file_type().is_dir() {
                continue;
            }
            let rel = e
                .path()
                .strip_prefix(base)
                .map_err(err)?
                .to_str()
                .ok_or("Invalid package filename")?
                .replace('\\', "/");
            for part in rel.split('/') {
                valid(part)?
            }
            map.insert(rel, hash(e.path())?);
        }
    }
    Ok(map)
}

fn verify(base: &Path) -> Result<Index> {
    let path = base.join("snapshot.json");
    hash(&path)?;
    let expected: Index = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
    let actual = index(base)?;
    if actual != expected {
        return Err("Backup integrity check failed. Missing, unexpected or modified files.".into());
    }
    let db = Connection::open_with_flags(
        base.join("modvi.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(err)?;
    let ok: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(err)?;
    let app: i64 = db
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .map_err(err)?;
    if ok != "ok" || app != 1397310533 {
        return Err("Invalid ModVI snapshot".into());
    }
    Ok(actual)
}

fn transfer(source: &Path, parent: &Path, restore: bool) -> Result<PathBuf> {
    let src = source.canonicalize().map_err(err)?;
    let dest = parent.canonicalize().map_err(err)?;
    if dest.starts_with(&src)
        || dest
            .ancestors()
            .any(|p| crate::runner_name(p).is_some() || library_file(p).exists())
    {
        return Err("Choose a destination outside all libraries and runners.".into());
    }
    let dir = dest.join(format!(
        "ModVI-{}-{}",
        if restore { "restored" } else { "backup" },
        stamp()?
    ));
    let ready = if restore { Some(verify(&src)?) } else { None };
    fs::create_dir(&dir).map_err(err)?;
    let expected = if let Some(map) = ready {
        map
    } else {
        let db = open_db(&src)?;
        db.execute(
            "VACUUM INTO ?1",
            [dir.join("modvi.db").to_str().ok_or("Invalid backup path")?],
        )
        .map_err(err)?;
        let mut map = Index::new();
        map.insert("modvi.db".into(), hash(&dir.join("modvi.db"))?);
        let package = src.join("packages");
        if package.try_exists().map_err(err)? {
            let mut all = index(&src)?;
            all.remove("modvi.db");
            map.extend(all);
        }
        map
    };
    for (rel, h) in &expected {
        if !restore && rel == "modvi.db" {
            continue;
        }
        let to = dir.join(rel);
        fs::create_dir_all(to.parent().ok_or("No parent")?).map_err(err)?;
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)
            .map_err(err)?;
        std::io::copy(&mut fs::File::open(src.join(rel)).map_err(err)?, &mut out).map_err(err)?;
        out.sync_all().map_err(err)?;
        if hash(&to)? != *h {
            return Err("Copy changed during backup. Retry in a new folder.".into());
        }
    }
    if index(&dir)? != expected {
        return Err("Incomplete copy".into());
    }
    if !restore {
        fs::write(
            dir.join("snapshot.json"),
            serde_json::to_vec(&expected).map_err(err)?,
        )
        .map_err(err)?;
        verify(&dir)?;
    }
    Ok(dir)
}

#[tauri::command]
pub async fn library_snapshot(
    app: tauri::AppHandle,
    library: PathBuf,
    mode: String,
) -> Result<Option<PathBuf>> {
    let pick = |title: &str| -> Result<Option<PathBuf>> {
        app.dialog()
            .file()
            .set_title(title)
            .blocking_pick_folder()
            .map(|p| p.into_path().map_err(err))
            .transpose()
    };
    let src = if mode == "backup" {
        library
    } else {
        let Some(path) = pick("Choose a trusted ModVI backup folder containing snapshot.json")?
        else {
            return Ok(None);
        };
        path
    };
    let dest = if mode == "verify" {
        None
    } else {
        let Some(path) =
            pick("Choose a parent folder for a new copy outside the game and library")?
        else {
            return Ok(None);
        };
        Some(path)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = manage::LOCK.lock().map_err(err)?;
        if let Some(dest) = dest {
            transfer(&src, &dest, mode == "restore").map(Some)
        } else {
            verify(&src)?;
            Ok(Some(src))
        }
    })
    .await
    .map_err(err)?
}

#[test]
fn snapshot_roundtrip() -> Result<()> {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    database(src.path())?;
    fs::create_dir(src.path().join("packages")).unwrap();
    fs::write(src.path().join("packages/a"), "test").unwrap();
    let backup = transfer(src.path(), out.path(), false)?;
    let copy = transfer(&backup, out.path(), true)?;
    database(&copy)?;
    assert_eq!(fs::read(copy.join("packages/a")).unwrap(), b"test");
    fs::write(backup.join("packages/a"), "changed").unwrap();
    assert!(verify(&backup).is_err());
    assert!(transfer(&backup, out.path(), true).is_err());
    Ok(())
}
