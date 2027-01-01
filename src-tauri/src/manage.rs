#[path = "shared.rs"]
pub mod shared;
use super::*;
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub static LOCK: Mutex<()> = Mutex::new(());
type Files = BTreeMap<String, String>;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Mod {
    sidecars: BTreeMap<String, Files>,
    manifest: vault::Manifest,
    previous_settings: Files,
    native: bool,
    parked: HashSet<String>,
    builds: Vec<Version>,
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
    linked: BTreeMap<String, Vec<(String, Version)>>,
    exports: BTreeMap<String, BTreeMap<String, Mod>>,
    activity: Vec<Value>,
    profiles: BTreeMap<String, BTreeMap<String, Mod>>,
    profile: String,
    mods: BTreeMap<String, Mod>,
    seen: i64,
    undo: Option<(String, Mod)>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Version {
    #[serde(default)]
    manifest: vault::Manifest,
    source: String,
    files: Files,
}
fn changed_layout(previous: &vault::Manifest, next: &vault::Manifest) -> bool {
    let a = &previous.analysis;
    let b = &next.analysis;
    a.script != b.script || a.plugin != b.plugin || a.directories != b.directories
}
fn finish_update(m: &mut Mod, next: Version, quick: bool) {
    let old = &m.manifest.analysis;
    let new = &next.manifest.analysis;
    let declared = |a: &analysis::Analysis| {
        a.evidence
            .iter()
            .filter(|e| e["kind"] == "Required")
            .filter_map(|e| e["name"].as_str().map(str::to_owned))
            .collect::<std::collections::BTreeSet<_>>()
    };
    if quick
        && !changed_layout(&m.manifest, &next.manifest)
        && new.installers.is_empty()
        && !new.external_only
        && new.requires_vise == old.requires_vise
        && declared(new) == declared(old)
        && next.files.keys().eq(m.files.keys())
    {
        swap_version(m, next);
    } else {
        m.next = Some(next);
    }
}
#[test]
fn quick_update_preserves_settings_and_stages_changes() {
    let mut m = Mod::default();
    m.source = "old".into();
    m.files.insert("demo.dll".into(), "one".into());
    m.files.insert("demo.ini".into(), "settings".into());
    let mut next = Version {
        manifest: m.manifest.clone(),
        source: "new".into(),
        files: m.files.clone(),
    };
    next.files.insert("demo.dll".into(), "two".into());
    next.files.insert("demo.ini".into(), "defaults".into());
    for reason in ["manual", "installer", "extra", "dependency", "moved"] {
        let mut candidate = next.clone();
        match reason {
            "installer" => candidate
                .manifest
                .analysis
                .installers
                .push("setup.exe".into()),
            "extra" => {
                candidate.files.insert("b.dll".into(), "two".into());
            }
            "dependency" => candidate.manifest.analysis.requires_vise = true,
            "moved" => candidate.manifest.analysis.plugin = true,
            _ => {}
        }
        let mut copy = m.clone();
        finish_update(&mut copy, candidate, reason != "manual");
        assert!(copy.next.is_some() && copy.history.is_empty() && copy.files == m.files);
    }
    finish_update(&mut m, next, true);
    assert!(m.next.is_none());
    assert_eq!(m.files["demo.dll"], "two");
    assert_eq!(m.files["demo.ini"], "settings");
    assert_eq!(m.history[0].files["demo.dll"], "one");
}
fn swap_version(m: &mut Mod, mut next: Version) {
    for (f, h) in &m.files {
        if config(f) {
            next.files.insert(f.clone(), h.clone());
        }
    }
    let old = Version {
        manifest: m.manifest.clone(),
        source: m.source.clone(),
        files: m.files.clone(),
    };
    m.history.insert(0, old);
    if m.name == m.source && !next.source.contains(" · ") {
        m.name = next.source.clone();
    }
    if !native_toggle(&next.files) {
        m.native = false;
    }
    m.manifest = next.manifest;
    m.source = next.source;
    m.files = next.files;
    m.next = None;
}
pub(super) fn config(p: &str) -> bool {
    matches!(
        p.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "ini" | "cfg" | "json" | "toml" | "yaml" | "yml" | "xml"
    )
}
pub(super) fn read(root: &Path, p: &str) -> Result<Option<Vec<u8>>> {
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
fn shareable(f: &str) -> bool {
    if f.starts_with(":scripts/lib/") {
        return true;
    }
    matches!(
        f.rsplit('.').next().unwrap_or("").to_lowercase().as_str(),
        "dds" | "jpg" | "jpeg" | "webp" | "png" | "wav" | "ogg" | "ytd" | "ydr"
    )
}
pub(super) fn shared_assets(db: &Connection, root: &Path) -> Result<Files> {
    if !db.table_exists(None, "managed").map_err(err)? {
        return Ok(Files::new());
    }
    let state: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [root.to_string_lossy()],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let lib: Library = serde_json::from_str(state.as_deref().unwrap_or("{}")).map_err(err)?;
    let mut files = deployed(&lib.mods);
    files.retain(|f, _| shareable(f));
    Ok(files)
}
fn check_owners(mods: &BTreeMap<String, Mod>) -> Result<()> {
    let mut paths = BTreeMap::new();
    for m in mods.values() {
        for (f, h) in &m.files {
            analysis::validate_key(f)?;
            if let Some((prev, hash)) = paths.insert(f.to_lowercase(), (f, h)) {
                if !shareable(f) || prev != f || hash != h {
                    return Err(format!(
                        "Shared file conflict: {f}. Each binary and configuration must have a single owner."
                    ));
                }
            }
            if native_file(f)
                && paths
                    .insert(format!("{f}.disabled").to_lowercase(), (f, h))
                    .is_some()
            {
                return Err(format!("Disabled path conflict: {f}"));
            }
        }
    }
    Ok(())
}
pub(super) fn native_file(f: &str) -> bool {
    !f.contains('/')
        && matches!(
            f.rsplit('.').next().unwrap_or("").to_lowercase().as_str(),
            "dll" | "asi"
        )
}
fn native_toggle(files: &Files) -> bool {
    files.keys().any(|f| native_file(f)) && !files.keys().any(|f| f.starts_with(':'))
}
fn placed(m: &Mod, f: &str) -> Option<String> {
    if m.disabled && !m.native {
        return None;
    }
    Some(
        if native_file(f) && ((m.native && m.disabled) || m.parked.contains(f)) {
            format!("{f}.disabled")
        } else {
            f.into()
        },
    )
}
fn deployed(mods: &BTreeMap<String, Mod>) -> Files {
    mods.values()
        .flat_map(|m| {
            m.files
                .iter()
                .filter_map(move |(f, h)| placed(m, f).map(|p| (p, h.clone())))
        })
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
    let claims = crate::ownership::load(root, db)?;
    crate::ownership::protect(
        &claims,
        old.keys()
            .chain(new.keys())
            .filter(|k| old.get(*k) != new.get(*k)),
    )?;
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
            return Err(format!(
                "Conflict at {}. Rescan and review changes.",
                analysis::location(f)
            ));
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

use crate::github::collections::Bundle;

pub(crate) fn install_components(root: &Path, library: &Path, bundles: Vec<Bundle>) -> Result<()> {
    run_inner(
        root,
        library,
        "Install collection",
        "",
        Value::Null,
        Some(bundles),
        None,
    )
    .map(|_| ())
}
fn component_output(
    base: &vault::Manifest,
    original: &Payload,
) -> Result<(vault::Manifest, Payload)> {
    let mut manifest = vault::Manifest::default();
    manifest.analysis = base.analysis.clone();
    let mut data = vec![];
    let mut seen = HashSet::new();
    for (name, bytes) in original {
        let dest = base
            .items
            .values()
            .filter_map(|item| item.destination.as_ref())
            .find(|key| {
                let path = analysis::location(key);
                let suffix = path.split_once('/').unwrap().1;
                name == &path
                    || name == suffix
                    || name == &format!("bin/{path}")
                    || name == &format!("pack/bin/{path}")
            })
            .ok_or_else(|| {
                format!("Unexpected build file {name}. Package only this component’s output.")
            })?;
        if !seen.insert(dest.clone()) {
            return Err("Duplicate build path".into());
        }
        manifest.items.insert(
            name.clone(),
            vault::Item {
                hash: digest(bytes),
                bytes: bytes.len(),
                kind: vault::category(name).into(),
                destination: Some(dest.clone()),
                selectable: false,
            },
        );
        data.push((dest.clone(), bytes.clone()));
    }
    if base
        .items
        .values()
        .filter_map(|i| i.destination.as_ref())
        .any(|k| !config(k) && !seen.contains(k))
    {
        return Err(
            "The personal build is missing component files. Match the original paths.".into(),
        );
    }
    Ok((manifest, data))
}
fn add_components(
    root: &Path,
    library: &Path,
    db: &Connection,
    lib: &mut Library,
    before: &mut Files,
    bundles: Vec<Bundle>,
) -> Result<()> {
    let claims = crate::ownership::load(root, db)?;
    for bundle in bundles {
        let info = bundle.origin;
        let id = info.key();
        let part = &info.component;
        let expected = bundle.expected.as_deref();
        let variant = expected.and_then(|s| s.strip_prefix("variant:"));
        if let Some(m) = lib.mods.get(&id) {
            let old = m
                .manifest
                .collection
                .as_ref()
                .ok_or("Original collection metadata unavailable")?;
            if expected != Some(old.commit.as_str())
                || info.commit == old.commit
                || m.pin
                || m.official.is_some()
                || m.next.is_some()
            {
                return Err(format!(
                    "{} changed, is pinned or uses another build. Reopen the collection.",
                    m.name
                ));
            }
            if crate::github::relation(&old.component.version, &part.version) == "older" {
                return Err("Use rollback history for older versions.".into());
            }
            if old.component.version == part.version
                && old
                    .component
                    .files
                    .iter()
                    .map(|f| (&f.install_rel, &f.sha256))
                    .collect::<BTreeMap<_, _>>()
                    == part
                        .files
                        .iter()
                        .map(|f| (&f.install_rel, &f.sha256))
                        .collect::<BTreeMap<_, _>>()
            {
                return Err("Selected component is unchanged.".into());
            }
        } else if let Some(target) = variant {
            let m = lib
                .mods
                .get(target)
                .ok_or("Original package no longer installed")?;
            let upstream = part.upstream["repo"].as_str().ok_or("Missing upstream")?;
            let source = m
                .source
                .split(" · ")
                .next()
                .unwrap_or("")
                .split("/releases")
                .next()
                .unwrap_or("")
                .trim_end_matches('/');
            if m.pin
                || m.official.is_some()
                || m.next.is_some()
                || !source.starts_with("https://github.com/")
                || !source.eq_ignore_ascii_case(upstream.trim_end_matches('/'))
            {
                return Err("Resolve the original package and review this build again.".into());
            }
        } else if expected.is_some() {
            return Err("Component no longer installed. Review again.".into());
        }
        let source = format!(
            "Collection · {} · {} @ {}",
            part.version, info.repo, info.commit
        );
        let mut manifest = vault::Manifest::default();
        manifest.analysis.method = "Collection component".into();
        manifest.analysis.requires_vise = true;
        manifest.analysis.plugin = part
            .files
            .iter()
            .any(|f| f.install_rel.starts_with("bin/plugins/"));
        manifest.folder = format!(
            "packages/mod-collection-{}/v-{}",
            &digest(id.as_bytes())[..20],
            info.commit
        );
        let mut files = Files::new();
        for (f, (original, data)) in part.files.iter().zip(&bundle.files) {
            let destination = f.destination()?;
            let hash = store(db, data)?;
            if !hash.eq_ignore_ascii_case(&f.sha256) || original != &f.pack_rel {
                return Err("Collection data changed.".into());
            }
            if let Some(key) = &destination {
                crate::ownership::protect(&claims, std::iter::once(key))?;
                let mut selected = hash.clone();
                if !before.contains_key(key) && variant.is_none() {
                    if let Some(existing) = read(root, key)? {
                        if config(key) {
                            selected = store(db, &existing)?;
                            before.insert(key.clone(), selected.clone());
                        } else {
                            return Err(format!(
                                "{} already exists. Inspect Inventory before installing {}.",
                                analysis::location(key),
                                part.name
                            ));
                        }
                    }
                }
                files.insert(key.clone(), selected);
            }
            manifest.items.insert(
                original.clone(),
                vault::Item {
                    hash,
                    bytes: data.len(),
                    kind: vault::category(original).into(),
                    destination,
                    selectable: false,
                },
            );
        }
        manifest.collection = Some(info.clone());
        vault::save(library, &source, &manifest, &bundle.files)?;
        if let Some(target) = variant {
            let original = lib.mods.get_mut(target).unwrap();
            if !files
                .keys()
                .any(|k| original.files.contains_key(k) && !config(k))
            {
                return Err(
                    "No shared upstream runtime file. Review this variant manually.".into(),
                );
            }
            if original.builds.iter().any(|b| b.source == source) {
                return Err("This build is already saved.".into());
            }
            original.builds.insert(
                0,
                Version {
                    source,
                    manifest,
                    files,
                },
            );
            continue;
        }
        if let Some(m) = lib.mods.get_mut(&id) {
            m.name = part.name.clone();
            m.previous_settings.clear();
            m.parked.retain(|k| files.contains_key(k));
            swap_version(
                m,
                Version {
                    source,
                    manifest,
                    files,
                },
            );
            continue;
        }
        lib.mods.insert(
            id,
            Mod {
                name: part.name.clone(),
                manifest,
                source,
                files,
                ..Default::default()
            },
        );
    }
    check_owners(&lib.mods)
}
fn run(root: &Path, library: &Path, action: &str, id: &str, arg: Value) -> Result<Value> {
    run_inner(root, library, action, id, arg, None, None)
}
#[derive(Clone, Serialize)]
pub(super) struct LocalUpdate {
    id: String,
    source: String,
    previous: Files,
}
pub(super) fn previous_loader(
    db: &Connection,
    root: &Path,
    manifest: &vault::Manifest,
) -> Result<Option<String>> {
    let Some(key) = vault::loose_asi(manifest) else {
        return Ok(None);
    };
    if !db.table_exists(None, "managed").map_err(err)? {
        return Ok(None);
    }
    let raw: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [root.to_string_lossy()],
            |row| row.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(raw) = raw else { return Ok(None) };
    let lib: Library = serde_json::from_str(&raw).map_err(err)?;
    let name = key.strip_prefix(":plugins/").unwrap_or(key);
    let mut choices = lib
        .mods
        .values()
        .filter(|m| {
            !m.source.contains(" · ")
                && !m.manifest.analysis.loader.is_empty()
                && vault::loose_asi(&m.manifest).is_some_and(|f| f.rsplit('/').next() == Some(name))
        })
        .map(|m| m.manifest.analysis.loader.clone());
    let first = choices.next();
    Ok(if choices.next().is_none() {
        first
    } else {
        None
    })
}
pub(super) fn match_update(
    db: &Connection,
    root: &Path,
    receipt: &Receipt,
) -> Result<Option<LocalUpdate>> {
    if receipt.source.contains(" · ") || !db.table_exists(None, "managed").map_err(err)? {
        return Ok(None);
    }
    let raw: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [root.to_string_lossy()],
            |row| row.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(raw) = raw else { return Ok(None) };
    let lib: Library = serde_json::from_str(&raw).map_err(err)?;
    let incoming: Files = receipt
        .files
        .iter()
        .cloned()
        .zip(receipt.hashes.iter().cloned())
        .collect();
    let mut matches = lib.mods.iter().filter(|(_, m)| {
        m.files
            .keys()
            .any(|k| incoming.contains_key(k) && vault::category(k) == "Plugin")
    });
    let Some((id, m)) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some()
        || m.source.contains(" · ")
        || m.manifest.folder.is_empty()
        || m.manifest.collection.is_some()
        || m.official.is_some()
        || m.pin
        || m.disabled
        || !m.parked.is_empty()
        || m.files == incoming
        || !m.files.keys().all(|k| incoming.contains_key(k))
    {
        return Ok(None);
    }
    for (k, h) in &m.files {
        if read(root, k)?.map(|b| digest(&b)).as_ref() != Some(h) {
            return Ok(None);
        }
    }
    if m.files
        .keys()
        .any(|k| native_file(k) && target(root, &format!("{k}.disabled")).is_ok_and(|p| p.exists()))
    {
        return Ok(None);
    }
    let added: Vec<_> = incoming
        .keys()
        .filter(|k| !m.files.contains_key(*k))
        .cloned()
        .collect();
    if validate_preview(
        root,
        &Receipt {
            files: added.clone(),
            ..receipt.clone()
        },
        &[],
    )
    .and_then(|_| reserve_check(db, root, &added))
    .is_err()
    {
        return Ok(None);
    }
    Ok(Some(LocalUpdate {
        id: id.clone(),
        source: m.source.clone(),
        previous: m.files.clone(),
    }))
}
pub(super) fn update_local(pack: Package) -> Result<()> {
    let id = pack
        .preview
        .update
        .as_ref()
        .ok_or("Missing previous version")?
        .id
        .clone();
    run_inner(
        &pack.preview.runner.clone(),
        &pack.library.clone(),
        "Update local package",
        &id,
        Value::Null,
        None,
        Some(pack),
    )
    .map(|_| ())
}
fn run_inner(
    root: &Path,
    library: &Path,
    action: &str,
    id: &str,
    arg: Value,
    bundles: Option<Vec<Bundle>>,
    local_package: Option<Package>,
) -> Result<Value> {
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
        let receipt: Value = serde_json::from_str(&text).map_err(err)?;
        let installed_at = receipt["installed_at"].as_u64().unwrap_or(0);
        let manifest = receipt
            .get("manifest")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(err)?
            .unwrap_or_default();
        let r: Receipt = serde_json::from_value(receipt).map_err(err)?;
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
        lib.activity.insert(
            0,
            json!({"time":installed_at,"text":format!("Installed {}",name)}),
        );
        lib.mods.insert(
            n.to_string(),
            Mod {
                manifest,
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
    let original = crate::runner_name(root) == Some("VODKA");
    let mut interrupted = vec![];
    let mut q=db.prepare("SELECT i.id,i.receipt,p.paths FROM installs i LEFT JOIN preserved p ON p.install_id=i.id WHERE i.runner=?1 AND i.complete=0").map_err(err)?;
    let rows = q
        .query_map([&key], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(err)?;
    for row in rows {
        let (n, raw, keep) = row.map_err(err)?;
        let receipt: Receipt = serde_json::from_str(&raw).map_err(err)?;
        let kept: Vec<String> =
            serde_json::from_str(keep.as_deref().unwrap_or("[]")).map_err(err)?;
        let mut lines = vec![];
        let mut remove = Files::new();
        for (f, h) in receipt.files.iter().zip(&receipt.hashes) {
            let state = if kept.contains(f) {
                "Keep existing"
            } else {
                match read(root, f)? {
                    None => "Absent",
                    Some(b) if digest(&b) == *h => {
                        remove.insert(f.clone(), h.clone());
                        "Remove"
                    }
                    Some(_) => "Keep modified",
                }
            };
            lines.push(format!("{state} · {f}"))
        }
        let token = digest(serde_json::to_string(&remove).map_err(err)?.as_bytes());
        if action == "recoverInstall" && id == n.to_string() {
            reserve_check(&db, root, &remove.keys().cloned().collect::<Vec<_>>())?;
            if arg != token {
                return Err("Files changed. Rescan before recovery.".into());
            }
            for (f, h) in &remove {
                if read(root, f)?.as_deref().map(digest).as_ref() != Some(h) {
                    return Err("External edit during recovery.".into());
                }
                fs::remove_file(target(root, f)?).map_err(err)?;
            }
            db.execute("DELETE FROM installs WHERE id=?1 AND complete=0", [n])
                .map_err(err)?;
            return Ok(json!({"recovered":n}));
        }
        interrupted
            .push(json!({"id":n.to_string(),"source":receipt.source,"lines":lines,"token":token}));
    }
    drop(q);
    if !interrupted.is_empty() && action != "list" {
        return Err("Review interrupted installation in Changes.".into());
    }
    let mut actual = Files::new();
    let live = deployed(&lib.mods);
    for (k, m) in &lib.mods {
        for (p, h) in &m.files {
            let expected = placed(m, p);
            if expected.is_none() && live.contains_key(p) {
                continue;
            }
            let mut paths = vec![p.clone()];
            if original && native_file(p) {
                paths.push(format!("{p}.disabled"))
            }
            for path in paths {
                let bytes = read(root, &path)?;
                if let Some(b) = &bytes {
                    let hash = digest(b);
                    if &hash == h {
                        store(&db, b)?;
                    }
                    actual.insert(path.clone(), hash);
                }
                let wanted = expected.as_ref() == Some(&path);
                if (!wanted && bytes.is_some()) || (wanted && actual.get(&path) != Some(h)) {
                    issues.entry(k.clone()).or_default().push(format!(
                        "{} · {path}",
                        if !wanted {
                            "Unexpected"
                        } else if bytes.is_some() {
                            "Changed"
                        } else {
                            "Missing"
                        }
                    ))
                }
            }
        }
    }
    let mut before = live;
    let mut desired = None;
    match action {
        "moveAsi" => {
            let m = lib.mods.get_mut(id).ok_or("Missing package")?;
            let old = vault::single_asi(&m.manifest)
                .ok_or("Only standalone ASIs can switch loaders.")?
                .to_owned();
            if issues.contains_key(id)
                || m.disabled
                || m.official.is_some()
                || m.next.is_some()
                || !m.parked.is_empty()
                || m.files.len() != 1
                || arg["from"] != old
                || arg["hash"] != *m.files.get(&old).ok_or("Missing ASI")?
            {
                return Err("Rescan and resolve changes, enable the official build and clear staged updates before moving.".into());
            }
            let next = vault::route_asi(
                &mut m.manifest,
                arg["to"].as_str().ok_or("Missing destination")?,
            )?;
            if next == old {
                return Err("Already in that folder.".into());
            }
            reserve_check(&db, root, std::slice::from_ref(&next))?;
            validate(root, std::slice::from_ref(&next))?;
            if native_file(&next)
                && target(root, &format!("{next}.disabled"))?
                    .try_exists()
                    .map_err(err)?
            {
                return Err("A disabled copy already exists.".into());
            }
            let hash = m.files.remove(&old).ok_or("Missing source file")?;
            m.files.insert(next, hash);
            m.native = false;
        }
        "Update local package" => {
            let pack = local_package.ok_or("Review the ZIP through Add mod first.")?;
            let prev = pack.preview.update.ok_or("Preview expired")?;
            let receipt = pack.preview.receipt;
            let m = lib.mods.get_mut(id).ok_or("No matching package")?;
            if issues.contains_key(id)
                || m.source != prev.source
                || m.files != prev.previous
                || m.pin
                || m.disabled
                || m.official.is_some()
                || !m.parked.is_empty()
                || m.manifest.collection.is_some()
                || !pack.preview.shared.is_empty()
            {
                return Err("The package changed. Review the files again.".into());
            }
            let added: Vec<_> = receipt
                .files
                .iter()
                .filter(|k| !m.files.contains_key(*k))
                .cloned()
                .collect();
            validate_preview(
                root,
                &Receipt {
                    files: added.clone(),
                    ..receipt.clone()
                },
                &[],
            )?;
            reserve_check(&db, root, &added)?;
            let mut files = Files::new();
            for (f, b) in pack.data {
                files.insert(f, store(&db, &b)?);
            }
            vault::save(
                library,
                &receipt.source,
                &pack.preview.manifest,
                &pack.original,
            )?;
            swap_version(
                m,
                Version {
                    manifest: pack.preview.manifest,
                    source: receipt.source,
                    files,
                },
            );
        }
        "Install collection" => {
            if !issues.is_empty() {
                return Err("Resolve managed changes first.".into());
            }
            add_components(
                root,
                library,
                &db,
                &mut lib,
                &mut before,
                bundles.ok_or("Missing verified payload")?,
            )?;
        }
        "reviewReset" | "resetManaged" => {
            if !issues.is_empty() {
                return Err("Resolve external changes before removing files.".into());
            }
            let keys: Vec<String> = if id.is_empty() {
                lib.mods.keys().cloned().collect()
            } else {
                vec![id.into()]
            };
            if keys.is_empty() {
                return Err("No managed mods to remove.".into());
            }
            let mut names = vec![];
            for k in keys {
                let m = lib.mods.remove(&k).ok_or("Unknown package")?;
                names.push(m.name);
            }
            let after = deployed(&lib.mods);
            let removed: Files = before
                .iter()
                .filter(|(k, _)| !after.contains_key(*k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            crate::ownership::protect(&crate::ownership::load(root, &db)?, removed.keys())?;
            let token =
                digest(&serde_json::to_vec(&(&names, &removed, &after, &raw)).map_err(err)?);
            if action == "reviewReset" {
                return Ok(
                    json!({"token":token,"names":names,"files":removed.keys().collect::<Vec<_>>()}),
                );
            }
            if arg != token {
                return Err("The plan changed. Review removal again.".into());
            }
            lib.undo = None;
            lib.profile.clear();
        }
        "openArchive" => {
            let m = lib.mods.get(id).ok_or("Missing package")?;
            let dir = vault::folder(library, &m.manifest)?;
            let explorer =
                PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows folder missing")?)
                    .join("explorer.exe");
            std::process::Command::new(explorer)
                .arg(dir)
                .spawn()
                .map_err(err)?;
            return Ok(Value::Null);
        }
        "document" => {
            let m = lib.mods.get(id).ok_or("Missing mod")?;
            return Ok(json!(vault::document(
                library,
                &m.manifest,
                arg.as_str().ok_or("Missing document")?
            )?));
        }
        "migrationPreview" | "organize" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            if !m.manifest.folder.is_empty() {
                return Err("This version is already organized.".into());
            }
            if issues.contains_key(id) || m.next.is_some() {
                return Err("Resolve edits and staged updates before organizing.".into());
            }
            let mut original = Vec::new();
            for (f, h) in &m.files {
                original.push((f.clone(), blob(&db, h)?));
            }
            let keep: Vec<String> =
                serde_json::from_value(arg.get("keep").cloned().unwrap_or(json!([])))
                    .map_err(err)?;
            let (manifest, data) = vault::plan(&m.source, &original, "", "", &keep, &[])?;
            let token = digest(&serde_json::to_vec(&manifest).map_err(err)?);
            if action == "migrationPreview" {
                return Ok(json!({"manifest":manifest,"token":token}));
            }
            if arg["token"] != token {
                return Err("Files changed. Review migration again.".into());
            }
            vault::save(library, &m.source, &manifest, &original)?;
            m.history.insert(
                0,
                Version {
                    manifest: m.manifest.clone(),
                    source: m.source.clone(),
                    files: m.files.clone(),
                },
            );
            m.files = data.into_iter().map(|(f, b)| (f, digest(&b))).collect();
            m.manifest = manifest;
        }
        "readConfig" | "saveConfig" | "undoConfig" => {
            let m = lib.mods.get_mut(id).ok_or("Missing package")?;
            let f = arg["path"].as_str().ok_or("Choose a settings file")?;
            if !config(f) || issues.contains_key(id) {
                return Err(
                    "Choose a tracked configuration and resolve external edits first.".into(),
                );
            }
            let h = m.files.get_mut(f).ok_or("Unknown settings file")?;
            let bytes = blob(&db, h)?;
            if bytes.len() > 512 * 1024 || bytes.contains(&0) {
                return Err("Use an external editor for this file.".into());
            }
            let text =
                String::from_utf8(bytes).map_err(|_| "Only UTF-8 settings can be edited here.")?;
            if action == "readConfig" {
                return Ok(json!({"text":text,"hash":h}));
            }
            if arg["hash"] != *h {
                return Err("Settings changed. Reopen the editor.".into());
            }
            let new = if action == "undoConfig" {
                m.previous_settings
                    .get(f)
                    .cloned()
                    .ok_or("No previous settings")?
            } else {
                let value = arg["text"].as_str().ok_or("Missing settings")?;
                if value.len() > 512 * 1024 || value.contains('\0') {
                    return Err("Invalid or oversized settings.".into());
                }
                let value = if text.contains("\r\n") {
                    value.replace("\r\n", "\n").replace('\n', "\r\n")
                } else {
                    value.to_string()
                };
                if f.to_lowercase().ends_with(".json") {
                    serde_json::from_str::<Value>(value.trim_start_matches('\u{feff}'))
                        .map_err(err)?;
                }
                store(&db, value.as_bytes())?
            };
            m.previous_settings.insert(f.into(), h.clone());
            *h = new;
        }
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
            package.native = false;
            package.parked.clear();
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
        "estimate" | "clean" => {
            let tx = db.unchecked_transaction().map_err(err)?;
            let mut count = 0;
            for m in lib.mods.values_mut() {
                if m.pin || m.official.is_some() {
                    continue;
                }
                let keep = if m.retain == 0 { 2 } else { m.retain - 1 };
                count += m.history.len().saturating_sub(keep);
                m.history.truncate(keep);
            }
            let mut refs = HashSet::new();
            fn mark(v: &Value, refs: &mut HashSet<String>) {
                match v {
                    Value::Object(map) => {
                        for val in map.values() {
                            mark(val, refs)
                        }
                    }
                    Value::Array(list) => {
                        for val in list {
                            mark(val, refs)
                        }
                    }
                    Value::String(t) if t.len() == 64 => {
                        refs.insert(t.clone());
                    }
                    _ => (),
                }
            }
            mark(&json!(lib), &mut refs);
            for sql in [
                "SELECT state FROM managed WHERE root<>?1",
                "SELECT changes FROM recovery WHERE ?1 IS NOT NULL",
                "SELECT receipt FROM installs WHERE complete=0 AND ?1 IS NOT NULL",
            ] {
                let mut q = tx.prepare(sql).map_err(err)?;
                for row in q
                    .query_map([&key], |r| r.get::<_, String>(0))
                    .map_err(err)?
                {
                    mark(
                        &serde_json::from_str(&row.map_err(err)?).map_err(err)?,
                        &mut refs,
                    )
                }
            }
            let mut trash = vec![];
            let mut bytes = 0i64;
            {
                let mut q = tx
                    .prepare("SELECT hash,length(data) FROM content ORDER BY hash")
                    .map_err(err)?;
                for row in q
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                    .map_err(err)?
                {
                    let (hash, size) = row.map_err(err)?;
                    if !refs.contains(&hash) {
                        trash.push(hash);
                        bytes += size
                    }
                }
            }
            let token = digest(
                serde_json::to_string(&json!([trash, count, bytes, key, raw]))
                    .map_err(err)?
                    .as_bytes(),
            );
            if action == "estimate" {
                return Ok(json!({"count":count,"bytes":bytes,"blobs":trash.len(),"token":token}));
            }
            if arg != token {
                return Err("Library changed. Run the estimate again.".into());
            }
            tx.execute(
                "UPDATE managed SET state=?1 WHERE root=?2",
                params![serde_json::to_string(&lib).map_err(err)?, key],
            )
            .map_err(err)?;
            for hash in trash {
                tx.execute("DELETE FROM content WHERE hash=?1", [hash])
                    .map_err(err)?;
            }
            tx.commit().map_err(err)?;
            return Ok(json!({"bytes":bytes}));
        }
        "export" => {
            if id.is_empty() && !issues.is_empty() {
                return Err("Resolve external edits before exporting.".into());
            }
            let mut snapshot = if id.is_empty() {
                lib.mods.clone()
            } else {
                lib.profiles.get(id).cloned().ok_or("Unknown profile")?
            };
            for item in snapshot.values_mut() {
                item.next = None;
                item.history.clear();
                item.builds.clear();
                for hash in item.files.values() {
                    blob(&db, hash)?;
                }
            }
            let hash = digest(serde_json::to_vec(&snapshot).map_err(err)?.as_slice());
            lib.exports.insert(hash.clone(), snapshot);
            deploy(&db, root, &key, before.clone(), before, &lib)?;
            return Ok(json!({"modvi":1,"snapshot":hash,"name":id}));
        }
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
                if let Some(hash) = arg["snapshot"].as_str() {
                    snap = lib
                        .exports
                        .get(hash)
                        .cloned()
                        .ok_or("Use the original runner and library containing this export.")?;
                } else {
                    let spec: Vec<Value> = serde_json::from_value(arg).map_err(err)?;
                    let mut chosen = HashSet::new();
                    for m in snap.values_mut() {
                        m.disabled = true;
                        m.native = false;
                        m.parked.clear()
                    }
                    for v in spec {
                        let (key,m)=snap.iter_mut().find(|(_,m)|v["name"]==m.name && v["source"]==m.source && v["files"]==json!(m.files)).ok_or("Missing exact package or settings. Import the matching files first.")?;
                        if !chosen.insert(key.clone()) {
                            return Err("Duplicate package in profile.".into());
                        }
                        m.disabled = v["disabled"].as_bool().ok_or("Invalid deployment state")?;
                        m.native = original && native_toggle(&m.files);
                    }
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
                    off.native = original && native_toggle(&off.files);
                    off.parked.clear();
                    off.disabled = true;
                    off
                });
            }
            for (k, entry) in &mut snap {
                if let Some(active) = lib.mods.get(k) {
                    if let Some(v) = &active.fork {
                        entry.fork = Some(v.clone());
                        entry.dev = active.dev.clone();
                    }
                    let mut versions = active.builds.clone();
                    if active.official.is_some() {
                        versions.insert(
                            0,
                            Version {
                                manifest: active.manifest.clone(),
                                source: active.source.clone(),
                                files: active.files.clone(),
                            },
                        );
                    }
                    for v in versions.into_iter().rev() {
                        entry.builds.retain(|b| b.source != v.source);
                        entry.builds.insert(0, v);
                    }
                }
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
                }
                "cancel" => m.next = None,
                _ => {
                    if m.official.is_some() || m.pin || issues.contains_key(id) {
                        return Err(
                            "Restore the official package, resolve edits and unpin first.".into(),
                        );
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
            link_output(&db, library, id, m, &arg)?;
        }
        "switchBuild" => {
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            if m.pin || issues.contains_key(id) || m.next.is_some() {
                return Err("Resolve edits, discard staged updates and unpin first.".into());
            }
            select_build(m, &arg)?;
        }
        "stage" | "quickUpdate" => {
            let quick = action == "quickUpdate";
            let m = lib.mods.get_mut(id).ok_or("Missing mod")?;
            if m.next.is_some() || m.manifest.collection.is_some() {
                return Err("Review the staged update or collection first.".into());
            }
            if quick
                && (m.compatibility == "Incompatible"
                    || arg["source"] != m.source
                    || !m.parked.is_empty())
            {
                return Err(
                    "Mod state changed or requires review. Refresh and review the update.".into(),
                );
            }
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
            let current = m.source.split(" · ").nth(1).unwrap_or_default();
            let tag = arg["tag"].as_str().ok_or("Missing tag")?;
            if quick && crate::github::relation(current, tag) != "newer" {
                return Err("Verify the version order manually.".into());
            }
            if matches!(crate::github::relation(current, tag), "current" | "older") {
                return Err("Select a newer release. Use version history for rollback.".into());
            }
            let (source, data) = crate::github::release_files(
                repo,
                arg["tag"].as_str().ok_or("Missing tag")?,
                arg["asset"].as_u64().ok_or("Missing asset")?,
                m.beta,
                quick,
            )?;
            let original = data;
            let (mut manifest, mut data) = vault::plan(
                &source,
                &original,
                &m.manifest.root,
                &m.manifest.prefix,
                &m.manifest.extras,
                &m.manifest.omit,
            )?;
            vault::apply_loader(&mut manifest, &mut data, &m.manifest.analysis.loader)?;
            if manifest.analysis.external_only
                || (changed_layout(&m.manifest, &manifest)
                    && !m.files.keys().all(|f| data.iter().any(|(p, _)| p == f)))
            {
                return Err("Installation method changed and old destinations are missing. Review through Add mod.".into());
            }
            vault::save(library, &source, &manifest, &original)?;
            let mut files = Files::new();
            for (f, b) in data {
                files.insert(f, store(&db, &b)?);
            }
            finish_update(
                m,
                Version {
                    manifest,
                    source,
                    files,
                },
                quick,
            );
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
                let state = crate::github::relation(
                    m.source.split(" · ").nth(1).unwrap_or_default(),
                    next.source.split(" · ").nth(1).unwrap_or_default(),
                );
                if matches!(state, "current" | "older")
                    || (ids.len() > 1
                        && (state != "newer"
                            || m.compatibility == "Incompatible"
                            || changed_layout(&m.manifest, &next.manifest)))
                {
                    return Err("Review this staged version individually or discard it.".into());
                }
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
                let rel = if original
                    && let Some(on) = f.strip_suffix(".disabled")
                    && native_file(on)
                {
                    m.parked.insert(on.into());
                    on
                } else {
                    f
                };
                if m.files.insert(rel.into(), store(&db, &b)?).is_some() {
                    return Err("Duplicate plugin".into());
                }
            }
            if m.files.is_empty() {
                return Err("Select at least one file.".into());
            }
            m.native = original && native_toggle(&m.files);
            if m.native && m.parked.len() == m.files.keys().filter(|f| native_file(f)).count() {
                m.disabled = true;
                m.parked.clear()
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
                if m.disabled && !m.native {
                    return Err(
                        "A disabled package has conflicting files. Move them aside first.".into(),
                    );
                }
                let mut parked = HashSet::new();
                for (f, h) in &mut m.files {
                    let mut path = f.clone();
                    let mut bytes = read(root, f)?;
                    before.remove(f);
                    if original && native_file(f) {
                        let off = format!("{f}.disabled");
                        before.remove(&off);
                        if let Some(b) = read(root, &off)? {
                            if bytes.is_some() {
                                return Err(format!(
                                    "Both enabled and disabled copies exist for {f}. Resolve this conflict first."
                                ));
                            }
                            path = off;
                            bytes = Some(b);
                            parked.insert(f.clone());
                        }
                    }
                    if let Some(b) = bytes {
                        let hash = store(&db, &b)?;
                        before.insert(path, hash.clone());
                        if action == "sync" {
                            if *h != hash && config(f) {
                                m.previous_settings.insert(f.clone(), h.clone());
                            }
                            *h = hash
                        }
                    } else if action == "sync" {
                        return Err("Cannot adopt missing files.".into());
                    }
                }
                if action == "sync" && original {
                    m.native = native_toggle(&m.files);
                    m.disabled = m.native
                        && m.files
                            .keys()
                            .filter(|f| native_file(f))
                            .all(|f| parked.contains(f));
                    m.parked = if m.disabled { HashSet::new() } else { parked };
                }
            } else {
                if issues.contains_key(id) {
                    return Err("Review changed or missing files before proceeding.".into());
                }
                if action == "toggle" {
                    m.native = original && native_toggle(&m.files);
                    m.parked.clear();
                    m.disabled = !m.disabled
                } else {
                    let m = lib.mods.remove(id).unwrap();
                    let mut after = deployed(&lib.mods);
                    if !m.disabled || m.native {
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
        let label = lib.mods.get(id).map(|m| m.name.as_str()).unwrap_or(
            if action == "Install collection" {
                "Selected components"
            } else {
                id
            },
        );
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
        json!({"original":original,"interrupted":interrupted,"activity":lib.activity,"profiles":lib.profiles,"profile":lib.profile,"mods":lib.mods,"issues":issues,"undo":lib.undo.is_some()}),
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
    #[test]
    fn companion_routing() {
        let files = vec![
            ("Tool.asi".into(), vec![1]),
            ("Tool.ini".into(), vec![2]),
            ("LICENSE".into(), vec![3]),
        ];
        let plan = |files: &Payload| vault::plan("Tool.zip", files, "", "", &[], &[]).unwrap();
        for dir in ["plugins", "mods"] {
            let (mut m, mut data) = plan(&files);
            assert_eq!(m.analysis.loose_asi, "Tool.asi");
            vault::apply_loader(&mut m, &mut data, dir).unwrap();
            assert_eq!(data.len(), 2);
            for (key, b) in data {
                let file = if b == [1] { "Tool.asi" } else { "Tool.ini" };
                assert_eq!(analysis::location(&key), format!("{dir}/{file}"));
                assert_eq!(m.items[file].destination.as_ref(), Some(&key));
            }
            assert!(m.items["LICENSE"].destination.is_none());
        }
        let (mut custom, mut data) =
            vault::plan("Tool.zip", &files, "", "custom", &[], &[]).unwrap();
        vault::apply_loader(&mut custom, &mut data, "plugins").unwrap();
        assert!(data.iter().all(|(k, _)| k.starts_with(":plugins/custom/")));
        assert!(vault::apply_loader(&mut custom, &mut data, "../bad").is_err());
        for other in ["Other.ini", "Second.asi", "Data.dll"] {
            let mut f = files.clone();
            f.push((other.into(), vec![4]));
            assert!(plan(&f).0.analysis.loose_asi.is_empty());
        }
        for dir in ["mods", "plugins"] {
            let f = files[..2]
                .iter()
                .map(|(name, b)| (format!("{dir}/{name}"), b.clone()))
                .collect();
            let (mut m, mut data) = plan(&f);
            assert!(vault::apply_loader(&mut m, &mut data, "mods").is_err());
        }
    }

    #[test]
    #[ignore = "Read a selected two-file GitHub ASI package in a temporary runner"]
    fn companion_release_preview() {
        let (r, l) = setup();
        let env = |key: &str| std::env::var(key).unwrap();
        let (source, files) = crate::github::release_files(
            &env("MODVI_TEST_REPO"),
            &env("MODVI_OLD_TAG"),
            env("MODVI_OLD_ID").parse().unwrap(),
            false,
            true,
        )
        .unwrap();
        let pending = Pending::default();
        let preview = prepare_with_loader(
            &pending,
            r.path().into(),
            l.path().into(),
            source,
            files,
            "",
            "",
            &[],
            &[],
            "plugins",
        )
        .unwrap();
        let keys = preview.receipt.files;
        assert_eq!(keys.len(), 2);
        assert!(keys.iter().all(|k| k.starts_with(":plugins/")));
        println!("{keys:?}");
        apply(pending.0.lock().unwrap().take().unwrap()).unwrap();
        for k in keys {
            assert!(r.path().join(analysis::location(&k)).is_file());
        }
    }

    #[test]
    #[ignore = "Downloads two user-selected GitHub release ZIPs to a temporary ASI runner, never loads them"]
    fn quick_asi_release_roundtrip() {
        let (r, l) = setup();
        let env = |key: &str| std::env::var(key).unwrap();
        let repo = env("MODVI_TEST_REPO");
        let (source, files) = crate::github::release_files(
            &repo,
            &env("MODVI_OLD_TAG"),
            env("MODVI_OLD_ID").parse().unwrap(),
            false,
            true,
        )
        .unwrap();
        let pending = Pending::default();
        let p = prepare_with_loader(
            &pending,
            r.path().into(),
            l.path().into(),
            source.clone(),
            files,
            "",
            "",
            &[],
            &[],
            "plugins",
        )
        .unwrap();
        assert_eq!(p.receipt.files.len(), 1);
        let key = &p.receipt.files[0];
        assert!(key.starts_with(":plugins/"));
        apply(pending.0.lock().unwrap().take().unwrap()).unwrap();
        let op = |action: &str, id: &str, arg| run(r.path(), l.path(), action, id, arg).unwrap();
        let list = op("list", "", Value::Null);
        let id = list["mods"].as_object().unwrap().keys().next().unwrap();
        let updated = op(
            "quickUpdate",
            id,
            json!({"source":source,"asset":env("MODVI_NEW_ID").parse::<u64>().unwrap(),"tag":env("MODVI_NEW_TAG")}),
        );
        let row = &updated["mods"][id];
        assert!(row["next"].is_null(), "staged for review");
        assert_eq!(row["history"][0]["source"], source);
        let hash = || digest(&read(r.path(), key).unwrap().unwrap());
        assert_ne!(hash(), p.receipt.hashes[0]);
        assert_eq!(row["files"][key], hash());
        op("rollback", id, json!(0));
        assert_eq!(hash(), p.receipt.hashes[0]);
    }
    #[test]
    fn asi_switch_is_reversible_and_rejects_conflicts() {
        let (r, l) = setup();
        let state = Pending::default();
        let inputs = tempfile::tempdir().unwrap();
        for ext in ["dll", "lua", "luau", "asi"] {
            let path = inputs.path().join(format!("Example.{ext}"));
            fs::write(&path, b"example").unwrap();
            let p = prepare(
                &state,
                r.path().into(),
                l.path().into(),
                "Example".into(),
                local(&path).unwrap(),
            )
            .unwrap();
            assert_eq!(p.receipt.files.len(), 1);
        }
        let data = local(&inputs.path().join("Example.asi")).unwrap();
        let plan = || {
            prepare_with_loader(
                &state,
                r.path().into(),
                l.path().into(),
                "Example.asi".into(),
                data.clone(),
                "",
                "",
                &[],
                &[],
                "plugins",
            )
            .unwrap()
        };
        assert_eq!(plan().receipt.files, [":plugins/Example.asi"]);
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        let op = |action: &str, id: &str, arg| run(r.path(), l.path(), action, id, arg);
        let listing = op("list", "", Value::Null).unwrap();
        let newer = prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Example-v2.zip".into(),
            vec![("Example.asi".into(), b"new".to_vec())],
        )
        .unwrap();
        assert!(newer.update.is_some());
        assert_eq!(newer.manifest.analysis.loader, "plugins");
        let id = listing["mods"].as_object().unwrap().keys().next().unwrap();
        let native = r.path().join("mods/Example.asi");
        let plugin = r.path().join("plugins/Example.asi");
        let change = |from: &str, to: &str| {
            op(
                "moveAsi",
                id,
                json!({"from":from,"to":to,"hash":digest(b"example")}),
            )
        };
        fs::write(&native, b"existing").unwrap();
        assert!(change(":plugins/Example.asi", "mods").is_err());
        assert_eq!(fs::read(&native).unwrap(), b"existing");
        fs::remove_file(&native).unwrap();
        change(":plugins/Example.asi", "mods").unwrap();
        assert!(!plugin.exists());
        assert_eq!(fs::read(&native).unwrap(), b"example");
        assert!(plan().conflict.is_some());
        change("Example.asi", "plugins").unwrap();
        assert!(!native.exists());
        assert_eq!(fs::read(&plugin).unwrap(), b"example");
        fs::write(&plugin, b"edited").unwrap();
        assert!(change(":plugins/Example.asi", "mods").is_err());
        assert!(!native.exists());
    }
    fn mixed_cycle(files: Payload) {
        let (r, l) = setup();
        let root = r.path();
        let library = l.path();
        let state = Pending::default();
        let preview = |files: Payload| {
            prepare(
                &state,
                root.into(),
                library.into(),
                "Release.zip".into(),
                files,
            )
            .unwrap()
        };
        let submit = || apply(state.0.lock().unwrap().take().unwrap());
        let op = |action: &str, id: &str, arg| run(root, library, action, id, arg).unwrap();
        let p = preview(files.clone());
        assert_eq!(p.receipt.files.len(), 2);
        let script = p
            .receipt
            .files
            .iter()
            .find(|k| k.starts_with(":scripts/"))
            .unwrap();
        let plugin = p
            .receipt
            .files
            .iter()
            .find(|k| k.starts_with(":plugins/"))
            .unwrap();
        let s = target(root, script).unwrap();
        let b = target(root, plugin).unwrap();
        assert!(
            p.manifest
                .analysis
                .evidence
                .iter()
                .any(|e| e["name"] == "VISE" && e["kind"] == "Required")
        );
        assert!(p.manifest.items["README.md"].destination.is_none());
        let (remote, data) = vault::plan(
            "https://github.com/example/demo · v1.2 · Release.zip",
            &files,
            "",
            "",
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(remote.analysis.evidence, p.manifest.analysis.evidence);
        assert_eq!(
            data.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
            p.receipt.files
        );
        fs::create_dir_all(b.parent().unwrap()).unwrap();
        fs::write(&b, b"unrelated").unwrap();
        assert!(submit().is_err());
        assert!(!s.exists());
        assert_eq!(fs::read(&b).unwrap(), b"unrelated");
        fs::remove_file(&b).unwrap();
        let old = vec![(
            s.file_name().unwrap().to_str().unwrap().to_string(),
            b"previous script".to_vec(),
        )];
        preview(old);
        submit().unwrap();
        let snapshot = op("list", "", Value::Null);
        let id = snapshot["mods"].as_object().unwrap().keys().next().unwrap();
        assert!(preview(files.clone()).update.is_some());
        fs::write(&s, b"edits").unwrap();
        assert!(submit().is_err());
        assert!(!b.exists());
        fs::write(&s, b"previous script").unwrap();
        assert!(preview(files.clone()).update.is_some());
        submit().unwrap();
        for (k, bytes) in &data {
            assert_eq!(&fs::read(target(root, k).unwrap()).unwrap(), bytes)
        }
        op("toggle", id, Value::Null);
        assert!(!b.exists() && !s.exists());
        op("toggle", id, Value::Null);
        assert!(b.exists() && s.exists());
        op("rollback", id, json!(0));
        assert_eq!(fs::read(&s).unwrap(), b"previous script");
        assert!(!b.exists());
        op("rollback", id, json!(0));
        op("remove", id, Value::Null);
        assert!(!b.exists() && !s.exists());
        assert!(preview(files).conflict.is_none());
        submit().unwrap();
        assert!(b.exists() && s.exists());
    }
    #[test]
    fn local_and_remote_hybrid_lifecycle() {
        mixed_cycle(vec![
            ("Demo.luau".into(), vec![1]),
            ("Helper.asi".into(), vec![2]),
            ("README.md".into(), b"Requires VISE.".to_vec()),
        ]);
    }
    #[test]
    #[ignore = "Set MODVI_MIXED_ZIP to a ZIP with one script, one plugin and a README requiring VISE"]
    fn local_mixed_archive() {
        mixed_cycle(local(Path::new(&std::env::var_os("MODVI_MIXED_ZIP").unwrap())).unwrap());
    }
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
    fn component(id: &str, version: &str, items: &[(&str, &[u8])]) -> Bundle {
        use crate::github::collections::*;
        let files = items
            .iter()
            .map(|(path, bytes)| File {
                pack_rel: format!("pack/bin/{path}"),
                install_rel: format!("bin/{path}"),
                size_bytes: bytes.len() as u64,
                sha256: digest(bytes),
                preserve_if_exists: config(path),
            })
            .collect();
        let component = Component {
            id: id.into(),
            name: id.into(),
            files,
            version: version.into(),
            summary: String::new(),
            category: String::new(),
            requires_prompt_hub: false,
            hotkeys: vec![],
            optional_synergies: vec![],
            upstream: Value::Null,
        };
        Bundle {
            expected: None,
            origin: Origin {
                repo: "author/catalog".into(),
                commit: digest(version.as_bytes())[..40].into(),
                total: 3,
                pack_version: version.into(),
                component,
            },
            files: items
                .iter()
                .map(|(path, b)| (format!("pack/bin/{path}"), b.to_vec()))
                .collect(),
        }
    }
    #[test]
    fn independent_collection() {
        let (r, l) = setup();
        let root = r.path();
        let library = l.path();
        fs::create_dir(root.join("plugins")).unwrap();
        fs::write(root.join("plugins/opt.ini"), b"mine").unwrap();
        let a = || {
            component(
                "one",
                "1.0",
                &[
                    ("plugins/opt.asi", b"plugin"),
                    ("plugins/opt.ini", b"default"),
                ],
            )
        };
        let b = || {
            component(
                "two",
                "1.0",
                &[
                    ("scripts/sample.luau", b"script"),
                    ("scripts/lib/shared.luau", b"shared"),
                ],
            )
        };
        let c = || {
            component(
                "three",
                "1.0",
                &[
                    ("scripts/extra.luau", b"extra"),
                    ("scripts/lib/shared.luau", b"shared"),
                ],
            )
        };
        let id = b().origin.key();
        let other = c().origin.key();
        install_components(root, library, vec![a(), b(), c()]).unwrap();
        assert!(install_components(root, library, vec![a()]).is_err());
        assert_eq!(fs::read(root.join("plugins/opt.ini")).unwrap(), b"mine");
        let op = |action: &str, id: &str| run(root, library, action, id, Value::Null).unwrap();
        assert_eq!(op("list", "")["mods"].as_object().unwrap().len(), 3);
        op("toggle", &id);
        assert!(!root.join("scripts/sample.luau").exists());
        assert!(root.join("scripts/lib/shared.luau").exists());
        op("toggle", &id);
        op("remove", &other);
        assert!(root.join("scripts/lib/shared.luau").exists());
        op("remove", &id);
        assert!(!root.join("scripts/lib/shared.luau").exists());
        assert!(root.join("plugins/opt.asi").exists());
    }
    #[test]
    fn collection_updates_preserve_settings_and_pins() {
        let (r, l) = setup();
        let root = r.path();
        let library = l.path();
        let first = component(
            "one",
            "1.0",
            &[
                ("plugins/a.asi", b"original"),
                ("plugins/a.ini", b"my settings"),
            ],
        );
        let id = first.origin.key();
        let commit = first.origin.commit.clone();
        install_components(root, library, vec![first]).unwrap();
        let update = || {
            let mut b = component(
                "one",
                "2.0",
                &[("plugins/a.asi", b"new"), ("plugins/a.ini", b"default")],
            );
            b.expected = Some(commit.clone());
            install_components(root, library, vec![b])
        };
        let op = |a: &str, v| run(root, library, a, &id, v).unwrap();
        op("pin", Value::Null);
        assert!(update().is_err());
        op("pin", Value::Null);
        run(root, library, "snapshot", "Before update", Value::Null).unwrap();
        update().unwrap();
        assert!(update().is_err());
        assert_eq!(fs::read(root.join("plugins/a.asi")).unwrap(), b"new");
        assert_eq!(
            fs::read(root.join("plugins/a.ini")).unwrap(),
            b"my settings"
        );
        run(root, library, "switch", "Before update", Value::Null).unwrap();
        assert_eq!(fs::read(root.join("plugins/a.asi")).unwrap(), b"original");
        run(root, library, "switch", "Previous", Value::Null).unwrap();
        assert_eq!(fs::read(root.join("plugins/a.asi")).unwrap(), b"new");
        op("rollback", json!(0));
        assert_eq!(fs::read(root.join("plugins/a.asi")).unwrap(), b"original");
        assert_eq!(
            op("list", Value::Null)["mods"][&id]["manifest"]["collection"]["commit"],
            commit
        );
    }
    #[test]
    fn script_personal_output() {
        let (r, l) = setup();
        let out = tempfile::tempdir().unwrap();
        let comp = component("one", "1.0", &[("scripts/demo.luau", b"official")]);
        let id = comp.origin.key();
        install_components(r.path(), l.path(), vec![comp]).unwrap();
        let run_action = |action: &str, arg| run(r.path(), l.path(), action, &id, arg);
        fs::write(out.path().join("demo.luau"), b"mine").unwrap();
        run_action("linkDev", json!(out.path())).unwrap();
        run_action("switchBuild", json!("fork")).unwrap();
        assert_eq!(
            fs::read(r.path().join("scripts/demo.luau")).unwrap(),
            b"mine"
        );
        run_action("switchBuild", json!("official")).unwrap();
        assert_eq!(
            fs::read(r.path().join("scripts/demo.luau")).unwrap(),
            b"official"
        );
    }
    #[test]
    fn collection_variant_keeps_original() {
        let (r, l) = setup();
        let root = r.path();
        let library = l.path();
        let original = Pending::default();
        prepare(
            &original,
            root.into(),
            library.into(),
            "https://github.com/upstream/demo · 1.0".into(),
            vec![("package/plugins/demo.asi".into(), b"original".to_vec())],
        )
        .unwrap();
        apply(original.0.lock().unwrap().take().unwrap()).unwrap();
        let state = run(root, library, "list", "", Value::Null).unwrap();
        let id = state["mods"].as_object().unwrap().keys().next().unwrap();
        let mut alt = component("patched", "1.1", &[("plugins/demo.asi", b"patched")]);
        alt.expected = Some(format!("variant:{id}"));
        alt.origin.component.upstream = json!({"repo":"https://github.com/upstream/demo"});
        install_components(root, library, vec![alt]).unwrap();
        let path = root.join("plugins/demo.asi");
        assert_eq!(fs::read(&path).unwrap(), b"original");
        let row = run(root, library, "list", id, Value::Null).unwrap();
        run(
            root,
            library,
            "switchBuild",
            id,
            row["mods"][id]["builds"][0]["source"].clone(),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"patched");
        run(root, library, "switchBuild", id, json!("official")).unwrap();
        assert_eq!(fs::read(path).unwrap(), b"original");
    }
    #[test]
    fn collection_collision_is_atomic() {
        let (r, l) = setup();
        let a = component("one", "1", &[("scripts/test.luau", b"x")]);
        let b = component("two", "1", &[("mods/a.dll", b"conflict")]);
        assert!(install_components(r.path(), l.path(), vec![a, b]).is_err());
        assert!(!r.path().join("scripts/test.luau").exists());
        assert_eq!(fs::read(r.path().join("mods/a.dll")).unwrap(), b"old");
    }
    #[test]
    fn history_preserves_config() {
        let mut m = Mod::default();
        m.files.insert("a.ini".into(), "mine".into());
        for n in 1..5 {
            swap_version(
                &mut m,
                Version {
                    manifest: Default::default(),
                    source: n.to_string(),
                    files: Files::new(),
                },
            )
        }
        assert_eq!(m.history.len(), 4);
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
    fn imported_build_survives_source_removal_and_cleanup() {
        let (r, l) = setup();
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("test.zip");
        if let Some(file) = std::env::var_os("MODVI_TEST_BUILD_ZIP") {
            fs::copy(file, &archive).unwrap();
        } else {
            let mut writer = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
            for (file, b) in [("plugins/demo.asi", "mine"), ("README.md", "notes")] {
                writer
                    .start_file(file, zip::write::SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(b.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
        }
        let input = local(&archive).unwrap();
        let (file, bytes) = input.iter().find(|(k, _)| k.ends_with(".asi")).unwrap();
        let pending = Pending::default();
        prepare(
            &pending,
            r.path().into(),
            l.path().into(),
            "Demo".into(),
            vec![(file.clone(), b"old".to_vec())],
        )
        .unwrap();
        apply(pending.0.lock().unwrap().take().unwrap()).unwrap();
        let op = |a: &str, v| run(r.path(), l.path(), a, "", v);
        let data = op("list", Value::Null).unwrap();
        let (id, m) = data["mods"].as_object().unwrap().iter().next().unwrap();
        let parent = m["manifest"]["folder"]
            .as_str()
            .unwrap()
            .rsplit_once('/')
            .unwrap()
            .0;
        let call = |action, arg| shared::work(l.path(), vec![r.path().into()], action, arg);
        let mut req =
            json!({"target":r.path(),"id":id,"path":archive,"name":"Patch","version":"../escape"});
        assert!(call("buildLink", req.clone()).is_err());
        let unrelated = tmp.path().join("unrelated");
        fs::create_dir_all(unrelated.join("plugins")).unwrap();
        fs::write(unrelated.join("plugins/different.asi"), b"another").unwrap();
        assert!(
            call(
                "buildLink",
                json!({"target":r.path(),"id":id,"path":unrelated,"remember":false})
            )
            .unwrap_err()
            .contains("No matching runtime")
        );
        assert!(
            call("buildList", req.clone()).unwrap()["options"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        req["version"] = json!("1.0-local.1");
        call("buildLink", req.clone()).unwrap();
        call("buildLink", req.clone()).unwrap();
        let catalog = call("buildList", req.clone()).unwrap();
        assert_eq!(catalog["options"].as_array().unwrap().len(), 1);
        assert!(catalog["dev"].is_null());
        let dir = PathBuf::from(catalog["folder"].as_str().unwrap());
        assert_eq!(
            dir.canonicalize().unwrap(),
            l.path()
                .join(parent)
                .join("personal")
                .canonicalize()
                .unwrap()
        );
        let stored = fs::read_dir(dir)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
            .join("original");
        for (f, b) in &input {
            assert_eq!(&fs::read(stored.join(f)).unwrap(), b);
        }
        fs::remove_file(archive).unwrap();
        assert_eq!(fs::read(r.path().join(file)).unwrap(), b"old");
        let estimate = op("estimate", Value::Null).unwrap();
        op("clean", estimate["token"].clone()).unwrap();
        req["choice"] = catalog["options"][0].clone();
        assert!(
            req["choice"]
                .as_str()
                .unwrap()
                .contains("Patch · 1.0-local.1")
        );
        req["token"] = call("buildPreview", req.clone()).unwrap()["token"].clone();
        call("buildApply", req).unwrap();
        assert_eq!(&fs::read(r.path().join(file)).unwrap(), bytes);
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
    fn native_toggle_and_launcher_sync() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let on = r.path().join("mods/a.dll");
        let off = r.path().join("mods/a.dll.disabled");
        op("toggle", id, Value::Null).unwrap();
        assert!(off.exists());
        assert_eq!(fs::read(r.path().join("mods/a.ini")).unwrap(), b"keep");
        fs::rename(&off, &on).unwrap();
        assert!(op("list", "", Value::Null).unwrap()["issues"][id].is_array());
        op("sync", id, Value::Null).unwrap();
        assert_eq!(
            op("list", "", Value::Null).unwrap()["mods"][id]["disabled"],
            false
        );
        fs::rename(&on, &off).unwrap();
        op("restore", id, Value::Null).unwrap();
        assert!(on.exists());
        assert!(!off.exists());
    }
    #[test]
    fn recover_incomplete_without_touching_edits() {
        let (r, l) = setup();
        let root = r.path().canonicalize().unwrap();
        let db = open_db(l.path()).unwrap();
        let rec = Receipt {
            source: "Test".into(),
            files: vec![
                "a.dll".into(),
                "changed.dll".into(),
                "a.ini".into(),
                "missing.dll".into(),
            ],
            hashes: vec![
                digest(b"old"),
                digest(b"expected"),
                digest(b"keep"),
                digest(b"x"),
            ],
            bytes: 6,
        };
        fs::write(root.join("mods/changed.dll"), b"edited").unwrap();
        db.execute(
            "INSERT INTO installs(runner,receipt) VALUES(?1,?2)",
            params![root.to_string_lossy(), serde_json::to_string(&rec).unwrap()],
        )
        .unwrap();
        let id = db.last_insert_rowid();
        db.execute(
            "INSERT INTO preserved VALUES(?1,?2)",
            params![id, "[\"a.ini\"]"],
        )
        .unwrap();
        let row = run(&root, l.path(), "list", "", Value::Null).unwrap();
        let token = row["interrupted"][0]["token"].clone();
        assert!(
            run(
                &root,
                l.path(),
                "recoverInstall",
                &id.to_string(),
                json!("stale")
            )
            .is_err()
        );
        run(&root, l.path(), "recoverInstall", &id.to_string(), token).unwrap();
        assert!(!root.join("mods/a.dll").exists());
        assert!(root.join("mods/a.ini").exists());
        assert_eq!(fs::read(root.join("mods/changed.dll")).unwrap(), b"edited");
    }
    #[test]
    fn keep_settings_and_recheck_preview() {
        let (r, l) = setup();
        fs::remove_file(r.path().join("mods/a.dll")).unwrap();
        let state = Pending::default();
        let plan = || {
            prepare(
                &state,
                r.path().into(),
                l.path().into(),
                "Test".into(),
                vec![
                    ("a.dll".into(), vec![1]),
                    ("a.ini".into(), b"default".to_vec()),
                ],
            )
            .unwrap()
        };
        assert_eq!(plan().kept[0].current, "keep");
        fs::write(r.path().join("mods/a.ini"), b"edit").unwrap();
        assert!(apply(state.0.lock().unwrap().take().unwrap()).is_err());
        plan();
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        assert_eq!(fs::read(r.path().join("mods/a.ini")).unwrap(), b"edit");
    }
    #[test]
    fn exported_settings_survive_cleanup() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let data = op("export", "", Value::Null).unwrap();
        fs::write(r.path().join("mods/a.ini"), b"new").unwrap();
        op("sync", id, Value::Null).unwrap();
        let db = open_db(l.path()).unwrap();
        let orphan = store(&db, b"orphan").unwrap();
        let estimate = op("estimate", "", Value::Null).unwrap();
        assert_eq!(estimate["bytes"], 6);
        assert!(blob(&db, &orphan).is_ok());
        assert!(op("clean", "", json!("wrong")).is_err());
        op("clean", "", estimate["token"].clone()).unwrap();
        assert!(blob(&db, &orphan).is_err());
        op("import", "Prior", data).unwrap();
        op("switch", "Prior", Value::Null).unwrap();
        assert_eq!(fs::read(r.path().join("mods/a.ini")).unwrap(), b"keep");
    }
    #[test]
    fn independent_build_settings() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let d = tempfile::tempdir().unwrap();
        let config = r.path().join("mods/a.ini");
        fs::write(d.path().join("a.dll"), b"fork").unwrap();
        fs::write(d.path().join("a.ini"), b"personal").unwrap();
        op("linkDev", id, json!(d.path())).unwrap();
        op("switchBuild", id, json!("fork")).unwrap();
        assert_eq!(fs::read(&config).unwrap(), b"personal");
        fs::write(&config, b"custom").unwrap();
        op("sync", id, Value::Null).unwrap();
        op("switchBuild", id, json!("official")).unwrap();
        assert_eq!(fs::read(&config).unwrap(), b"keep");
        op("switchBuild", id, json!("fork")).unwrap();
        assert_eq!(fs::read(&config).unwrap(), b"custom");
    }
    #[test]
    fn config_editor_preserves_line_endings_and_rejects_stale_writes() {
        let (r, l) = setup();
        let file = r.path().join("mods/a.ini");
        fs::write(&file, b"price=1\r\n").unwrap();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let hash = op("readConfig", id, json!({"path":"a.ini"})).unwrap()["hash"].clone();
        let edit = json!({"path":"a.ini","hash":hash,"text":"price=2\n"});
        op("saveConfig", id, edit.clone()).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"price=2\r\n");
        assert!(op("saveConfig", id, edit).is_err());
        op(
            "undoConfig",
            id,
            json!({"path":"a.ini","hash":digest(b"price=2\r\n")}),
        )
        .unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"price=1\r\n");
    }
    #[test]
    fn retention_respects_pins_and_review() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let db = open_db(l.path()).unwrap();
        let raw: String = db
            .query_row("SELECT state FROM managed", [], |row| row.get(0))
            .unwrap();
        let mut lib: Library = serde_json::from_str(&raw).unwrap();
        let m = lib.mods.get_mut(id).unwrap();
        for i in 1..=4 {
            m.history.push(Version {
                manifest: Default::default(),
                source: i.to_string(),
                files: BTreeMap::from([("a.dll".into(), store(&db, &[i]).unwrap())]),
            });
        }
        db.execute(
            "UPDATE managed SET state=?1",
            [serde_json::to_string(&lib).unwrap()],
        )
        .unwrap();
        op("pin", id, Value::Null).unwrap();
        assert_eq!(op("estimate", "", Value::Null).unwrap()["count"], 0);
        op("pin", id, Value::Null).unwrap();
        let plan = op("estimate", "", Value::Null).unwrap();
        assert_eq!(plan["count"], 2);
        assert_eq!(plan["bytes"], 2);
        assert_eq!(
            op("list", "", Value::Null).unwrap()["mods"][id]["history"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        op("clean", "", plan["token"].clone()).unwrap();
        assert_eq!(
            op("list", "", Value::Null).unwrap()["mods"][id]["history"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn inventory_follows_native_switches_and_removal() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Motels", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let db = open_db(l.path()).unwrap();
        let owners = || inventory_owners(&db, r.path()).unwrap();
        assert_eq!(owners()["mods/a.ini"], "Motels");
        op("toggle", id, Value::Null).unwrap();
        assert_eq!(owners()["mods/a.dll.disabled"], "Motels");
        op("remove", id, Value::Null).unwrap();
        assert!(owners().is_empty());
    }
    #[test]
    fn managed_plugin_lifecycle() {
        let (r, l) = setup();
        let state = Pending::default();
        let files = vec![
            ("Install Another.exe".into(), vec![1]),
            ("package/plugins/another.asi".into(), vec![2]),
            ("package/plugins/core/helper.exe".into(), vec![3]),
        ];
        prepare(
            &state,
            r.path().into(),
            l.path().into(),
            "Another".into(),
            files,
        )
        .unwrap();
        apply(state.0.lock().unwrap().take().unwrap()).unwrap();
        let op = |a: &str, id: &str| run(r.path(), l.path(), a, id, Value::Null);
        let row = op("list", "").unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let path = r.path().join("plugins/another.asi");
        op("toggle", id).unwrap();
        assert!(!path.exists());
        op("toggle", id).unwrap();
        assert_eq!(fs::read(&path).unwrap(), [2]);
        op("remove", id).unwrap();
        assert!(!path.exists());
        op("undo", "").unwrap();
        assert_eq!(fs::read(&path).unwrap(), [2]);
    }
    #[test]
    fn framework_guard_during_reset() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let manifest = r.path().join(".vise-install-manifest.json");
        let claim = |file: &str| {
            fs::write(
                &manifest,
                json!({"installed_files":[file],"file_hashes":{(file):digest(b"framework")}})
                    .to_string(),
            )
            .unwrap()
        };
        fs::create_dir_all(r.path().join("plugins")).unwrap();
        let plugin = r.path().join("plugins/helper.asi");
        fs::write(&plugin, b"framework").unwrap();
        claim("plugins/helper.asi");
        let plan = op("reviewReset", "", Value::Null).unwrap();
        claim("mods/a.dll");
        assert!(op("resetManaged", "", plan["token"].clone()).is_err());
        assert!(r.path().join("mods/a.dll").exists());
        claim("plugins/helper.asi");
        op("resetManaged", "", plan["token"].clone()).unwrap();
        assert_eq!(fs::read(plugin).unwrap(), b"framework");
        assert!(!r.path().join("mods/a.dll").exists());
    }
    #[test]
    fn reviewed_reset() {
        let (r, l) = setup();
        let op = |a: &str, id: &str, v| run(r.path(), l.path(), a, id, v);
        let row = op("adopt", "Test", json!(["a.dll", "a.ini"])).unwrap();
        let id = row["mods"].as_object().unwrap().keys().next().unwrap();
        let plan = op("reviewReset", id, Value::Null).unwrap();
        assert!(op("resetManaged", id, json!("wrong")).is_err());
        fs::write(r.path().join("mods/unowned.ini"), b"keep").unwrap();
        op("resetManaged", id, plan["token"].clone()).unwrap();
        assert!(!r.path().join("mods/a.ini").exists());
        assert!(r.path().join("mods/unowned.ini").exists());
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

// Inventory is a read-only view, including installs not yet imported by the Library page.
pub fn inventory_owners(db: &Connection, root: &Path) -> Result<BTreeMap<String, String>> {
    let key = root
        .canonicalize()
        .map_err(err)?
        .to_string_lossy()
        .into_owned();
    let mut lib = Library::default();
    if db.table_exists(None, "managed").map_err(err)? {
        let raw: Option<String> = db
            .query_row("SELECT state FROM managed WHERE root=?1", [&key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(err)?;
        if let Some(raw) = raw {
            lib = serde_json::from_str(&raw).map_err(err)?;
        }
    }
    let mut owners = BTreeMap::new();
    let mut record = |f: &str, name: &str| {
        let p = analysis::location(f).to_lowercase();
        owners
            .entry(p.clone())
            .and_modify(|n: &mut String| {
                n.push_str(" + ");
                n.push_str(name)
            })
            .or_insert_with(|| name.to_string());
        if native_file(f) {
            owners.insert(format!("{p}.disabled"), name.to_string());
        }
    };
    for item in lib.mods.values() {
        for f in item.files.keys() {
            record(f, &item.name)
        }
    }
    if db.table_exists(None, "installs").map_err(err)? {
        let mut stmt = db
            .prepare(
                "SELECT receipt FROM installs WHERE runner=?1 AND complete=1 AND id>?2 ORDER BY id",
            )
            .map_err(err)?;
        let rows = stmt
            .query_map(params![key, lib.seen], |r| r.get::<_, String>(0))
            .map_err(err)?;
        for row in rows {
            let receipt: Receipt = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
            let name = receipt
                .source
                .split(" · ")
                .next()
                .unwrap_or("")
                .rsplit('/')
                .next()
                .unwrap_or("");
            for f in receipt.files {
                record(&f, name)
            }
        }
    }
    Ok(owners)
}
pub fn reserve_check(db: &Connection, root: &Path, files: &[String]) -> Result<()> {
    crate::ownership::protect(&crate::ownership::frameworks(root), files.iter())?;
    if files.iter().any(|k| k.starts_with(":scripts/")) {
        let owners = inventory_owners(db, root)?;
        let paths = files.iter().filter(|k| k.starts_with(":scripts/"));
        crate::ownership::protect(&crate::ownership::load(root, db)?, paths.clone())?;
        for key in paths {
            if let Some(name) = owners.get(&analysis::location(key).to_lowercase()) {
                return Err(format!("Already managed by {name}. Open it in Library."));
            }
        }
    }
    if db.table_exists(None, "recovery").map_err(err)?
        && db
            .query_row(
                "SELECT COUNT(*) FROM recovery WHERE root=?1",
                [root.to_string_lossy()],
                |r| r.get::<_, i64>(0),
            )
            .map_err(err)?
            > 0
    {
        return Err("Recover the interrupted deployment first.".into());
    }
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
                "Managed package already owns these paths. Use Library to enable or update it."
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
pub async fn build_folder(app: tauri::AppHandle, archive: Option<bool>) -> Result<Option<PathBuf>> {
    use tauri_plugin_dialog::DialogExt;
    if archive.unwrap_or(false) {
        return app
            .dialog()
            .file()
            .set_title("Import a packaged personal build")
            .add_filter("ZIP archive", &["zip"])
            .blocking_pick_file()
            .map(|f| f.into_path().map_err(err))
            .transpose();
    }
    app.dialog()
        .file()
        .set_title("Choose packaged build output only")
        .blocking_pick_folder()
        .map(|f| f.into_path().map_err(err))
        .transpose()
}
#[tauri::command]
pub fn logical_inventory(runner: PathBuf, library: PathBuf) -> Result<Vec<Value>> {
    let db = open_db(&library)?;
    if !db.table_exists(None, "managed").map_err(err)? {
        return Ok(vec![]);
    }
    let root = runner.canonicalize().map_err(err)?;
    let raw: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [root.to_string_lossy()],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let lib: Library = serde_json::from_str(raw.as_deref().unwrap_or("{}")).map_err(err)?;
    let mut rows = vec![];
    for (id, m) in &lib.mods {
        let mut files = vec![];
        for f in m.files.keys() {
            let disk = placed(m, f).map(|rel| analysis::location(&rel));
            files.push(json!({"path":f.strip_prefix(analysis::PLUGINS).or_else(||f.strip_prefix(":scripts/")).unwrap_or(f),"disk":disk,"kind":vault::category(f)}));
        }
        for (f, item) in &m.manifest.items {
            if item.destination.is_none() {
                files.push(json!({"path":f,"disk":null,"kind":item.kind}))
            }
        }
        rows.push(json!({"id":id,"name":m.name,"source":m.source,"folder":m.manifest.folder,"files":files}));
    }
    Ok(rows)
}

fn link_output(
    db: &Connection,
    library: &Path,
    id: &str,
    m: &mut Mod,
    arg: &Value,
) -> Result<Version> {
    let path = PathBuf::from(
        arg.as_str()
            .or_else(|| arg["path"].as_str())
            .ok_or("Choose a build folder or ZIP")?,
    );
    let zip = path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
    let field = |key: &str| -> Result<String> {
        let value = arg.get(key).and_then(Value::as_str).unwrap_or("").trim();
        if value.chars().count() > 48
            || value
                .chars()
                .any(|c| c.is_control() || "/\\:<>|?*\"·".contains(c))
            || matches!(value, "." | "..")
        {
            return Err(
                "Use up to 48 characters without path separators or reserved symbols.".into(),
            );
        }
        Ok(value.to_owned())
    };
    let name = field("name")?;
    let version = field("version")?;
    let label = [name.as_str(), version.as_str()]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if linked(&fs::symlink_metadata(&path).map_err(err)?)
        || (!zip && (!path.is_dir() || path.join(".git").exists()))
    {
        return Err("Select only the packaged build output.".into());
    }
    let mut files = Files::new();
    let original = local(&path)?;
    let base = m
        .official
        .as_ref()
        .map(|v| &v.manifest)
        .unwrap_or(&m.manifest);
    let from_collection = base.collection.is_some();
    let (mut manifest, data) = if from_collection {
        component_output(base, &original)?
    } else {
        vault::plan(
            m.official
                .as_ref()
                .map(|v| v.source.as_str())
                .unwrap_or(&m.source),
            &original,
            "",
            &base.prefix,
            &[],
            &[],
        )?
    };
    if manifest.analysis.external_only
        || !manifest.analysis.installers.is_empty()
        || manifest.analysis.script != base.analysis.script
        || manifest.analysis.plugin != base.analysis.plugin
    {
        return Err("Choose a managed build with the same installation destination.".into());
    }
    let baseline = m.official.as_ref().map(|v| &v.files).unwrap_or(&m.files);
    if !data.iter().any(|(file, _)| {
        let ext = file.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        matches!(ext.as_str(), "asi" | "dll" | "lua" | "luau")
            && baseline.keys().any(|k| k.eq_ignore_ascii_case(file))
    }) {
        return Err("No matching runtime file. Check the selected mod and preserve its original install paths.".into());
    }
    for (f, b) in data {
        if f.split('/').any(|x| x.starts_with('.')) {
            return Err("Remove hidden files from build output.".into());
        }
        files.insert(f, store(db, &b)?);
    }
    m.dev = if !zip && arg.get("remember").and_then(Value::as_bool).unwrap_or(true) {
        path.to_string_lossy().into_owned()
    } else {
        String::new()
    };
    let fingerprint =
        digest(&serde_json::to_vec(&(&manifest.items, &name, &version)).map_err(err)?);
    let source = if label.is_empty() {
        format!("Personal · {}", &fingerprint[..10])
    } else {
        format!("Personal · {label} · {}", &fingerprint[..10])
    };
    manifest.folder = vault::personal_folder(
        base,
        id,
        if version.is_empty() {
            if name.is_empty() { "local" } else { &name }
        } else {
            &version
        },
        &fingerprint,
    );
    vault::save(library, &source, &manifest, &original)?;
    let clean = Version {
        manifest: manifest.clone(),
        source: source.clone(),
        files: files.clone(),
    };
    if let Some(old) = m.fork.clone() {
        if old.source != source && !m.builds.iter().any(|b| b.source == old.source) {
            m.builds.insert(0, old)
        }
    }
    if let Some(saved) = m
        .builds
        .iter()
        .find(|v| v.source == source)
        .or_else(|| m.fork.as_ref().filter(|v| v.source == source))
    {
        for (f, h) in &saved.files {
            if config(f) {
                files.insert(f.clone(), h.clone());
            }
        }
    }
    if m.official.is_some() && m.source == source {
        files = m.files.clone()
    }
    m.fork = Some(Version {
        manifest,
        source,
        files,
    });
    Ok(clean)
}
fn select_build(m: &mut Mod, arg: &Value) -> Result<()> {
    let current = Version {
        manifest: m.manifest.clone(),
        source: m.source.clone(),
        files: m.files.clone(),
    };
    if m.official.is_some() {
        m.builds.retain(|b| b.source != current.source);
        m.builds.insert(0, current.clone());
        if let Some(fork) = &mut m.fork
            && fork.source == current.source
        {
            *fork = current.clone()
        }
    }
    let next = if arg == "official" {
        m.official.take().ok_or("No original package")?
    } else {
        if m.official.is_none() {
            m.official = Some(current);
        }
        if arg == "fork" {
            let linked = m.fork.clone().ok_or("Link a build first")?;
            m.builds
                .iter()
                .find(|b| b.source == linked.source)
                .cloned()
                .unwrap_or(linked)
        } else {
            m.builds
                .iter()
                .find(|b| b.source == *arg)
                .cloned()
                .ok_or("Build unavailable")?
        }
    };
    m.parked.retain(|f| next.files.contains_key(f));
    m.previous_settings.clear();
    m.files = next.files;
    m.manifest = next.manifest;
    m.source = next.source;
    Ok(())
}
