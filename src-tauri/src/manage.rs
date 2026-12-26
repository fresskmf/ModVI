use super::*;
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub static LOCK: Mutex<()> = Mutex::new(());
type Files = BTreeMap<String, String>;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Mod {
    compatibility: String,
    fork: Option<Version>,
    official: Option<Version>,
    dev: String,
    pin: bool,
    beta: bool,
    retain: usize,
    history: Vec<Version>,
    next: Option<Version>,
    name: String,
    files: Files,
    disabled: bool,
    source: String,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    activity: Vec<Value>,
    profiles: BTreeMap<String, BTreeMap<String, Mod>>,
    profile: String,
    mods: BTreeMap<String, Mod>,
    seen: i64,
    undo: Option<(String, Mod)>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Version {
    source: String,
    files: Files,
}
fn swap_version(m: &mut Mod, mut next: Version) {
    for (f, h) in &m.files {
        if config(f) {
            next.files.insert(f.clone(), h.clone());
        }
    }
    let old = Version {
        source: m.source.clone(),
        files: m.files.clone(),
    };
    m.history.insert(0, old);
    m.history.truncate(if m.retain == 0 {
        2
    } else {
        m.retain.saturating_sub(1)
    });
    m.source = next.source;
    m.files = next.files;
    m.next = None;
}
fn config(p: &str) -> bool {
    matches!(
        p.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "ini" | "cfg" | "json" | "toml" | "yaml" | "yml" | "xml"
    )
}
fn read(root: &Path, p: &str) -> Result<Option<Vec<u8>>> {
    let path = target(root, p)?;
    if !path.try_exists().map_err(err)? {
        return Ok(None);
    }
    Ok(Some(take_file(
        fs::File::open(path).map_err(err)?,
        &mut LIMIT.clone(),
    )?))
}
fn store(db: &Connection, b: &[u8]) -> Result<String> {
    let hash = digest(b);
    db.execute(
        "INSERT OR IGNORE INTO content(hash,data) VALUES(?1,?2)",
        params![hash, b],
    )
    .map_err(err)?;
    Ok(hash)
}
fn blob(db: &Connection, hash: &str) -> Result<Vec<u8>> {
    let bytes: Vec<u8> = db
        .query_row("SELECT data FROM content WHERE hash=?1", [hash], |r| {
            r.get(0)
        })
        .map_err(|_| "Backup unavailable. Reimport this version.")?;
    if digest(&bytes) != hash {
        return Err("Damaged backup.".into());
    }
    Ok(bytes)
}
fn check_owners(mods: &BTreeMap<String, Mod>) -> Result<()> {
    let mut paths = HashSet::new();
    for m in mods.values() {
        for f in m.files.keys() {
            valid(f)?;
            if !paths.insert(f.to_lowercase()) {
                return Err(format!("Shared file conflict: {f}"));
            }
        }
    }
    Ok(())
}
fn deployed(mods: &BTreeMap<String, Mod>) -> Files {
    mods.values()
        .filter(|m| !m.disabled)
        .flat_map(|m| m.files.clone())
        .collect()
}
fn put(root: &Path, p: &str, data: &[u8]) -> Result<()> {
    let dst = target(root, p)?;
    fs::create_dir_all(dst.parent().unwrap()).map_err(err)?;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dst)
        .map_err(err)?;
    f.write_all(data).map_err(err)?;
    f.sync_all().map_err(err)?;
    if read(root, p)?.as_deref() != Some(data) {
        return Err(format!("Verification failed: {p}"));
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
struct Change {
    file: String,
    old: Option<String>,
    new: Option<String>,
}
fn apply_changes(db: &Connection, root: &Path, changes: &[Change], undo: bool) -> Result<()> {
    for c in changes {
        let (old, new) = if undo {
            (&c.new, &c.old)
        } else {
            (&c.old, &c.new)
        };
        let actual = read(root, &c.file)?.map(|v| digest(&v));
        if actual == *new {
            continue;
        }
        if actual != *old && !(undo && actual.is_none()) {
            return Err(format!("External change: {}", c.file));
        }
        let data = new.as_ref().map(|h| blob(db, h)).transpose()?;
        if actual.is_some() {
            fs::remove_file(target(root, &c.file)?).map_err(err)?
        }
        if let Some(b) = data {
            put(root, &c.file, &b)?
        }
    }
    Ok(())
}
fn deploy(
    db: &Connection,
    root: &Path,
    key: &str,
    old: Files,
    new: Files,
    lib: &Library,
) -> Result<()> {
    check_owners(&lib.mods)?;
    let mut changes = vec![];
    for f in old
        .keys()
        .chain(new.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        if old.get(f) == new.get(f) {
            continue;
        }
        let actual = read(root, f)?;
        if actual.as_ref().map(|v| digest(v)) != old.get(f).cloned() {
            return Err(format!("Conflict at mods/{f}. Rescan and review changes."));
        }
        if let Some(data) = actual {
            store(db, &data)?;
        }
        if let Some(h) = new.get(f) {
            blob(db, h)?;
        }
        changes.push(Change {
            file: f.clone(),
            old: old.get(f).cloned(),
            new: new.get(f).cloned(),
        })
    }
    let state = serde_json::to_string(lib).map_err(err)?;
    db.execute(
        "INSERT INTO recovery VALUES(?1,?2)",
        params![key, serde_json::to_string(&changes).map_err(err)?],
    )
    .map_err(err)?;
    let res = (|| -> Result<()> {
        apply_changes(db, root, &changes, false)?;
        let tx = db.unchecked_transaction().map_err(err)?;
        tx.execute(
            "INSERT OR REPLACE INTO managed VALUES(?1,?2)",
            params![key, state],
        )
        .map_err(err)?;
        tx.execute("DELETE FROM recovery WHERE root=?1", [key])
            .map_err(err)?;
        tx.commit().map_err(err)
    })();
    if let Err(e) = res {
        apply_changes(db, root, &changes, true)?;
        db.execute("DELETE FROM recovery WHERE root=?1", [key])
            .map_err(err)?;
        return Err(e);
    }
    Ok(())
}

fn run(root: &Path, library: &Path, action: &str, id: &str, arg: Value) -> Result<Value> {
    let _guard = LOCK.lock().map_err(err)?;
    if crate::runner_name(root).is_none() {
        return Err("Runner folder unavailable.".into());
    }
    let root = &root.canonicalize().map_err(err)?;
    let key = root.to_string_lossy().to_string();
    let db = open_db(library)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS managed(root TEXT PRIMARY KEY,state TEXT);
 CREATE TABLE IF NOT EXISTS content(hash TEXT PRIMARY KEY,data BLOB);
 CREATE TABLE IF NOT EXISTS recovery(root TEXT PRIMARY KEY,changes TEXT);",
    )
    .map_err(err)?;
    let pending: Option<String> = db
        .query_row("SELECT changes FROM recovery WHERE root=?1", [&key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    if let Some(raw) = pending {
        if action != "recover" {
            return Err("Interrupted change. Close the runner and choose Recover.".into());
        }
        let changes: Vec<Change> = serde_json::from_str(&raw).map_err(err)?;
        apply_changes(&db, root, &changes, true)?;
        db.execute("DELETE FROM recovery WHERE root=?1", [&key])
            .map_err(err)?;
    }
    let raw: Option<String> = db
        .query_row("SELECT state FROM managed WHERE root=?1", [&key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    let mut lib: Library = serde_json::from_str(raw.as_deref().unwrap_or("{}")).map_err(err)?;
    let mut q = db
        .prepare(
            "SELECT id,receipt FROM installs WHERE runner=?1 AND complete=1 AND id>?2 ORDER BY id",
        )
        .map_err(err)?;
    let mut rows = q.query(params![key, lib.seen]).map_err(err)?;
    while let Some(row) = rows.next().map_err(err)? {
        let n: i64 = row.get(0).map_err(err)?;
        let text: String = row.get(1).map_err(err)?;
        let r: Receipt = serde_json::from_str(&text).map_err(err)?;
        let files: Files = r.files.into_iter().zip(r.hashes).collect();
        let name = r
            .source
            .split(" · ")
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_owned();
        lib.activity
            .insert(0, json!({"time":0,"text":format!("Installed {}",name)}));
        lib.mods.insert(
            n.to_string(),
            Mod {
                name,
                source: r.source,
                files,
                ..Mod::default()
            },
        );
        lib.seen = n;
    }
    drop(rows);
    drop(q);
    check_owners(&lib.mods)?;
    let mut issues: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut actual = Files::new();
    for (k, m) in &lib.mods {
        for (p, h) in &m.files {
            let bytes = read(root, p)?;
            if let Some(b) = &bytes {
                let hash = digest(b);
                if &hash == h {
                    store(&db, b)?;
                }
                actual.insert(p.clone(), hash);
            }
            if (m.disabled && bytes.is_some()) || (!m.disabled && actual.get(p) != Some(h)) {
                issues.entry(k.clone()).or_default().push(format!(
                    "{} · {p}",
                    if bytes.is_some() {
                        "Changed"
                    } else {
                        "Missing"
                    }
                ))
            }
        }
    }
    let mut before = deployed(&lib.mods);
    let mut desired = None;
    match action {
        "compatibility" => {
            let status = arg.as_str().ok_or("Choose compatibility")?;
            if !matches!(status, "Unknown" | "Working" | "Incompatible") {
                return Err("Invalid compatibility".into());
            }
            lib.mods.get_mut(id).ok_or("Missing mod")?.compatibility = status.into();
        }
        "migrate" => {
            let from = PathBuf::from(arg.as_str().ok_or("Choose source")?)
                .canonicalize()
                .map_err(err)?;
            if &from == root || crate::runner_name(&from).is_none() {
                return Err("Choose another runner.".into());
            }
            let data: String = db
                .query_row(
                    "SELECT state FROM managed WHERE root=?1",
                    [from.to_string_lossy()],
                    |r| r.get(0),
                )
                .map_err(|_| "Open the source in Packages using this library first.")?;
            let mut source: Library = serde_json::from_str(&data).map_err(err)?;
            let mut package = source.mods.remove(id).ok_or("Missing source package")?;
            for (f, h) in &package.files {
                if read(root, f)?.is_some() {
                    return Err(format!("Destination already exists: {f}"));
                }
                blob(&db, h)?;
            }
            package.disabled = true;
            package.next = None;
            package.compatibility.clear();
            let new_id = format!(
                "copy-{}",
                digest(format!("{}|{id}", from.display()).as_bytes())
            );
            if lib.mods.contains_key(&new_id) {
                return Err("Already copied".into());
            }
            lib.mods.insert(new_id, package);
        }
        "list" | "recover" => {}
        "snapshot" | "duplicate" | "import" => {
            let name = id.trim();
            if name.is_empty()
                || name.len() > 80
                || matches!(name, "Vanilla" | "Previous")
                || lib.profiles.contains_key(name)
            {
                return Err("Choose a unique profile name.".into());
            }
            let mut snap = if action == "duplicate" {
                lib.profiles
                    .get(arg.as_str().ok_or("Missing profile")?)
                    .cloned()
                    .ok_or("Missing profile")?
            } else {
                lib.mods.clone()
            };
            if action == "snapshot" && !issues.is_empty() {
                return Err("Resolve external changes before saving.".into());
            }
            if action == "import" {
                let spec: Vec<Value> = serde_json::from_value(arg).map_err(err)?;
                let mut chosen = HashSet::new();
                for m in snap.values_mut() {
                    m.disabled = true
                }
                for v in spec {
                    let (key, m) = snap
                        .iter_mut()
                        .find(|(_, m)| {
                            v["name"] == m.name
                                && v["source"] == m.source
                                && v["files"] == json!(m.files)
                        })
                        .ok_or(
                            "Missing exact package or settings. Import the matching files first.",
                        )?;
                    if !chosen.insert(key.clone()) {
                        return Err("Duplicate package in profile.".into());
                    }
                    m.disabled = v["disabled"].as_bool().ok_or("Invalid deployment state")?;
                }
            }
            for m in snap.values_mut() {
                m.next = None
            }
            lib.profiles.insert(name.to_owned(), snap);
        }
        "deleteProfile" => {
            lib.profiles.remove(id);
            if lib.profile == id {
                lib.profile.clear()
            }
        }
        "switch" => {
            if !issues.is_empty() {
                return Err("Resolve external changes before switching.".into());
            }
            let mut snap = if id == "Vanilla" {
                BTreeMap::new()
            } else {
                lib.profiles.get(id).cloned().ok_or("Missing profile")?
            };
            lib.profiles.insert("Previous".into(), lib.mods.clone());
            for (k, m) in &lib.mods {
                snap.entry(k.clone()).or_insert_with(|| {
                    let mut off = m.clone();
                    off.disabled = true;
                    off
                });
            }
            lib.mods = snap;
            lib.profile = id.into();
            lib.undo = None;
        }
        "pin" | "beta" | "retain" | "rollback" | "cancel" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            match action {
                "pin" => m.pin = !m.pin,
                "beta" => {
                    m.beta = !m.beta;
                    m.next = None
                }
                "retain" => {
                    m.retain = arg.as_u64().unwrap_or(3).clamp(1, 20) as usize;
                    m.history.truncate(m.retain - 1)
                }
                "cancel" => m.next = None,
                _ => {
                    if m.official.is_some() || m.pin || issues.contains_key(id) {
                        return Err("Resolve edits and unpin first.".into());
                    }
                    let i = arg.as_u64().ok_or("Missing version")? as usize;
                    if i >= m.history.len() {
                        return Err("Missing version".into());
                    }
                    let v = m.history.remove(i);
                    swap_version(m, v)
                }
            }
        }
        "linkDev" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            let path = PathBuf::from(arg.as_str().ok_or("Choose a build directory")?);
            if !path.is_dir() || path.join(".git").exists() {
                return Err("Select only the packaged build output.".into());
            }
            let mut files = Files::new();
            for (f, b) in layout(local(&path)?)? {
                if f.split('/').any(|x| x.starts_with('.')) {
                    return Err("Remove hidden files from build output.".into());
                }
                files.insert(f, store(&db, &b)?);
            }
            m.dev = path.to_string_lossy().into_owned();
            m.fork = Some(Version {
                source: format!("Local build · {}", m.dev),
                files,
            });
        }
        "switchBuild" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            if m.pin || issues.contains_key(id) || m.next.is_some() {
                return Err("Resolve edits, discard staged updates and unpin first.".into());
            }
            let mut next = if arg == "official" {
                m.official.take().ok_or("No original package")?
            } else {
                if m.official.is_none() {
                    m.official = Some(Version {
                        source: m.source.clone(),
                        files: m.files.clone(),
                    });
                }
                m.fork.clone().ok_or("Link a build first")?
            };
            for (f, h) in &m.files {
                if config(f) {
                    next.files.insert(f.clone(), h.clone());
                }
            }
            m.files = next.files;
            m.source = next.source;
        }
        "stage" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            if m.official.is_some() || m.pin || issues.contains_key(id) {
                return Err("Resolve edits and unpin first.".into());
            }
            let repo = m
                .source
                .split(" · ")
                .next()
                .unwrap()
                .split("/releases")
                .next()
                .unwrap()
                .trim_end_matches('/')
                .trim_end_matches(".git");
            let (source, data) = crate::github::release_files(
                repo,
                arg["tag"].as_str().ok_or("Missing tag")?,
                arg["asset"].as_u64().ok_or("Missing asset")?,
            )?;
            let mut files = Files::new();
            for (f, b) in data {
                files.insert(f, store(&db, &b)?);
            }
            m.next = Some(Version { source, files });
        }
        "upgrade" => {
            let ids = arg.as_array().ok_or("Select updates")?;
            for v in ids {
                let k = v.as_str().ok_or("Invalid selection")?;
                let m = lib.mods.get_mut(k).ok_or("Missing mod")?;
                if m.official.is_some() || m.pin || issues.contains_key(k) {
                    return Err("Resolve edits and unpin before updating.".into());
                }
                let next = m.next.take().ok_or("No staged update")?;
                swap_version(m, next);
            }
        }
        "adopt" => {
            let mut m = Mod {
                name: id.trim().to_owned(),
                source: "Local files".into(),
                ..Mod::default()
            };
            if m.name.is_empty() {
                return Err("Enter a package name.".into());
            }
            for f in arg.as_array().ok_or("Select files")? {
                let f = f.as_str().ok_or("Select files")?;
                let b = read(root, f)?.ok_or("File missing")?;
                m.files.insert(f.into(), store(&db, &b)?);
            }
            if m.files.is_empty() {
                return Err("Select at least one file.".into());
            }
            lib.mods.insert(
                format!(
                    "local-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(err)?
                        .as_nanos()
                ),
                m,
            );
            check_owners(&lib.mods)?;
            before = deployed(&lib.mods);
        }
        "undo" => {
            let (k, m) = lib.undo.take().ok_or("No removal to undo")?;
            if lib.mods.contains_key(&k) {
                return Err("Package already exists.".into());
            }
            lib.mods.insert(k, m);
        }
        "toggle" | "remove" | "sync" | "restore" => {
            let m = lib.mods.get_mut(id).ok_or("Package not found")?;
            if action == "sync" || action == "restore" {
                if m.disabled {
                    return Err(
                        "A disabled package has conflicting files. Move them aside first.".into(),
                    );
                }
                for (f, h) in &mut m.files {
                    if let Some(b) = read(root, f)? {
                        let hash = store(&db, &b)?;
                        before.insert(f.clone(), hash.clone());
                        if action == "sync" {
                            *h = hash
                        }
                    } else if action == "restore" {
                        before.remove(f);
                    } else {
                        return Err("Cannot adopt missing files.".into());
                    }
                }
            } else {
                if issues.contains_key(id) {
                    return Err("Review changed or missing files before proceeding.".into());
                }
                if action == "toggle" {
                    m.disabled = !m.disabled
                } else {
                    let m = lib.mods.remove(id).unwrap();
                    let mut after = deployed(&lib.mods);
                    if !m.disabled {
                        for (f, h) in &m.files {
                            if config(f) {
                                after.insert(f.clone(), h.clone());
                            }
                        }
                    }
                    desired = Some(after);
                    lib.undo = Some((id.into(), m));
                }
            }
        }
        _ => return Err("Unknown package action.".into()),
    }
    if action == "undo" {
        for (f, h) in deployed(&lib.mods) {
            if config(&f)
                && !before.contains_key(&f)
                && read(root, &f)?.map(|b| digest(&b)) == Some(h.clone())
            {
                before.insert(f, h);
            }
        }
    }
    if action != "list" {
        let label = lib.mods.get(id).map(|m| m.name.as_str()).unwrap_or(id);
        lib.activity.insert(0,json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs(),"text":format!("{} · {}",action,label)}));
        lib.activity.truncate(80);
    }
    if action != "list"
        || raw.is_none()
        || raw.as_deref() != Some(&serde_json::to_string(&lib).map_err(err)?)
    {
        deploy(
            &db,
            root,
            &key,
            before,
            desired.unwrap_or_else(|| deployed(&lib.mods)),
            &lib,
        )?;
    }
    Ok(
        json!({"activity":lib.activity,"profiles":lib.profiles,"profile":lib.profile,"mods":lib.mods,"issues":issues,"undo":lib.undo.is_some()}),
    )
}
#[tauri::command]
pub async fn manage(
    runner: PathBuf,
    library: PathBuf,
    action: String,
    id: String,
    arg: Value,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || run(&runner, &library, &action, &id, arg))
        .await
        .map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        let lib = tempfile::tempdir().unwrap();
        fs::write(root.path().join("vodka.exe"), []).unwrap();
        fs::create_dir(root.path().join("mods")).unwrap();
        fs::write(root.path().join("mods/a.dll"), b"old").unwrap();
        fs::write(root.path().join("mods/a.ini"), b"keep").unwrap();
        database(lib.path()).unwrap();
        (root, lib)
    }
    #[test]
    fn history_preserves_config() {
        let mut m = Mod::default();
        m.files.insert("a.ini".into(), "mine".into());
        for n in 1..5 {
            swap_version(
                &mut m,
                Version {
                    source: n.to_string(),
                    files: Files::new(),
                },
            )
        }
        assert_eq!(m.history.len(), 2);
        assert_eq!(m.files["a.ini"], "mine");
        assert_eq!(m.history[0].source, "3");
    }
    #[test]
    fn profiles_restore() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Native", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        op("snapshot", "Normal", Value::Null).unwrap();
        fs::write(r.path().join("mods/a.ini"), b"new").unwrap();
        assert!(op("switch", "Vanilla", Value::Null).is_err());
        op("sync", id, Value::Null).unwrap();
        op("switch", "Vanilla", Value::Null).unwrap();
        assert!(!r.path().join("mods/a.dll").exists());
        op("switch", "Normal", Value::Null).unwrap();
        assert_eq!(fs::read(r.path().join("mods/a.ini")).unwrap(), b"keep");
        assert!(op("import", "Bad", json!([{"name":"absent"}])).is_err());
    }
    #[test]
    fn personal_build() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.dll"), b"custom").unwrap();
        op("linkDev", id, json!(d.path())).unwrap();
        let read = || fs::read(r.path().join("mods/a.dll")).unwrap();
        assert_eq!(read(), b"old");
        op("switchBuild", id, json!("fork")).unwrap();
        assert_eq!(read(), b"custom");
        assert!(op("rollback", id, json!(0)).is_err());
        op("switchBuild", id, json!("official")).unwrap();
        assert_eq!(read(), b"old");
    }
    #[test]
    fn migration() {
        let (r, l) = setup();
        let row = run(r.path(), l.path(), "adopt", "Test", json!(["a.dll"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        for exe in ["vodka-continued.exe", "larp-launcher.exe"] {
            let dest = tempfile::tempdir().unwrap();
            let root = dest.path();
            fs::write(root.join(exe), []).unwrap();
            fs::create_dir(root.join("mods")).unwrap();
            let copied = run(root, l.path(), "migrate", id, json!(r.path())).unwrap();
            assert!(!root.join("mods/a.dll").exists());
            let target = copied["mods"].as_object().unwrap().keys().next().unwrap();
            run(root, l.path(), "toggle", target, json!(null)).unwrap();
            assert_eq!(fs::read(root.join("mods/a.dll")).unwrap(), b"old");
            assert!(r.path().join("mods/a.dll").exists());
        }
    }
    #[test]
    fn lifecycle() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        op("toggle", id, Value::Null).unwrap();
        assert!(!r.path().join("mods/a.dll").exists());
        op("toggle", id, Value::Null).unwrap();
        fs::write(r.path().join("mods/a.dll"), b"edit").unwrap();
        assert!(op("remove", id, Value::Null).is_err());
        op("restore", id, Value::Null).unwrap();
        op("remove", id, Value::Null).unwrap();
        assert!(r.path().join("mods/a.ini").exists());
        op("undo", "", Value::Null).unwrap();
        assert_eq!(fs::read(r.path().join("mods/a.dll")).unwrap(), b"old");
    }
}

pub fn reserve_check(db: &Connection, root: &Path, files: &[String]) -> Result<()> {
    if !db.table_exists(None, "managed").map_err(err)? {
        return Ok(());
    }
    let state: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [root.to_string_lossy()],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    if let Some(s) = state {
        let lib: Library = serde_json::from_str(&s).map_err(err)?;
        let paths: HashSet<_> = files.iter().map(|p| p.to_lowercase()).collect();
        if lib
            .mods
            .values()
            .flat_map(|m| m.files.keys())
            .any(|f| paths.contains(&f.to_lowercase()))
        {
            return Err(
                "Managed package already owns these paths. Use Packages to enable or update it."
                    .into(),
            );
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn profile_file(app: tauri::AppHandle, data: Option<String>) -> Result<Option<Value>> {
    let picker = app.dialog().file().add_filter("ModVI profile", &["json"]);
    if let Some(text) = data {
        if let Some(file) = picker
            .set_file_name("ModVI-profile.json")
            .blocking_save_file()
        {
            let path = file.into_path().map_err(err)?;
            if path.extension().unwrap_or_default() != "json" {
                return Err("Use a .json filename".into());
            }
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(err)?
                .write_all(text.as_bytes())
                .map_err(err)?;
        }
        return Ok(None);
    }
    if let Some(file) = picker.blocking_pick_file() {
        let mut buf = Vec::new();
        fs::File::open(file.into_path().map_err(err)?)
            .map_err(err)?
            .take(4 * 1024 * 1024)
            .read_to_end(&mut buf)
            .map_err(err)?;
        return Ok(Some(serde_json::from_slice(&buf).map_err(err)?));
    }
    Ok(None)
}
#[tauri::command]
pub async fn approve(app: tauri::AppHandle, question: String) -> bool {
    app.dialog()
        .message(question)
        .title("ModVI")
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
        .blocking_show()
}
#[tauri::command]
pub async fn build_folder(app: tauri::AppHandle) -> Result<Option<PathBuf>> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_title("Choose packaged build output only")
        .blocking_pick_folder()
        .map(|f| f.into_path().map_err(err))
        .transpose()
}
