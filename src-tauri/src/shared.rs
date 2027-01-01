use super::*;
#[path = "builds.rs"]
mod builds;
use std::collections::BTreeSet;
use std::path::Component;
fn state(db: &Connection, path: &Path) -> Result<Library> {
    let value: Option<String> = db
        .query_row(
            "SELECT state FROM managed WHERE root=?1",
            [path.to_string_lossy()],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    serde_json::from_str(value.as_deref().unwrap_or("{}")).map_err(err)
}
fn group(m: &Mod) -> String {
    let (manifest, source, files) = m
        .official
        .as_ref()
        .map(|v| (&v.manifest, &v.source, &v.files))
        .unwrap_or((&m.manifest, &m.source, &m.files));
    if let Some(c) = &manifest.collection {
        return c.key();
    }
    let repo = source.split(" · ").next().unwrap_or("");
    if repo.starts_with("https://github.com/") {
        return repo.trim_end_matches('/').to_lowercase();
    }
    let files = files
        .keys()
        .filter(|f| !config(f))
        .map(|k| k.rsplit('/').next().unwrap().to_lowercase())
        .collect::<Vec<_>>();
    format!("local:{}:{}", m.name.to_lowercase(), files.join("|"))
}
fn version(m: &Mod) -> String {
    if m.official.is_some() {
        return m.source.clone();
    }
    if let Some(c) = &m.manifest.collection {
        return c.component.version.clone();
    }
    if !m.manifest.analysis.version.is_empty() {
        return m.manifest.analysis.version.clone();
    }
    m.source.split(" · ").nth(1).unwrap_or("Local").into()
}
fn tequila(p: &Path) -> bool {
    crate::runners::is_tequila(p)
}
fn plain(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !linked(&m))
}
fn safe_relative(p: &str) -> bool {
    !p.contains([':', '\\'])
        && !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}
fn marketplace(root: &Path) -> Result<BTreeSet<String>> {
    if root
        .ancestors()
        .any(|dir| dir.join("game_scarlett_master.exe").exists())
        || !plain(&root.join("tequila.exe"))
        || ![
            "tequila-portable.txt",
            "vodka-portable.txt",
            "launcher-config.json",
        ]
        .iter()
        .any(|n| plain(&root.join(n)))
    {
        return Err(
            "Select the portable Tequila runner folder. Its ownership location is unverified."
                .into(),
        );
    }
    let path = root.join("marketplace-installed.json");
    let mut claims = BTreeSet::new();
    if !path.try_exists().map_err(err)? {
        return Ok(claims);
    }
    if !plain(&path) || path.metadata().map_err(err)?.len() > 8 * 1024 * 1024 {
        return Err("Cannot verify Tequila ownership.".into());
    }
    let v: Value = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
    if v["version"] != 1 {
        return Err("Unsupported Tequila ownership format.".into());
    }
    for entry in v["mods"].as_array().ok_or("Missing marketplace records")? {
        for f in entry["files"]
            .as_array()
            .ok_or("Missing marketplace files")?
        {
            claims.insert(
                f["path"]
                    .as_str()
                    .ok_or("Invalid marketplace path")?
                    .replace('\\', "/")
                    .to_lowercase(),
            );
        }
    }
    Ok(claims)
}

pub(crate) fn tequila_vise_target(root: &Path) -> Result<()> {
    if !tequila(root) || !root.is_absolute() {
        return Err("Select a verified Tequila runner folder.".into());
    }
    let claims = marketplace(root)?;
    for rel in [
        "vise_core.dll",
        "xinput1_4.dll",
        "ViceHook.dll",
        "vise.ini",
        "vise-bundle.json",
        ".vise-install-manifest.json",
        "plugins/vise-luau.asi",
        "plugins/vise-mnk.asi",
        "plugins/vise-vfs.asi",
        "plugins/vise-textures.asi",
    ] {
        if claims.contains(&rel.to_lowercase()) {
            return Err(format!(
                "Another installation manages {rel}. Review ownership before installing."
            ));
        }
        if checked(root, rel)? && !plain(&root.join(rel)) {
            return Err(format!("Invalid VISE file: {rel}"));
        }
    }
    for dir in ["profiles", "scripts", "plugins", "mods", "licenses", "docs"] {
        checked(root, dir)?;
    }
    Ok(())
}
fn checked(root: &Path, rel: &str) -> Result<bool> {
    if !safe_relative(rel) {
        return Err("Invalid relative destination".into());
    }
    let mut p = root.to_owned();
    for part in rel.split('/') {
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) if linked(&m) => return Err(format!("Linked path: {rel}")),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(err(e)),
        }
    }
    Ok(true)
}
fn checks(root: &Path, m: &Mod, remove: bool) -> Result<()> {
    layout(root, m, remove, None)
}
fn layout(root: &Path, m: &Mod, remove: bool, replacing: Option<&Files>) -> Result<()> {
    if m.files.is_empty()
        || !m.manifest.analysis.installers.is_empty()
        || m.manifest.analysis.external_only
    {
        return Err("Publisher setup or empty package. Use the original installer.".into());
    }
    let teq = tequila(root);
    let claims = if teq {
        marketplace(root)?
    } else {
        BTreeSet::new()
    };
    if teq && !remove && std::env::var_os("LARP_MODS_DIR").is_some_and(|x| !x.is_empty()) {
        return Err("Custom Tequila mod root configured. Review the configured path.".into());
    }
    for (k, h) in &m.files {
        let rel = analysis::location(k);
        let name = rel.rsplit('/').next().unwrap();
        let lower = name.to_lowercase();
        if !safe_relative(&rel)
            || !safe_relative(k.strip_prefix(':').unwrap_or(k))
            || rel.split('/').any(|s| {
                s.starts_with('.') || matches!(s.to_lowercase().as_str(), "removed" | "disabled")
            })
            || matches!(
                lower.as_str(),
                "load-order.txt"
                    | "all-off.txt"
                    | "vicehook.dll"
                    | "vise_core.dll"
                    | "xinput1_4.dll"
                    | "dxgi.dll"
                    | "dinput8.dll"
                    | "winmm.dll"
                    | "version.dll"
                    | "dsound.dll"
                    | "scripthookvi.dll"
            )
            || lower.starts_with("vise-")
            || lower.ends_with(".disabled")
        {
            return Err(format!("Reserved file or framework: {rel}"));
        }
        if claims.contains(&rel.to_lowercase()) {
            return Err(format!("Tequila owns {rel}"));
        }
        if teq {
            if rel.starts_with("mods/") && !(native_file(k) || config(k) && !k.contains('/')) {
                return Err(format!("Review unsupported native layout: {rel}"));
            }
            if !remove
                && (k.starts_with(':') || m.manifest.analysis.requires_vise)
                && !plain(&root.join("vise_core.dll"))
            {
                return Err("Install VISE in Frameworks for Tequila, then refresh.".into());
            }
            if !remove && k.starts_with(":scripts/") && !plain(&root.join("plugins/vise-luau.asi"))
            {
                return Err("Check the Luau plugin in Frameworks first.".into());
            }
            for dir in [
                "mods/disabled",
                "mods/removed",
                "plugins/.disabled",
                "scripts/.disabled",
                "native/mods",
                "native/plugins",
                "native/scripts",
            ] {
                if checked(root, &format!("{dir}/{name}"))? {
                    return Err(format!("Existing Tequila file: {dir}/{name}"));
                }
            }
        }
        if remove {
            if read(root, k)?.as_deref().map(digest).as_ref() != Some(h) {
                return Err(format!("Changed or missing: {rel}. Review manually."));
            }
        } else {
            let owned = replacing.is_some_and(|f| f.contains_key(k));
            if (!owned && checked(root, &rel)?) || checked(root, &format!("{rel}.disabled"))? {
                return Err(format!("Already present: {rel}"));
            }
            if lower.ends_with(".asi") || lower.ends_with(".dll") {
                for dir in ["mods", "plugins"] {
                    if owned && rel == format!("{dir}/{name}") {
                        continue;
                    }
                    if checked(root, &format!("{dir}/{name}"))? {
                        return Err(format!("Already present in {dir}: {name}"));
                    }
                }
            }
        }
    }
    Ok(())
}
fn status(root: &Path, m: &Mod) -> String {
    if m.disabled {
        return "Disabled".into();
    }
    if m.files
        .iter()
        .all(|(k, h)| read(root, k).is_ok_and(|v| v.as_deref().map(digest).as_ref() == Some(h)))
    {
        return "Installed".into();
    }
    "Review files".into()
}
fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS managed(root TEXT PRIMARY KEY,state TEXT);
    CREATE TABLE IF NOT EXISTS content(hash TEXT PRIMARY KEY,data BLOB);
    CREATE TABLE IF NOT EXISTS recovery(root TEXT PRIMARY KEY,changes TEXT);",
    )
    .map_err(err)
}
pub(in crate::install) fn direct(
    db: &Connection,
    root: &Path,
    library: &Path,
    receipt: &Receipt,
    manifest: &vault::Manifest,
    pack: Option<&Package>,
) -> Result<()> {
    if !tequila(root) || library.starts_with(root) || root.starts_with(library) {
        return Err("Choose a separate portable Tequila installation and ModVI library.".into());
    }
    init(db)?;
    let mut lib = state(db, root)?;
    let before = deployed(&lib.mods);
    let name = receipt
        .source
        .split(" · ")
        .next()
        .unwrap_or("Mod")
        .rsplit('/')
        .next()
        .unwrap_or("Mod");
    let m = Mod {
        name: name.to_owned(),
        source: receipt.source.clone(),
        manifest: manifest.clone(),
        files: receipt
            .files
            .iter()
            .cloned()
            .zip(receipt.hashes.iter().cloned())
            .collect(),
        ..Default::default()
    };
    if lib.mods.values().any(|other| group(other) == group(&m)) {
        return Err("Already installed on Tequila. Review the existing package in Library.".into());
    }
    if m.files.len() != receipt.files.len() {
        return Err("Duplicate destinations.".into());
    }
    for key in m.files.keys() {
        analysis::validate_key(key)?;
    }
    reserve_check(db, root, &receipt.files)?;
    checks(root, &m, false)?;
    let Some(pack) = pack else { return Ok(()) };
    if pack.data.len() != m.files.len()
        || !pack.preview.kept.is_empty()
        || !pack.preview.shared.is_empty()
    {
        return Err("Existing files cannot be adopted or replaced on Tequila.".into());
    }
    for (k, b) in &pack.data {
        if m.files.get(k) != Some(&store(db, b)?) {
            return Err("Package changed. Inspect again.".into());
        }
    }
    vault::save(library, &receipt.source, manifest, &pack.original)?;
    lib.mods
        .insert(format!("shared-{}", digest(group(&m).as_bytes())), m);
    lib.activity.insert(0,json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs(),"text":format!("Installed on Tequila · {name}")}));
    deploy(
        db,
        root,
        &root.to_string_lossy(),
        before,
        deployed(&lib.mods),
        &lib,
    )
}
pub(super) fn work(library: &Path, paths: Vec<PathBuf>, action: &str, arg: Value) -> Result<Value> {
    let _lock = LOCK.lock().map_err(err)?;
    let db = open_db(library)?;
    init(&db)?;
    if action == "list" {
        let mut rows = vec![];
        let mut errors = vec![];
        for p in &paths {
            let result = (|| -> Result<()> {
                let root = p.canonicalize().map_err(err)?;
                crate::runners::inspect(p.clone())?;
                let lib = state(&db, &root)?;
                let pending: bool = db
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM recovery WHERE root=?1)",
                        [root.to_string_lossy()],
                        |r| r.get(0),
                    )
                    .map_err(err)?;
                if pending {
                    errors.push(json!({"path":p,"recovery":true,"message":"Interrupted change. Recover before continuing."}))
                }
                for (id, m) in lib.mods {
                    rows.push(json!({"path":p,"id":id,"group":group(&m),"name":m.name,"version":version(&m),"status":status(&root,&m),"source":m.source,"files":m.files.keys().map(|k|analysis::location(k)).collect::<Vec<_>>(),"copy":id.starts_with("shared-")}))
                }
                Ok(())
            })();
            if let Err(message) = result {
                errors.push(json!({"path":p,"message":message}))
            }
        }
        let mut matches = vec![];
        for p in &paths {
            if crate::runners::inspect(p.clone()).is_err() {
                continue;
            }
            for row in &rows {
                if rows
                    .iter()
                    .any(|x| x["path"] == json!(p) && x["group"] == row["group"])
                {
                    continue;
                }
                if row["files"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|f| {
                        let name = f.rsplit('/').next().unwrap();
                        let ext = name.rsplit('.').next().unwrap().to_lowercase();
                        matches!(ext.as_str(), "asi" | "dll" | "lua" | "luau")
                            && [
                                f.to_owned(),
                                format!("mods/{name}"),
                                format!("plugins/{name}"),
                                format!("mods/disabled/{name}"),
                                format!("plugins/.disabled/{name}"),
                                format!("mods/{name}.disabled"),
                            ]
                            .iter()
                            .any(|s| checked(p, s).unwrap_or(false))
                    })
                {
                    matches.push(json!({"path":p,"group":row["group"]}))
                }
            }
        }
        return Ok(json!({"rows":rows,"errors":errors,"matches":matches}));
    }
    let path = PathBuf::from(arg["target"].as_str().ok_or("Select a target")?);
    if !paths.contains(&path) || !(crate::runner_name(&path).is_some() || tequila(&path)) {
        return Err("Unsupported target".into());
    }
    let root = path.canonicalize().map_err(err)?;
    let key = root.to_string_lossy();
    let mut lib = state(&db, &root)?;
    if matches!(action, "details" | "document") {
        let id = arg["id"].as_str().ok_or("Select a package")?;
        let m = lib.mods.get(id).ok_or("Package no longer available")?;
        if action == "document" {
            return Ok(json!(vault::document(
                library,
                &m.manifest,
                arg["file"].as_str().ok_or("Missing document")?
            )?));
        }
        return Ok(json!({
            "manifest":m.manifest,"profile":lib.profile,"compatibility":m.compatibility,
            "history":m.history.iter().map(|v|&v.source).collect::<Vec<_>>(),
            "builds":m.builds.iter().map(|v|&v.source).collect::<Vec<_>>(),
            "personal":m.official.is_some(),"fork":m.fork.as_ref().map(|v|&v.source),
            "pin":m.pin,"beta":m.beta,"next":m.next.as_ref().map(|v|&v.source)
        }));
    }
    let before = deployed(&lib.mods);
    if action != "recover"
        && db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM installs WHERE runner=?1 AND (complete=0 OR id>?2))",
                params![&key, lib.seen],
                |r| r.get::<_, bool>(0),
            )
            .map_err(err)?
    {
        return Err("Open the destination's own Library and resolve pending installations before transferring.".into());
    }
    if action == "recover" {
        let raw: String = db
            .query_row("SELECT changes FROM recovery WHERE root=?1", [&key], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let changes: Vec<Change> = serde_json::from_str(&raw).map_err(err)?;
        apply_changes(&db, &root, &changes, true)?;
        db.execute("DELETE FROM recovery WHERE root=?1", [&key])
            .map_err(err)?;
        return Ok(Value::Null);
    }
    if matches!(
        action,
        "buildList" | "buildOpen" | "buildLink" | "buildPreview" | "buildApply"
    ) {
        reserve_check(&db, &root, &[])?;
        return builds::work_build(&db, library, &root, lib, action, arg);
    }
    let from = PathBuf::from(arg["from"].as_str().ok_or("Select a source")?);
    if !(crate::runner_name(&from).is_some() || tequila(&from)) || !paths.contains(&from) {
        return Err("Source not registered".into());
    }
    let source = from.canonicalize().map_err(err)?;
    reserve_check(&db, &source, &[])?;
    let id = arg["id"].as_str().ok_or("Choose a mod")?;
    let mut m = state(&db, &source)?
        .mods
        .remove(id)
        .ok_or("Rescan the source library.")?;
    let remove = arg["remove"] == true;
    if !remove
        && m.files.iter().any(|(k, h)| {
            placed(&m, k).is_some_and(|p| {
                read(&source, &p).map_or(true, |v| v.as_deref().map(digest).as_ref() != Some(h))
            })
        })
    {
        return Err("Source files changed. Review them on the source runner first.".into());
    }
    let files = m.files.keys().cloned().collect::<Vec<_>>();
    if remove {
        if source != root || !id.starts_with("shared-") {
            return Err("Only ModVI copies can be removed here".into());
        }
        reserve_check(&db, &root, &[])?;
        lib.mods.remove(id);
    } else {
        if source.starts_with(&root)
            || root.starts_with(&source)
            || library.canonicalize().map_err(err)?.starts_with(&root)
        {
            return Err("Choose separate source, target and library folders.".into());
        }
        if m.compatibility == "Incompatible" || m.next.is_some() {
            return Err("Resolve staged updates or compatibility flags first.".into());
        }
        if lib.mods.values().any(|other| group(other) == group(&m)) {
            return Err("Already registered on this runner.".into());
        }
        reserve_check(&db, &root, &files)?;
        for h in m.files.values() {
            blob(&db, h)?;
        }
        if let Some(v) = &m.official {
            for hash in v.files.values() {
                blob(&db, hash)?;
            }
        }
        m.disabled = false;
        m.native = false;
        m.parked.clear();
        m.compatibility.clear();
        m.history.clear();
        m.previous_settings.clear();
        m.builds.clear();
        m.dev.clear();
        m.sidecars.clear();
        m.fork = None;
        let new_id = format!("shared-{}", digest(group(&m).as_bytes()));
        lib.mods.insert(new_id, m.clone());
    }
    checks(&root, &m, remove)?;
    let token = digest(&serde_json::to_vec(&(&key, &source, id, remove, &m)).map_err(err)?);
    if action == "preview" {
        return Ok(
            json!({"token":token,"name":m.name,"version":version(&m),"source":m.source,"files":files.iter().map(|k|analysis::location(k)).collect::<Vec<_>>()}),
        );
    }
    if action != "apply" || arg["token"] != token {
        return Err("Plan changed. Review again.".into());
    }
    lib.activity.insert(0,json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs(),"text":format!("{} · {}",if remove{"Removed copy"}else{"Installed from library"},m.name)}));
    deploy(&db, &root, &key, before, deployed(&lib.mods), &lib)?;
    Ok(Value::Null)
}
#[tauri::command]
pub async fn shared_library(
    library: PathBuf,
    paths: Vec<PathBuf>,
    action: String,
    arg: Value,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || work(&library, paths, &action, arg))
        .await
        .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_vise_target() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::write(root.join("tequila.exe"), []).unwrap();
        assert!(tequila_vise_target(root).is_err());
        fs::write(root.join("tequila-portable.txt"), []).unwrap();
        tequila_vise_target(root).unwrap();
        assert!(crate::runner_name(root).is_none());
        fs::write(
            root.join("marketplace-installed.json"),
            json!({"version":1,"mods":[{"files":[{"path":"plugins/VISE-Luau.asi"}]}]}).to_string(),
        )
        .unwrap();
        assert!(tequila_vise_target(root).is_err());
    }
    #[test]
    fn direct_tequila_install() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path().join("Tequila");
        let l = tmp.path().join("Library");
        for d in [&r, &l] {
            fs::create_dir(d).unwrap()
        }
        for name in [
            "tequila.exe",
            "tequila-launcher.exe",
            "tequila-portable.txt",
        ] {
            fs::write(r.join(name), []).unwrap()
        }
        database(&l).unwrap();
        let pending = Pending::default();
        let preview = |name: &str| {
            prepare(
                &pending,
                r.clone(),
                l.clone(),
                "Example.zip".into(),
                vec![(name.to_string(), vec![1, 2, 3])],
            )
            .unwrap()
        };
        let commit = || apply(pending.0.lock().unwrap().take().unwrap());
        assert!(preview("Orbit.luau").conflict.unwrap().contains("VISE"));
        assert!(commit().is_err());
        assert!(preview("test.dll").conflict.is_none());
        assert!(!r.join("mods").exists());
        fs::create_dir(r.join("mods")).unwrap();
        fs::write(r.join("mods/test.dll"), b"external").unwrap();
        assert!(commit().is_err());
        assert_eq!(fs::read(r.join("mods/test.dll")).unwrap(), b"external");
        fs::remove_file(r.join("mods/test.dll")).unwrap();
        assert!(preview("test.dll").conflict.is_none());
        commit().unwrap();
        assert_eq!(fs::read(r.join("mods/test.dll")).unwrap(), [1, 2, 3]);
        let list = work(&l, vec![r.clone()], "list", Value::Null).unwrap();
        assert_eq!(list["rows"][0]["status"], "Installed");
        let arg = json!({"target":r,"id":list["rows"][0]["id"],"file":"../bad"});
        assert!(work(&l, vec![r.clone()], "details", arg.clone()).unwrap()["manifest"].is_object());
        assert!(work(&l, vec![], "details", arg.clone()).is_err());
        assert!(work(&l, vec![r.clone()], "document", arg).is_err());
        assert!(preview("test.dll").conflict.is_some());
        assert!(!r.join("marketplace-installed.json").exists());
    }
    #[test]
    fn tequila_loader_requirements() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        for name in [
            "tequila.exe",
            "tequila-portable.txt",
            "tequila-launcher.exe",
        ] {
            fs::write(root.join(name), []).unwrap()
        }
        let mut m = Mod::default();
        m.files.insert(":plugins/input.asi".into(), "h".into());
        assert!(checks(root, &m, false).unwrap_err().contains("VISE"));
        fs::write(root.join("vise_core.dll"), []).unwrap();
        m.files.insert(":scripts/example.luau".into(), "s".into());
        assert!(checks(root, &m, false).unwrap_err().contains("Luau"));
        fs::create_dir(root.join("plugins")).unwrap();
        fs::write(root.join("plugins/vise-luau.asi"), []).unwrap();
        checks(root, &m, false).unwrap();
        m.files.insert("xinput1_4.dll".into(), "f".into());
        assert!(checks(root, &m, false).is_err());
    }
    #[test]
    fn independent_builds() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("vodka");
        let b = temp.path().join("portable");
        let lib = temp.path().join("lib");
        let out = temp.path().join("out");
        fs::create_dir(&lib).unwrap();
        for dir in [&a, &b, &out] {
            fs::create_dir_all(dir.join("plugins")).unwrap();
        }
        fs::write(a.join("vodka.exe"), []).unwrap();
        for f in [
            "tequila.exe",
            "tequila-portable.txt",
            "tequila-launcher.exe",
            "vise_core.dll",
        ] {
            fs::write(b.join(f), []).unwrap()
        }
        let bytes = |env: &str| {
            std::env::var_os(env)
                .map(|p| fs::read(p).unwrap())
                .unwrap_or_else(|| env.as_bytes().to_vec())
        };
        let original = bytes("MODVI_TEST_ORIGINAL_ASI");
        let custom = bytes("MODVI_TEST_PERSONAL_ASI");
        assert_ne!(original, custom);
        let file = "plugins/demo.asi";
        fs::write(out.join(file), &custom).unwrap();
        let db = database(&lib).unwrap();
        let call = |action, arg| work(&lib, vec![a.clone(), b.clone()], action, arg);
        call("list", Value::Null).unwrap();
        let mut state = Library::default();
        let source = "https://github.com/demo/test · 1.0 · demo.zip";
        let (manifest, data) = vault::plan(
            source,
            &vec![(file.to_owned(), original.clone())],
            "",
            "",
            &[],
            &[],
        )
        .unwrap();
        let mut m = Mod {
            name: "Demo".into(),
            source: source.into(),
            manifest,
            ..Default::default()
        };
        for (k, v) in data {
            m.files.insert(k, store(&db, &v).unwrap());
        }
        fs::write(a.join(file), &original).unwrap();
        state.mods.insert("test".into(), m);
        db.execute(
            "INSERT INTO managed VALUES(?1,?2)",
            params![
                a.canonicalize().unwrap().to_string_lossy(),
                serde_json::to_string(&state).unwrap()
            ],
        )
        .unwrap();
        let mut transfer = json!({"target":b,"from":a,"id":"test"});
        transfer["token"] = call("preview", transfer.clone()).unwrap()["token"].clone();
        call("apply", transfer).unwrap();
        let row = call("list", Value::Null).unwrap()["rows"][1].clone();
        let mut req = json!({"target":b,"id":row["id"],"settings":true});
        call("buildLink", json!({"target":a,"id":"test","path":out})).unwrap();
        let fork = call("buildList", req.clone()).unwrap()["options"][0].clone();
        assert!(fork.as_str().unwrap().starts_with("Personal"));
        req["choice"] = fork.clone();
        let ini = b.join("plugins/demo.ini");
        fs::write(&ini, b"original").unwrap();
        let switch = |r: &mut Value| {
            r["token"] = call("buildPreview", r.clone()).unwrap()["token"].clone();
            call("buildApply", r.clone()).unwrap();
        };
        req["token"] = call("buildPreview", req.clone()).unwrap()["token"].clone();
        fs::write(&ini, b"edited").unwrap();
        assert!(call("buildApply", req.clone()).is_err());
        fs::create_dir_all(b.join("mods")).unwrap();
        fs::write(b.join("mods/demo.asi"), []).unwrap();
        assert!(call("buildPreview", req.clone()).is_err());
        fs::remove_file(b.join("mods/demo.asi")).unwrap();
        assert_eq!(fs::read(b.join(file)).unwrap(), original);
        switch(&mut req);
        assert_eq!(fs::read(a.join(file)).unwrap(), original);
        assert_eq!(fs::read(b.join(file)).unwrap(), custom);
        assert_eq!(
            call("list", Value::Null).unwrap()["rows"][1]["group"],
            row["group"]
        );
        fs::write(&ini, b"custom").unwrap();
        req["choice"] = json!(source);
        switch(&mut req);
        assert_eq!(fs::read(b.join(file)).unwrap(), original);
        assert_eq!(fs::read(&ini).unwrap(), b"edited");
        req["choice"] = fork;
        switch(&mut req);
        assert_eq!(fs::read(&ini).unwrap(), b"custom");
        fs::write(out.join(file), b"revision").unwrap();
        call("buildLink", json!({"target":b,"id":row["id"],"path":out})).unwrap();
        let mut r = json!({"target":a,"id":"test"});
        r["choice"] = call("buildList", r.clone()).unwrap()["options"][0].clone();
        switch(&mut r);
        assert_eq!(fs::read(a.join(file)).unwrap(), b"revision");
        assert_eq!(fs::read(b.join(file)).unwrap(), custom);

        let c = temp.path().join("third");
        fs::create_dir(&c).unwrap();
        fs::write(c.join("vodka.exe"), []).unwrap();
        let copy = |action, arg| work(&lib, vec![a.clone(), c.clone()], action, arg);
        let mut transfer = json!({"target":c,"from":a,"id":"test"});
        transfer["token"] = copy("preview", transfer.clone()).unwrap()["token"].clone();
        copy("apply", transfer).unwrap();
        let id = copy("list", Value::Null).unwrap()["rows"][1]["id"].clone();
        let mut restore = json!({"target":c,"id":id,"choice":source});
        restore["token"] = copy("buildPreview", restore.clone()).unwrap()["token"].clone();
        copy("buildApply", restore).unwrap();
        assert_eq!(fs::read(c.join(file)).unwrap(), original);
        assert_eq!(fs::read(a.join(file)).unwrap(), b"revision");
    }
    #[test]
    fn transfer_roundtrip() {
        let temp = tempfile::tempdir().unwrap();
        let (a, b, c, lib) = (
            temp.path().join("source"),
            temp.path().join("tequila"),
            temp.path().join("other"),
            temp.path().join("library"),
        );
        for p in [&a, &b, &c, &lib] {
            fs::create_dir(p).unwrap()
        }
        for f in [
            "tequila.exe",
            "tequila-launcher.exe",
            "tequila-portable.txt",
        ] {
            fs::write(b.join(f), []).unwrap()
        }
        for p in [&a, &c] {
            fs::write(p.join("vodka.exe"), []).unwrap()
        }
        let db = database(&lib).unwrap();
        let paths = vec![a.clone(), b.clone(), c.clone()];
        let call = |action, arg| work(&lib, paths.clone(), action, arg);
        call("list", Value::Null).unwrap();
        let mut source = Library::default();
        let mut m = Mod {
            name: "Example".into(),
            source: "https://github.com/example/demo · v1.0 · demo.zip".into(),
            ..Default::default()
        };
        for f in ["demo.asi", "demo.ini"] {
            m.files.insert(f.into(), store(&db, f.as_bytes()).unwrap());
            put(&a, f, f.as_bytes()).unwrap();
        }
        source.mods.insert("id".into(), m);
        db.execute(
            "INSERT INTO managed VALUES(?1,?2)",
            params![
                a.canonicalize().unwrap().to_string_lossy(),
                serde_json::to_string(&source).unwrap()
            ],
        )
        .unwrap();
        let mut arg = json!({"from":a,"id":"id","target":b});
        let p = call("preview", arg.clone()).unwrap();
        assert!(!b.join("mods").exists());
        assert!(call("apply", arg.clone()).is_err());
        arg["token"] = p["token"].clone();
        fs::write(
            b.join("marketplace-installed.json"),
            br#"{"version":1,"mods":[{"files":[{"path":"mods/Demo.asi"}]}]}"#,
        )
        .unwrap();
        assert!(call("apply", arg.clone()).is_err());
        fs::remove_file(b.join("marketplace-installed.json")).unwrap();
        fs::create_dir_all(b.join("mods/disabled")).unwrap();
        fs::write(b.join("mods/disabled/demo.asi"), b"owned").unwrap();
        assert!(call("apply", arg.clone()).is_err());
        fs::remove_file(b.join("mods/disabled/demo.asi")).unwrap();
        call("apply", arg.clone()).unwrap();
        assert!(call("apply", arg.clone()).is_err());
        arg["target"] = json!(c);
        arg["token"] = call("preview", arg.clone()).unwrap()["token"].clone();
        call("apply", arg).unwrap();
        let result = call("list", Value::Null).unwrap();
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .all(|r| r["group"] == rows[0]["group"] && r["status"] == "Installed")
        );
        let mut remove = json!({"id":rows[1]["id"],"target":b,"from":b,"remove":true});
        remove["token"] = call("preview", remove.clone()).unwrap()["token"].clone();
        fs::write(b.join("mods/demo.ini"), b"edited").unwrap();
        assert!(call("apply", remove.clone()).is_err());
        fs::write(b.join("mods/demo.ini"), b"demo.ini").unwrap();
        call("apply", remove).unwrap();
        assert!(!b.join("mods/demo.asi").exists());
        for root in [a, c] {
            assert_eq!(fs::read(root.join("mods/demo.asi")).unwrap(), b"demo.asi")
        }
    }
}
