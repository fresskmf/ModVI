#[path = "analysis.rs"]
pub mod analysis;
#[path = "assisted.rs"]
pub mod assisted;
#[path = "extras.rs"]
pub mod extras;
#[path = "manage.rs"]
pub mod manage;
#[path = "routes.rs"]
mod routes;
#[path = "snapshot.rs"]
pub mod snapshot;
#[path = "vault.rs"]
pub mod vault;
use super::{database, err, library_file};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri_plugin_dialog::DialogExt;
use walkdir::WalkDir;

type Result<T> = std::result::Result<T, String>;
const LIMIT: u64 = 256 * 1024 * 1024;
const MAX: usize = 4096;
pub type Payload = Vec<(String, Vec<u8>)>;
#[derive(Serialize, Deserialize, Clone)]
pub struct Receipt {
    pub source: String,
    pub files: Vec<String>,
    pub hashes: Vec<String>,
    pub bytes: u64,
}
#[derive(Serialize)]
pub struct Preview {
    update: Option<manage::LocalUpdate>,
    manifest: vault::Manifest,
    shared: Vec<String>,
    conflict: Option<String>,
    kept: Vec<Existing>,
    token: u64,
    receipt: Receipt,
    runner: PathBuf,
}
#[derive(Clone, Serialize)]
struct Existing {
    path: String,
    hash: String,
    current: String,
    defaults: String,
}
fn snippet(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(16384)]).into_owned()
}
struct Package {
    original: Payload,
    preview: Preview,
    library: PathBuf,
    data: Payload,
}
#[derive(Default)]
pub struct Pending(Mutex<Option<Package>>);
static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.is_symlink()
}
fn valid(path: &str) -> Result<()> {
    check_path(path, "Runner", 220, 7)
}
fn package_path(path: &str) -> Result<()> {
    check_path(path, "Package", 1024, 32)
}
fn check_path(path: &str, scope: &str, max_bytes: usize, max_depth: usize) -> Result<()> {
    let depth = path.split('/').count();
    if path.len() > max_bytes || depth > max_depth {
        return Err(format!(
            "{scope} path exceeds limits: {path} ({} of {max_bytes} bytes, {depth} of {max_depth} path components including the filename).",
            path.len()
        ));
    }
    for part in path.split('/') {
        let stem = part.split('.').next().unwrap().trim().to_ascii_uppercase();
        if part.len() > 220 {
            return Err(format!(
                "Component exceeds 220 bytes in {scope} path: {path}"
            ));
        }
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '*', '?', '<', '>', '|', '"', '~'])
            || part.chars().any(char::is_control)
            || matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.chars().count() == 4
                && stem.chars().last().unwrap().is_numeric())
        {
            return Err(format!("Unsafe or unsupported path: {path}"));
        }
    }
    Ok(())
}
fn take_file(input: impl Read, left: &mut u64) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    input.take(*left + 1).read_to_end(&mut buf).map_err(err)?;
    *left = left
        .checked_sub(buf.len() as u64)
        .ok_or("Package exceeds 256 MiB.")?;
    Ok(buf)
}
pub fn zip_files(input: impl Read + std::io::Seek) -> Result<Payload> {
    let mut archive = zip::ZipArchive::new(input).map_err(err)?;
    if archive.len() > MAX {
        return Err("Too many archive entries.".into());
    }
    let mut files = vec![];
    let mut left = LIMIT;
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(err)?;
        let path = f.name().replace('\\', "/");
        package_path(path.strip_suffix('/').unwrap_or(&path))?;
        if f.is_symlink() {
            return Err("Links are unsupported.".into());
        }
        if f.is_dir() {
            continue;
        }
        files.push((path, take_file(&mut f, &mut left)?));
    }
    Ok(files)
}
fn local(src: &Path) -> Result<Payload> {
    if !src.is_dir() {
        let name = src
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Invalid file name")?;
        if matches!(
            name.rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .as_deref(),
            Some("asi" | "dll" | "lua" | "luau")
        ) {
            valid(name)?;
            let metadata = fs::symlink_metadata(src).map_err(err)?;
            if linked(&metadata) || !metadata.is_file() || metadata.len() == 0 {
                return Err("Choose a nonempty regular mod file.".into());
            }
            let mut remaining = LIMIT;
            let bytes = take_file(fs::File::open(src).map_err(err)?, &mut remaining)?;
            return Ok(vec![(name.into(), bytes)]);
        }
        if matches!(
            src.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .as_str(),
            "rar" | "7z"
        ) {
            return extras::archive(src);
        }
        let file = fs::File::open(src).map_err(err)?;
        if file.metadata().map_err(err)?.len() > LIMIT {
            return Err("ZIP exceeds 256 MiB.".into());
        }
        return zip_files(file);
    }
    let mut left = LIMIT;
    let mut files = vec![];
    for (i, it) in WalkDir::new(src)
        .follow_root_links(false)
        .into_iter()
        .enumerate()
    {
        if i > MAX {
            return Err("Too many files.".into());
        }
        let it = it.map_err(err)?;
        let p = it.path();
        if linked(&fs::symlink_metadata(p).map_err(err)?) {
            return Err("Links are unsupported.".into());
        }
        if it.file_type().is_file() {
            let name = p
                .strip_prefix(src)
                .map_err(err)?
                .to_str()
                .ok_or("Unsupported name")?
                .replace('\\', "/");
            package_path(&name)?;
            files.push((name, take_file(fs::File::open(p).map_err(err)?, &mut left)?));
        }
    }
    Ok(files)
}
#[cfg(test)]
pub(crate) fn layout(files: Payload) -> Result<Payload> {
    normalize(files).map(|(_, files)| files)
}
fn normalize(files: Payload) -> Result<(String, Payload)> {
    let mut roots = HashSet::new();
    for (p, _) in &files {
        let parts: Vec<_> = p.split('/').collect();
        for (i, c) in parts.iter().enumerate().take(parts.len() - 1) {
            if c.eq_ignore_ascii_case("mods") {
                roots.insert(parts[..=i].join("/") + "/");
            }
        }
    }
    if roots.len() > 1 {
        return Err("Multiple mods folders. Choose a single package.".into());
    }
    let prefix = roots.into_iter().next().unwrap_or_default();
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut native = false;
    for (p, data) in files {
        let Some(rel) = p.strip_prefix(&prefix) else {
            continue;
        };
        package_path(rel)?;
        let name = rel.to_lowercase();
        let ext = name.rsplit('.').next().unwrap_or("");
        if matches!(
            ext,
            "exe" | "msi" | "cmd" | "bat" | "ps1" | "vbs" | "lnk" | "com" | "scr" | "sys" | "jar"
        ) || name.rsplit('/').next() == Some("mod.json")
            || name == "vodka.exe"
        {
            return Err(format!(
                "{rel} requires a different installation workflow. Use only native mod packages."
            ));
        }
        if !seen.insert(name.clone()) {
            return Err(format!("Duplicate file: {rel}"));
        }
        if !name.contains('/') && matches!(ext, "asi" | "dll") {
            native = true
        }
        out.push((rel.to_owned(), data))
    }
    if !native {
        return Err("No supported payload found. Choose a Lua or Luau script package, a native DLL or ASI, or specify a source folder.".into());
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((prefix, out))
}
fn target(runner: &Path, rel: &str) -> Result<PathBuf> {
    analysis::validate_key(rel)?;
    let mut path = runner.to_owned();
    let location = analysis::location(rel);
    for part in location.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(m) if linked(&m) => return Err(format!("Linked destination: {}", path.display())),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(err(e)),
        }
    }
    Ok(path)
}
fn validate(runner: &Path, files: &[String]) -> Result<()> {
    if crate::runner_name(&runner).is_none() {
        return Err("Runner unavailable.".into());
    }
    for f in files {
        let dst = target(runner, f)?;
        if dst.try_exists().map_err(err)? {
            return Err(format!(
                "Already exists: {}. No files will be overwritten.",
                analysis::location(f)
            ));
        }
    }
    Ok(())
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn open_db(library: &Path) -> Result<Connection> {
    if !library_file(library).is_file() {
        return Err("Choose a ModVI library in Settings first.".into());
    }
    let db = database(library)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS installs(id INTEGER PRIMARY KEY, runner TEXT, receipt TEXT, complete INTEGER DEFAULT 0);CREATE TABLE IF NOT EXISTS preserved(install_id INTEGER PRIMARY KEY,paths TEXT NOT NULL);").map_err(err)?;
    Ok(db)
}
fn guided_kind(files: &Payload) -> Option<&'static str> {
    let contains = |wanted: &str| {
        files.iter().any(|(f, _)| {
            let p = f.to_lowercase();
            p == wanted || p.ends_with(&format!("/{wanted}"))
        })
    };
    if contains("install-vise.cmd") && contains("vise_core.dll") {
        return Some("vise");
    }
    None
}
#[test]
fn guided_detection() {
    assert_eq!(
        guided_kind(&vec![
            ("bin/Install-VISE.cmd".into(), vec![]),
            ("bin/vise_core.dll".into(), vec![])
        ]),
        Some("vise")
    );
    assert_eq!(guided_kind(&vec![("test.dll".into(), vec![])]), None);
}
pub fn prepare(
    state: &Pending,
    runner: PathBuf,
    library: PathBuf,
    source: String,
    files: Payload,
) -> Result<Preview> {
    prepare_plan(state, runner, library, source, files, "", "", &[], &[])
}
fn prepare_plan(
    state: &Pending,
    runner: PathBuf,
    library: PathBuf,
    source: String,
    files: Payload,
    root: &str,
    prefix: &str,
    extras: &[String],
    omit: &[String],
) -> Result<Preview> {
    prepare_with_loader(
        state, runner, library, source, files, root, prefix, extras, omit, "",
    )
}
fn prepare_with_loader(
    state: &Pending,
    runner: PathBuf,
    library: PathBuf,
    source: String,
    files: Payload,
    root: &str,
    prefix: &str,
    extras: &[String],
    omit: &[String],
    loader: &str,
) -> Result<Preview> {
    if let Some(kind) = guided_kind(&files) {
        return Err(format!("guided:{kind}"));
    }
    let (mut manifest, mut data) = vault::plan(&source, &files, root, prefix, extras, omit)?;
    vault::apply_loader(&mut manifest, &mut data, loader)?;
    let runner = runner.canonicalize().map_err(err)?;
    let library = library.canonicalize().map_err(err)?;
    let db = open_db(&library)?;
    if loader.is_empty()
        && !source.contains(" · ")
        && let Some(previous) = manage::previous_loader(&db, &runner, &manifest)?
    {
        vault::apply_loader(&mut manifest, &mut data, &previous)?;
    }
    let assets = manage::shared_assets(&db, &runner)?;
    let mut shared = vec![];
    let mut kept = vec![];
    let mut receipt = Receipt {
        source,
        files: data.iter().map(|x| x.0.clone()).collect(),
        hashes: data.iter().map(|x| digest(&x.1)).collect(),
        bytes: data.iter().map(|x| x.1.len() as u64).sum(),
    };
    for (idx, (f, bytes)) in data.iter().enumerate() {
        if assets.get(f) == Some(&receipt.hashes[idx]) {
            shared.push(f.clone());
            kept.push(Existing {
                path: f.clone(),
                hash: receipt.hashes[idx].clone(),
                current: String::new(),
                defaults: String::new(),
            });
            continue;
        }
        if f.starts_with(":scripts/")
            && analysis::script_file(f)
            && let Some(previous) = manage::read(&runner, f)?
            && previous == *bytes
        {
            kept.push(Existing {
                path: f.clone(),
                hash: receipt.hashes[idx].clone(),
                current: String::new(),
                defaults: String::new(),
            });
            continue;
        }
        if manage::config(f)
            && let Some(previous) = manage::read(&runner, f)?
        {
            let hash = digest(&previous);
            receipt.hashes[idx] = hash.clone();
            kept.push(Existing {
                path: f.clone(),
                hash,
                current: snippet(&previous),
                defaults: snippet(bytes),
            });
        }
    }
    let exclusive: Vec<_> = receipt
        .files
        .iter()
        .filter(|f| !shared.contains(f))
        .cloned()
        .collect();
    let tequila = crate::runners::is_tequila(&runner);
    let conflict = if tequila {
        manage::shared::direct(&db, &runner, &library, &receipt, &manifest, None).err()
    } else {
        validate_preview(&runner, &receipt, &kept)
            .and_then(|_| manage::reserve_check(&db, &runner, &exclusive))
            .err()
    };
    let update = if !tequila
        && conflict.is_some()
        && shared.is_empty()
        && !manifest.analysis.external_only
    {
        manage::match_update(&db, &runner, &receipt)?
    } else {
        None
    };
    let conflict = if update.is_some() { None } else { conflict };
    let token = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let preview = Preview {
        update: update.clone(),
        manifest: manifest.clone(),
        shared: shared.clone(),
        conflict: conflict.clone(),
        kept: kept.clone(),
        token,
        runner: runner.clone(),
        receipt: receipt.clone(),
    };
    *state.0.lock().map_err(err)? = Some(Package {
        original: files,
        preview,
        library,
        data,
    });
    Ok(Preview {
        update,
        manifest,
        shared,
        conflict,
        kept,
        token,
        runner,
        receipt,
    })
}

#[tauri::command]
pub async fn inspect_local(
    app: tauri::AppHandle,
    state: tauri::State<'_, Pending>,
    runner: PathBuf,
    library: PathBuf,
    folder: bool,
    prefix: String,
) -> Result<Option<Preview>> {
    let picker = app.dialog().file();
    let choice = if folder {
        picker.blocking_pick_folder()
    } else {
        picker
            .add_filter(
                "Mod package",
                &["zip", "7z", "rar", "asi", "dll", "lua", "luau"],
            )
            .blocking_pick_file()
    };
    let Some(choice) = choice else {
        return Ok(None);
    };
    let src = choice.into_path().map_err(err)?;
    let source = src
        .file_name()
        .ok_or("Select one mod package.")?
        .to_string_lossy()
        .into_owned();
    prepare_plan(
        &state,
        runner,
        library,
        source,
        local(&src)?,
        &prefix,
        "",
        &[],
        &[],
    )
    .map(Some)
}
#[tauri::command]
pub fn discard(state: tauri::State<Pending>) {
    if let Ok(mut s) = state.0.lock() {
        *s = None
    }
}

fn validate_preview(runner: &Path, receipt: &Receipt, kept: &[Existing]) -> Result<()> {
    let mut fresh = vec![];
    let mut asi_names = HashSet::new();
    for f in &receipt.files {
        if f.to_ascii_lowercase().ends_with(".asi") {
            let name = f.strip_prefix(":plugins/").unwrap_or(f);
            if !name.contains('/') {
                if !asi_names.insert(name.to_ascii_lowercase()) {
                    return Err(format!(
                        "Duplicate ASI destination for {name}. Select only one loader."
                    ));
                }
                let other = if f == name {
                    format!(":plugins/{name}")
                } else {
                    name.to_string()
                };
                if target(runner, &other)?.try_exists().map_err(err)?
                    || target(runner, &format!("{name}.disabled"))?
                        .try_exists()
                        .map_err(err)?
                {
                    return Err(format!(
                        "Another copy of {name} exists. Review it in Library or Inventory first."
                    ));
                }
            }
        }
        if let Some(old) = kept.iter().find(|k| k.path == *f) {
            if manage::read(runner, f)?.as_deref().map(digest) != Some(old.hash.clone()) {
                return Err(format!("File changed since preview: {f}. Inspect again."));
            }
        } else {
            fresh.push(f.clone())
        }
        if manage::native_file(f)
            && target(runner, &format!("{f}.disabled"))?
                .try_exists()
                .map_err(err)?
        {
            return Err(format!("Disabled plugin already exists: {f}"));
        }
    }
    validate(runner, &fresh)
}
fn apply(pack: Package) -> Result<()> {
    if pack.preview.update.is_some() {
        return manage::update_local(pack);
    }
    let _guard = manage::LOCK.lock().map_err(err)?;
    if pack.preview.manifest.analysis.external_only {
        return Err("This package requires its installer.".into());
    }
    if let Some(problem) = pack.preview.conflict {
        return Err(problem);
    }
    if crate::runners::is_tequila(&pack.preview.runner) {
        return manage::shared::direct(
            &open_db(&pack.library)?,
            &pack.preview.runner,
            &pack.library,
            &pack.preview.receipt,
            &pack.preview.manifest,
            Some(&pack),
        );
    }
    let Preview {
        runner,
        receipt,
        kept,
        manifest,
        shared,
        ..
    } = pack.preview;
    let db = open_db(&pack.library)?;
    validate_preview(&runner, &receipt, &kept)?;
    if db
        .query_row(
            "SELECT count(*) FROM installs WHERE runner=?1 AND complete=0",
            [runner.to_string_lossy()],
            |r| r.get::<_, i64>(0),
        )
        .map_err(err)?
        > 0
    {
        return Err("Review interrupted installs in Changes first.".into());
    }
    let assets = manage::shared_assets(&db, &runner)?;
    for f in &shared {
        let h = &kept
            .iter()
            .find(|k| k.path == *f)
            .ok_or("Missing shared path")?
            .hash;
        if assets.get(f) != Some(h) {
            return Err("Shared file changed. Inspect again.".into());
        }
    }
    manage::reserve_check(
        &db,
        &runner,
        &receipt
            .files
            .iter()
            .filter(|f| !shared.contains(f))
            .cloned()
            .collect::<Vec<_>>(),
    )?;
    vault::save(&pack.library, &receipt.source, &manifest, &pack.original)?;
    let mut record = serde_json::to_value(&receipt).map_err(err)?;
    record["manifest"] = serde_json::to_value(&manifest).map_err(err)?;
    record["installed_at"] = serde_json::json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(err)?
            .as_secs()
    );
    let encoded = record.to_string();
    let tx = db.unchecked_transaction().map_err(err)?;
    tx.execute(
        "INSERT INTO installs(runner,receipt) VALUES(?1,?2)",
        params![runner.to_string_lossy(), encoded],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    let preserved: Vec<_> = kept.iter().map(|k| &k.path).collect();
    tx.execute(
        "INSERT OR REPLACE INTO preserved VALUES(?1,?2)",
        params![id, serde_json::to_string(&preserved).map_err(err)?],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    let mut created = Vec::new();
    let outcome = (|| -> Result<()> {
        for (f, bytes) in pack.data {
            if kept.iter().any(|k| k.path == f) {
                continue;
            }
            let dst = target(&runner, &f)?;
            fs::create_dir_all(dst.parent().unwrap()).map_err(err)?;
            let mut handle = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dst)
                .map_err(err)?;
            created.push((dst.clone(), f.clone(), digest(&bytes)));
            handle.write_all(&bytes).map_err(err)?;
            handle.sync_all().map_err(err)?;
            drop(handle);
            if fs::read(&dst).map_err(err)? != bytes {
                return Err(format!("Verification failed for {f}"));
            }
        }
        for (f, h) in receipt.files.iter().zip(&receipt.hashes) {
            if manage::read(&runner, f)?.as_deref().map(digest).as_ref() != Some(h) {
                return Err(format!("Changed during installation: {f}"));
            }
        }
        db.execute("UPDATE installs SET complete=1 WHERE id=?1", [id])
            .map_err(err)?;
        Ok(())
    })();
    if let Err(e) = outcome {
        let mut failed = false;
        for (p, rel, hash) in created.iter().rev() {
            if target(&runner, rel).as_ref() != Ok(p)
                || !fs::read(p).is_ok_and(|b| digest(&b) == *hash)
                || fs::remove_file(p).is_err()
            {
                failed = true
            }
        }
        if failed {
            return Err(format!(
                "{e}. Incomplete install. Review the file list in History."
            ));
        }
        db.execute("DELETE FROM installs WHERE id=?1", [id])
            .map_err(err)?;
        return Err(format!("{e}. New files rolled back."));
    }
    Ok(())
}
#[tauri::command]
pub async fn install_native(state: tauri::State<'_, Pending>, token: u64) -> Result<()> {
    let pack = state
        .0
        .lock()
        .map_err(err)?
        .take()
        .filter(|p| p.preview.token == token)
        .ok_or("Preview expired. Inspect the package again.")?;
    apply(pack)
}
#[derive(Serialize)]
pub struct Record {
    id: i64,
    receipt: Receipt,
    complete: bool,
}
#[tauri::command]
pub async fn history(library: PathBuf, runner: PathBuf) -> Result<Vec<Record>> {
    let db = open_db(&library)?;
    let root = runner.canonicalize().map_err(err)?;
    let mut stmt = db
        .prepare("SELECT id,receipt,complete FROM installs WHERE runner=?1 ORDER BY id DESC")
        .map_err(err)?;
    let mut rows = stmt.query([root.to_string_lossy()]).map_err(err)?;
    let mut records = vec![];
    while let Some(r) = rows.next().map_err(err)? {
        let s: String = r.get(1).map_err(err)?;
        records.push(Record {
            id: r.get(0).map_err(err)?,
            receipt: serde_json::from_str(&s).map_err(err)?,
            complete: r.get(2).map_err(err)?,
        })
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dirs() -> (tempfile::TempDir, tempfile::TempDir) {
        let r = tempfile::tempdir().unwrap();
        let l = tempfile::tempdir().unwrap();
        fs::write(r.path().join("vodka.exe"), []).unwrap();
        database(l.path()).unwrap();
        (r, l)
    }
    fn fixture() -> Payload {
        vec![
            ("release/mods/a.dll".into(), vec![1]),
            ("release/mods/catalog/pic.png".into(), vec![2]),
            ("Credits/test.txt".into(), vec![3]),
        ]
    }
    fn exercise_script(files: Payload) {
        let (r, l) = dirs();
        let state = Pending::default();
        let preview = || {
            prepare(
                &state,
                r.path().into(),
                l.path().into(),
                "Example.zip".into(),
                files.clone(),
            )
            .unwrap()
        };
        let run = || apply(state.0.lock().unwrap().take().unwrap());
        let first = preview();
        assert!(first.manifest.analysis.script && first.manifest.analysis.requires_vise);
        assert_eq!(first.receipt.files.len(), 1);
        let key = &first.receipt.files[0];
        assert!(key.starts_with(":scripts/"));
        let path = target(r.path(), key).unwrap();
        let original = &files
            .iter()
            .find(|(f, _)| analysis::script_file(f))
            .unwrap()
            .1;
        assert!(first.manifest.items["README.md"].destination.is_none());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, original).unwrap();
        let same = preview();
        assert!(same.conflict.is_none());
        assert_eq!(same.kept.len(), 1);
        fs::write(&path, b"edited").unwrap();
        assert!(run().is_err());
        assert!(preview().conflict.is_some());
        assert_eq!(fs::read(&path).unwrap(), b"edited");
        fs::write(&path, original).unwrap();
        let stamp = path.metadata().unwrap().modified().unwrap();
        preview();
        run().unwrap();
        assert_eq!(stamp, path.metadata().unwrap().modified().unwrap());
        assert_eq!(&fs::read(&path).unwrap(), original);
        assert!(!r.path().join("scripts/README.md").exists());
        assert!(preview().conflict.is_some());
        println!(
            "Verified {} · {}",
            analysis::location(key),
            digest(original)
        );
    }
    #[test]
    fn standalone_script_tracking() {
        exercise_script(vec![
            ("Demo.luau".into(), vec![1]),
            ("README.md".into(), vec![2]),
        ]);
    }
    #[test]
    #[ignore = "Set MODVI_SCRIPT_ZIP to a single-script ZIP containing README.md"]
    fn local_script_archive() {
        let input = std::env::var_os("MODVI_SCRIPT_ZIP").unwrap();
        exercise_script(local(Path::new(&input)).unwrap());
    }
    #[test]
    fn wrapped_script_deploys_only_runtime_files() {
        let (r, l) = dirs();
        let state = Pending::default();
        let files = vec![
            ("Example/scripts/example.lua".into(), vec![1]),
            ("Example/scripts/assets/beep.wav".into(), vec![2]),
            ("Example/scripts/extra.exe".into(), vec![3]),
            ("Example/scripts/test.lua".into(), vec![4]),
        ];
        let plan = prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Demo.zip".into(),
            files,
        )
        .unwrap();
        assert_eq!(
            plan.receipt.files,
            vec![":scripts/example.lua", ":scripts/assets/beep.wav"]
        );
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        assert_eq!(
            fs::read(r.path().join("scripts/example.lua")).unwrap(),
            vec![1]
        );
        assert!(!r.path().join("scripts/test.lua").exists());
        assert!(!r.path().join("scripts/extra.exe").exists());
    }
    #[test]
    fn plugin_payload_is_scoped_and_settings_survive() {
        let (r, l) = dirs();
        let files = vec![
            ("Install Example.exe".into(), vec![9]),
            ("payload/editor/plugins/Example.asi".into(), vec![1]),
            ("payload/editor/plugins/core/helper.exe".into(), vec![2]),
            ("payload/editor/plugins/Example.ini".into(), vec![3]),
        ];
        let state = Pending::default();
        fs::create_dir(r.path().join("plugins")).unwrap();
        fs::write(r.path().join("plugins/Example.ini"), [8]).unwrap();
        let plan = prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Example".into(),
            files,
        )
        .unwrap();
        assert_eq!(plan.manifest.analysis.installers.len(), 1);
        assert_eq!(plan.kept.len(), 1);
        assert_eq!(plan.receipt.files.len(), 3);
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        assert_eq!(fs::read(r.path().join("plugins/Example.ini")).unwrap(), [8]);
        assert_eq!(
            fs::read(r.path().join("plugins/core/helper.exe")).unwrap(),
            [2]
        );
        assert!(!r.path().join("mods").exists());
        assert_eq!(
            manage::inventory_owners(&open_db(l.path()).unwrap(), r.path()).unwrap()["plugins/example.asi"],
            "Example"
        );
    }
    #[test]
    fn archive_and_preview() {
        let (r, l) = dirs();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mod.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (file, data) in fixture() {
            zip.start_file(file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&data).unwrap();
        }
        zip.finish().unwrap();
        let state = Pending::default();
        let p = prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Test".into(),
            local(&path).unwrap(),
        )
        .unwrap();
        assert_eq!(p.receipt.files, ["a.dll", "catalog/pic.png"]);
        assert!(!r.path().join("mods").exists());
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        assert_eq!(
            fs::read(r.path().join("mods/catalog/pic.png")).unwrap(),
            [2]
        );
        assert_eq!(
            open_db(l.path())
                .unwrap()
                .query_row("SELECT complete FROM installs", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn conflicts_after_preview() {
        let (r, l) = dirs();
        let state = Pending::default();
        prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Test".into(),
            fixture(),
        )
        .unwrap();
        fs::create_dir(r.path().join("mods")).unwrap();
        let path = r.path().join("mods/a.dll");
        fs::write(&path, [4]).unwrap();
        assert!(apply(state.0.lock().unwrap().take().unwrap()).is_err());
        assert_eq!(fs::read(path).unwrap(), [4])
    }
    #[test]
    fn rolls_back_partial_copy() {
        let (r, l) = dirs();
        let state = Pending::default();
        let files = vec![("a.dll".into(), vec![1]), ("a.dll/b.ini".into(), vec![2])];
        prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Test".into(),
            files,
        )
        .unwrap();
        assert!(apply(state.0.lock().unwrap().take().unwrap()).is_err());
        assert!(!r.path().join("mods/a.dll").exists());
    }
    #[test]
    fn deep_package_paths_are_distinct_from_runner_paths() {
        let name = "a/b/c/d/e/f/g/h/i/j/readme.md";
        assert!(package_path(name).is_ok());
        let error = valid(name).unwrap_err();
        assert!(error.contains(name) && error.contains("11") && error.contains("7"));
        for bad in [
            "../x",
            "C:/x",
            "/x",
            "dir/aux.txt",
            "foo:bar",
            "a./x",
            "a//b",
            "a/../b",
            "x\\evil",
        ] {
            assert!(package_path(bad).is_err())
        }
        assert!(package_path(&("a/".repeat(32) + "x")).is_err());
        assert!(package_path(&vec!["a".repeat(200); 6].join("/")).is_err());
        let files = vec![("Demo.dll".into(), vec![1]), (name.into(), vec![2])];
        let (m, d) = vault::plan("Demo", &files, "", "", &[], &[]).unwrap();
        assert_eq!(d.len(), 1);
        assert!(m.items[name].destination.is_none());
        assert!(vault::plan("Demo", &files, "", "", &[name.into()], &[]).is_err());
    }
    #[test]
    fn installer_tree_stays_in_setup() {
        let deep = "_installer/site-packages/a/b/c/d/e/f/g/support.dll";
        let files = vec![
            ("Example_Installer.exe".into(), vec![1]),
            ("Example.asi".into(), vec![2]),
            (deep.into(), vec![3]),
            ("_installer/setup.exe".into(), vec![4]),
            ("_installer/plugins/internal.asi".into(), vec![5]),
        ];
        let (m, data) = vault::plan("Example", &files, "", "", &[], &[]).unwrap();
        assert!(m.analysis.external_only && data.is_empty());
        assert_eq!(m.analysis.installers, ["Example_Installer.exe"]);
        let temp = tempfile::tempdir().unwrap();
        let exe = analysis::extract(temp.path(), &files, "Example_Installer.exe").unwrap();
        assert_eq!(fs::read(exe.parent().unwrap().join(deep)).unwrap(), [3]);
        vault::save(temp.path(), "Example", &m, &files).unwrap();
        assert_eq!(
            fs::read(temp.path().join(&m.folder).join("original").join(deep)).unwrap(),
            [3]
        );
        assert!(
            vault::plan(
                "Other",
                &vec![("mod/libdemo.so".into(), vec![1])],
                "",
                "",
                &[],
                &[]
            )
            .err()
            .unwrap()
            .contains("Linux")
        );
    }
    #[test]
    #[ignore = "Set MODVI_SETUP_ZIP and MODVI_LINUX_ZIP to two local release assets for preview only"]
    fn preview_setup_and_linux_assets() {
        let (r, l) = dirs();
        let state = Pending::default();
        let preview = |var: &str| {
            let name = std::env::var_os(var).unwrap();
            prepare(
                &state,
                r.path().into(),
                l.path().into(),
                "Example.zip".into(),
                local(Path::new(&name)).unwrap(),
            )
        };
        let p = preview("MODVI_SETUP_ZIP").unwrap();
        println!(
            "{} archived files, setup {:?}, {} managed destinations",
            p.manifest.items.len(),
            p.manifest.analysis.installers,
            p.receipt.files.len()
        );
        assert!(p.manifest.analysis.external_only && p.receipt.files.is_empty());
        assert_eq!(p.manifest.analysis.installers.len(), 1);
        let msg = preview("MODVI_LINUX_ZIP").err().unwrap();
        println!("{msg}");
        assert!(msg.contains("Linux"));
    }
    #[test]
    fn unsafe_or_ambiguous() {
        for p in [
            "../x.dll", "C:/x", "/abc", "con.dll", "foo:bar", "a./x", "a//b",
        ] {
            assert!(valid(p).is_err())
        }
        for p in ["mods/A.DLL", "mods/setup.exe", "mods/mods/b.dll"] {
            let mut files = vec![("mods/a.dll".into(), vec![])];
            files.push((p.into(), vec![]));
            assert!(layout(files).is_err())
        }
    }
}
#[tauri::command]
pub async fn remap(
    state: tauri::State<'_, Pending>,
    token: u64,
    root: String,
    prefix: String,
    extras: Vec<String>,
    omit: Vec<String>,
    loader: Option<String>,
) -> Result<Preview> {
    let (runner, library, source, files) = {
        let pending = state.0.lock().map_err(err)?;
        let pack = pending
            .as_ref()
            .filter(|p| p.preview.token == token)
            .ok_or("Preview expired")?;
        (
            pack.preview.runner.clone(),
            pack.library.clone(),
            pack.preview.receipt.source.clone(),
            pack.original.clone(),
        )
    };
    prepare_with_loader(
        &state,
        runner,
        library,
        source,
        files,
        &root,
        &prefix,
        &extras,
        &omit,
        loader.as_deref().unwrap_or(""),
    )
}
