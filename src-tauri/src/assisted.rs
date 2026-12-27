use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tauri::Manager;
type Hashes = BTreeMap<String, String>;
#[derive(Serialize, Deserialize)]
struct Record {
    source: String,
    installer: String,
    expected: Hashes,
    prior: Hashes,
    archive: String,
    status: String,
    checked: String,
}

pub(crate) fn tracked(db: &Connection, root: &Path) -> Result<Vec<(String, String, String)>> {
    let mut files = vec![];
    if db.table_exists(None, "assisted").map_err(err)? {
        let mut stmt = db
            .prepare("SELECT record FROM assisted WHERE runner=?1 ORDER BY id DESC")
            .map_err(err)?;
        let rows = stmt
            .query_map(
                [root.canonicalize().map_err(err)?.to_string_lossy()],
                |row| row.get::<_, String>(0),
            )
            .map_err(err)?;
        for row in rows {
            let rec: Record = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
            if matches!(rec.status.as_str(), "Files verified" | "Review changes") {
                for (key, hash) in rec.expected {
                    files.push((key, rec.source.clone(), hash));
                }
            }
        }
    }
    Ok(files)
}

fn connect(library: &Path) -> Result<Connection> {
    let db = open_db(library)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS assisted(id INTEGER PRIMARY KEY,runner TEXT NOT NULL,record TEXT NOT NULL);").map_err(err)?;
    Ok(db)
}

fn verify(root: &Path, record: &mut Record) -> Result<()> {
    let mut matched = 0;
    let mut changed = false;
    for (f, h) in &record.expected {
        if manage::read(root, f)?.as_deref().map(digest).as_ref() == Some(h) {
            matched += 1;
            changed |= record.prior.get(f) != Some(h);
        }
    }
    let count = record.expected.len();
    record.checked = if count == 0 {
        "No known payload. Confirm in the publisher’s setup log.".into()
    } else {
        format!("{matched} of {count} payload files match. Settings excluded.")
    };
    if count > 0 && count == matched && (changed || record.status == "Files verified") {
        record.status = "Files verified".into();
    } else if record.status == "Files verified" {
        record.status = "Review changes".into();
    }
    Ok(())
}

fn save(db: &Connection, runner: &Path, id: i64, record: &Record) -> Result<()> {
    db.execute(
        "UPDATE assisted SET record=?1 WHERE id=?2 AND runner=?3",
        params![
            serde_json::to_string(record).map_err(err)?,
            id,
            runner.to_string_lossy()
        ],
    )
    .map_err(err)?;
    Ok(())
}

fn register(pack: &Package, setup: &Path) -> Result<i64> {
    let _guard = manage::LOCK.lock().map_err(err)?;
    let p = &pack.preview;
    let db = connect(&pack.library)?;
    manage::reserve_check(&db, &p.runner, &p.receipt.files)?;
    let mut prior = Hashes::new();
    let mut expected = Hashes::new();
    let mut previous = vec![];
    let mut limit = LIMIT;
    for (f, b) in &pack.data {
        if !manage::config(f) {
            expected.insert(f.clone(), digest(b));
        }
        if let Some(old) = manage::read(&p.runner, f)? {
            limit = limit
                .checked_sub(old.len() as u64)
                .ok_or("Existing payload exceeds backup limit")?;
            prior.insert(f.clone(), digest(&old));
            previous.push((analysis::location(f), old));
        }
    }
    vault::save(
        &pack.library,
        &p.receipt.source,
        &p.manifest,
        &pack.original,
    )?;
    let archive = format!(
        "packages/assisted-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(err)?
            .as_nanos()
    );
    let base = pack.library.join(&archive);
    fs::create_dir(&base).map_err(err)?;
    for (f, bytes) in previous {
        let out = base.join(f);
        fs::create_dir_all(out.parent().unwrap()).map_err(err)?;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&out)
            .map_err(err)?
            .write_all(&bytes)
            .map_err(err)?;
        if fs::read(&out).map_err(err)? != bytes {
            return Err("Pre-install copy failed verification".into());
        }
    }
    let record = Record {
        source: p.receipt.source.clone(),
        installer: setup.to_string_lossy().into(),
        expected,
        prior,
        archive,
        status: "Awaiting verification".into(),
        checked: String::new(),
    };
    db.execute(
        "INSERT INTO assisted(runner,record) VALUES(?1,?2)",
        params![
            p.runner.to_string_lossy(),
            serde_json::to_string(&record).map_err(err)?
        ],
    )
    .map_err(err)?;
    Ok(db.last_insert_rowid())
}

fn records(library: &Path, root: &Path, action: &str, id: i64) -> Result<Value> {
    let _guard = manage::LOCK.lock().map_err(err)?;
    let runner = root.canonicalize().map_err(err)?;
    if crate::runner_name(&runner).is_none() {
        return Err("Runner unavailable".into());
    }
    let db = connect(library)?;
    let mut stmt = db
        .prepare("SELECT id,record FROM assisted WHERE runner=?1 ORDER BY id DESC")
        .map_err(err)?;
    let rows = stmt
        .query_map([runner.to_string_lossy()], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    drop(stmt);
    let mut result = vec![];
    for row in rows {
        let mut rec: Record = serde_json::from_str(&row.1).map_err(err)?;
        if row.0 == id {
            match action {
                "forget" => {
                    db.execute(
                        "DELETE FROM assisted WHERE id=?1 AND runner=?2",
                        params![id, runner.to_string_lossy()],
                    )
                    .map_err(err)?;
                    continue;
                }
                "verify" => verify(&runner, &mut rec)?,
                "confirm" => rec.status = "Confirmed by you".into(),
                _ => return Err("Unknown setup action".into()),
            }
            save(&db, &runner, id, &rec)?;
        }
        result.push(json!({"id":row.0,"source":rec.source,"status":rec.status,"checked":rec.checked,"archive":rec.archive,"installer":rec.installer}));
    }
    Ok(json!(result))
}

#[tauri::command]
pub async fn setup_records(
    library: PathBuf,
    runner: PathBuf,
    action: String,
    id: i64,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || records(&library, &runner, &action, id))
        .await
        .map_err(err)?
}

#[tauri::command]
pub async fn stage_setup(
    app: tauri::AppHandle,
    state: tauri::State<'_, Pending>,
    token: u64,
    installer: String,
    launch: bool,
) -> Result<Value> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    let pack = state
        .0
        .lock()
        .map_err(err)?
        .take()
        .filter(|p| p.preview.token == token)
        .ok_or("Expired preview")?;
    if !pack
        .preview
        .manifest
        .analysis
        .installers
        .contains(&installer)
    {
        return Err("Choose a detected installer".into());
    }
    if launch&&!app.dialog().message(format!("Run {installer} from {}?\nConfirm the publisher and destination {}. Close the game and launcher. This third-party program can change files outside ModVI recovery. Continue only if trusted.",pack.preview.receipt.source,pack.preview.runner.display())).buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel).blocking_show(){
 *state.0.lock().map_err(err)?=Some(pack);
 return Ok(Value::Null);
 }
    tauri::async_runtime::spawn_blocking(move || {
        let path = analysis::extract(&base, &pack.original, &installer)?;
        let id = register(&pack, &path)?;
        let parent = path.parent().ok_or("Missing setup folder")?;
        let mut message = "Complete publisher setup, then verify the files in Library.".to_string();
        if launch {
            let status = std::process::Command::new(&path)
                .current_dir(parent)
                .status()
                .map_err(err)?;
            if status.success() {
                let values = records(&pack.library, &pack.preview.runner, "verify", id)?;
                if let Some(row) = values
                    .as_array()
                    .and_then(|a| a.iter().find(|v| v["id"] == id))
                {
                    message = format!(
                        "{} · {}",
                        row["status"].as_str().unwrap_or("Review"),
                        row["checked"].as_str().unwrap_or("")
                    );
                }
            } else {
                message =
                    "Installer canceled or exited with an error. Review changes before retrying."
                        .into()
            }
        } else {
            let explorer = PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows unavailable")?)
                .join("explorer.exe");
            std::process::Command::new(explorer)
                .arg(parent)
                .spawn()
                .map_err(err)?;
        }
        Ok::<_, String>(json!({"path":path,"message":message}))
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assisted_receipt_and_file_verification() -> Result<()> {
        let r = tempfile::tempdir().unwrap();
        let l = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        database(l.path())?;
        fs::write(r.path().join("vodka.exe"), []).unwrap();
        fs::create_dir(r.path().join("plugins")).unwrap();
        fs::write(r.path().join("plugins/demo.asi"), b"old").unwrap();
        let files = vec![
            ("Install Demo.exe".into(), vec![9]),
            ("demo/plugins/demo.asi".into(), vec![1]),
            ("demo/plugins/example.ini".into(), vec![4]),
        ];
        let state = Pending::default();
        prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Demo".into(),
            files,
        )?;
        let pack = state.0.lock().unwrap().take().unwrap();
        let path = analysis::extract(out.path(), &pack.original, "Install Demo.exe")?;
        let id = register(&pack, &path)?;
        let check = |action| records(l.path(), r.path(), action, id);
        let first = check("verify")?;
        assert_eq!(first[0]["status"], "Awaiting verification");
        let db = connect(l.path())?;
        let claims = || crate::ownership::load(r.path(), &db);
        assert!(claims()?.is_empty());
        let backup = l
            .path()
            .join(first[0]["archive"].as_str().unwrap())
            .join("plugins/demo.asi");
        assert_eq!(fs::read(backup).unwrap(), b"old");
        fs::write(r.path().join("plugins/demo.asi"), [1]).unwrap();
        assert_eq!(check("verify")?[0]["status"], "Files verified");
        assert_eq!(claims()?["plugins/demo.asi"].name, "Demo");
        fs::write(r.path().join("plugins/demo.asi"), [2]).unwrap();
        assert_eq!(check("verify")?[0]["status"], "Review changes");
        assert!(claims()?.contains_key("plugins/demo.asi"));
        assert_eq!(check("forget")?, json!([]));
        assert!(claims()?.is_empty());
        assert_eq!(fs::read(r.path().join("plugins/demo.asi")).unwrap(), [2]);
        Ok(())
    }
    #[test]
    fn installer_alone_is_not_proof() -> Result<()> {
        let tmp = tempfile::tempdir().unwrap();
        let mut rec = Record {
            source: String::new(),
            archive: String::new(),
            installer: String::new(),
            expected: Hashes::new(),
            prior: Hashes::new(),
            checked: String::new(),
            status: "Pending".into(),
        };
        verify(tmp.path(), &mut rec)?;
        assert_eq!(rec.status, "Pending");
        Ok(())
    }
}
