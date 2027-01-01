use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub collection: Option<crate::github::collections::Origin>,
    pub analysis: analysis::Analysis,
    pub folder: String,
    pub root: String,
    pub prefix: String,
    pub extras: Vec<String>,
    pub omit: Vec<String>,
    pub items: BTreeMap<String, Item>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub hash: String,
    pub bytes: usize,
    pub kind: String,
    pub destination: Option<String>,
    pub selectable: bool,
}
pub fn category(f: &str) -> &'static str {
    let lower = f.to_ascii_lowercase();
    let mut parts = lower.split('/');
    let first = parts.next().unwrap_or("");
    let name = lower.rsplit('/').next().unwrap_or("");
    let stem = name.split('.').next().unwrap_or("");
    let ext = name.rsplit('.').next().unwrap_or("");
    let text = matches!(ext, "txt" | "md" | "markdown" | "rst" | "html") || !name.contains('.');
    if text
        && (matches!(first, "licenses" | "licences")
            || matches!(
                stem,
                "license" | "licence" | "copying" | "notice" | "copyright"
            )
            || stem.ends_with("-license"))
    {
        return "License";
    }
    if text
        && (matches!(first, "docs" | "documentation" | "credits")
            || matches!(
                stem,
                "readme"
                    | "changelog"
                    | "changes"
                    | "credits"
                    | "authors"
                    | "install"
                    | "installation"
                    | "requirements"
                    | "dependencies"
                    | "contributing"
                    | "history"
            ))
    {
        return "Documentation";
    }
    if matches!(
        ext,
        "cpp" | "c" | "cc" | "hpp" | "h" | "rs" | "cs" | "sln" | "vcxproj" | "pdb" | "obj.debug"
    ) || first == ".git"
    {
        return "Source";
    }
    if matches!(ext, "dll" | "asi" | "lua" | "luau") {
        return "Plugin";
    }
    if manage::config(f) {
        return "Settings";
    }
    if matches!(
        ext,
        "png"
            | "jpg"
            | "jpeg"
            | "dds"
            | "webp"
            | "dat"
            | "bin"
            | "wav"
            | "ogg"
            | "ytd"
            | "ydr"
            | "rpf"
            | "lua"
            | "luau"
    ) {
        return "Asset";
    }
    "Review"
}
pub fn archived(f: &str) -> bool {
    matches!(category(f), "Documentation" | "License" | "Source")
}
fn slug(value: &str) -> String {
    value
        .chars()
        .take(48)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

pub(super) fn personal_root(base: &Manifest, id: &str) -> String {
    let mut parts = base.folder.split('/');
    if let (Some("packages"), Some(family), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
        && family.starts_with("mod-")
        && !family.contains('\\')
        && version.starts_with("v-")
    {
        return format!("packages/{family}/personal");
    }
    format!(
        "packages/mod-local-{}/personal",
        &digest(id.as_bytes())[..20]
    )
}
pub(super) fn personal_folder(base: &Manifest, id: &str, label: &str, fingerprint: &str) -> String {
    format!(
        "{}/build-{}-{}",
        personal_root(base, id),
        slug(label),
        &fingerprint[..20]
    )
}
pub(super) fn builds_dir(library: &Path, base: &Manifest, id: &str) -> Result<PathBuf> {
    path(library, &personal_root(base, id), false)
}
pub fn plan(
    source: &str,
    files: &Payload,
    root: &str,
    prefix: &str,
    extras: &[String],
    omit: &[String],
) -> Result<(Manifest, Payload)> {
    let root = root.trim().trim_matches('/');
    let prefix = prefix.trim().trim_matches('/');
    if !root.is_empty() {
        package_path(root)?
    }
    if !prefix.is_empty() {
        valid(prefix)?
    }
    let mut seen = HashSet::new();
    for (f, _) in files {
        package_path(f)?;
        if !seen.insert(f.to_lowercase()) {
            return Err(format!("Duplicate package path: {f}"));
        }
    }
    let sub = if root.is_empty() {
        String::new()
    } else {
        format!("{root}/")
    };
    let chosen = extras::recipe(files.clone(), root)?;
    let (mut analysis, routes) = routes::inspect(&chosen, source)?;
    if routes.is_some() && !prefix.is_empty() {
        return Err("Set destinations in modvi.toml for a routed package.".into());
    }
    let (native_root, normalized) = if routes.is_some() {
        (String::new(), chosen)
    } else if analysis.external_only {
        (String::new(), vec![])
    } else {
        match analysis::mapped(chosen, &analysis) {
            Ok(plan) => plan,
            Err(e) if !analysis.installers.is_empty() => {
                analysis.external_only = true;
                analysis.method = "Installer".into();
                analysis.reason = format!("Manual deployment unavailable. {e}");
                (String::new(), vec![])
            }
            Err(e) => return Err(e),
        }
    };
    let mut manifest = Manifest {
        analysis,
        root: root.into(),
        prefix: prefix.into(),
        extras: extras.to_vec(),
        omit: omit.to_vec(),
        ..Default::default()
    };
    for (p, b) in files {
        manifest.items.insert(
            p.clone(),
            Item {
                hash: digest(b),
                bytes: b.len(),
                kind: category(p).into(),
                destination: None,
                selectable: false,
            },
        );
    }
    let mut data = vec![];
    let mut destinations = HashSet::new();
    for (rel, b) in normalized {
        let original = format!("{sub}{native_root}{rel}");
        let item = manifest
            .items
            .get_mut(&original)
            .ok_or("Unknown source mapping")?;
        item.kind = if analysis::script_file(&rel) {
            "Script"
        } else if rel
            .rsplit('/')
            .next()
            .unwrap()
            .eq_ignore_ascii_case("modvi.toml")
        {
            "Manifest"
        } else {
            category(&rel)
        }
        .into();
        if let Some(map) = &routes {
            let Some(key) = map.get(&rel) else { continue };
            item.selectable = true;
            if omit.contains(&original) {
                continue;
            }
            if !destinations.insert(key.to_lowercase()) {
                return Err(format!(
                    "Duplicate destination: {}",
                    analysis::location(key)
                ));
            }
            item.destination = Some(key.clone());
            data.push((key.clone(), b));
            continue;
        }
        if manifest.analysis.script && archived(&rel) {
            continue;
        }
        item.selectable = true;
        if (!manifest.analysis.plugin && archived(&rel) && !extras.contains(&original))
            || omit.contains(&original)
        {
            continue;
        }
        let f = if prefix.is_empty() {
            rel
        } else {
            format!("{prefix}/{rel}")
        };
        valid(&f)?;
        let f = if manifest.analysis.script {
            format!(":scripts/{f}")
        } else if manifest.analysis.plugin {
            format!("{}{}", analysis::PLUGINS, f)
        } else {
            f
        };
        item.destination = Some(f.clone());
        data.push((f, b));
    }
    if routes.is_some() {
        manifest.analysis.directories = data
            .iter()
            .map(|(k, _)| analysis::location(k).split('/').next().unwrap().to_owned())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        manifest.analysis.method = format!("Managed {}", manifest.analysis.directories.join(" + "));
        manifest.analysis.script = data
            .iter()
            .any(|(k, _)| k.starts_with(":scripts/") && analysis::script_file(k));
        manifest.analysis.plugin = data.iter().any(|(k, _)| k.starts_with(":plugins/"));
    }
    if manifest.analysis.script && !data.iter().any(|(f, _)| analysis::script_file(f)) {
        return Err("Select at least one Lua or Luau script.".into());
    }
    if !manifest.analysis.external_only && !data.iter().any(|(f, _)| category(f) == "Plugin") {
        return Err("At least one plugin must be selected.".into());
    }
    let repo = source
        .split(" · ")
        .next()
        .unwrap_or("mod")
        .trim_end_matches('/');
    let name = slug(repo.rsplit('/').next().unwrap_or("mod"));
    let ver = slug(
        source
            .split(" · ")
            .nth(1)
            .unwrap_or(if manifest.analysis.version.is_empty() {
                "local"
            } else {
                &manifest.analysis.version
            }),
    );
    manifest.analysis.loose_asi = loose_asi(&manifest).unwrap_or_default().to_owned();
    let signature = digest(&serde_json::to_vec(&(source, &manifest)).map_err(err)?);
    manifest.folder = format!(
        "packages/mod-{name}-{}/v-{ver}-{}",
        &digest(repo.as_bytes())[..10],
        &signature[..20]
    );
    Ok((manifest, data))
}
fn path(base: &Path, rel: &str, create: bool) -> Result<PathBuf> {
    let mut out = base.to_owned();
    for part in rel.split('/') {
        valid(part)?;
        out.push(part);
        if create && !out.try_exists().map_err(err)? {
            fs::create_dir(&out).map_err(err)?
        }
        let meta = fs::symlink_metadata(&out).map_err(err)?;
        if linked(&meta) || !meta.is_dir() {
            return Err("Library package path is not a plain directory.".into());
        }
    }
    Ok(out)
}
fn write_once(file: &Path, b: &[u8]) -> Result<()> {
    if file.try_exists().map_err(err)? {
        let meta = fs::symlink_metadata(file).map_err(err)?;
        if linked(&meta)
            || !meta.is_file()
            || meta.len() != b.len() as u64
            || fs::read(file).map_err(err)? != b
        {
            return Err("Library copy changed. Restore it before retrying.".into());
        }
        return Ok(());
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .map_err(err)?;
    f.write_all(b).map_err(err)?;
    f.sync_all().map_err(err)?;
    if fs::read(file).map_err(err)? != b {
        return Err("Package verification failed".into());
    }
    Ok(())
}
pub fn save(library: &Path, source: &str, manifest: &Manifest, files: &Payload) -> Result<()> {
    let dir = path(library, &manifest.folder, true)?;
    let original = path(&dir, "original", true)?;
    for (f, b) in files {
        package_path(f)?;
        if manifest.items.get(f).is_none_or(|x| x.hash != digest(b)) {
            return Err("Package changed since review.".into());
        }
        let parent = match f.rsplit_once('/') {
            Some((sub, _)) => path(&original, sub, true)?,
            None => original.clone(),
        };
        write_once(&parent.join(f.rsplit('/').next().unwrap()), b)?;
    }
    let json = serde_json::to_vec_pretty(&serde_json::json!({"source":source,"manifest":manifest}))
        .map_err(err)?;
    write_once(&dir.join("manifest.json"), &json)
}
pub fn folder(library: &Path, manifest: &Manifest) -> Result<PathBuf> {
    if !manifest.folder.starts_with("packages/") {
        return Err("Organize this mod first.".into());
    }
    path(library, &format!("{}/original", manifest.folder), false)
}
pub fn document(library: &Path, manifest: &Manifest, f: &str) -> Result<String> {
    let item = manifest.items.get(f).ok_or("Unknown file")?;
    if !matches!(item.kind.as_str(), "Documentation" | "License") {
        return Err("Select a package document.".into());
    }
    package_path(f)?;
    let parent = path(library, &format!("{}/original", manifest.folder), false)?;
    let folder = match f.rsplit_once('/') {
        Some((sub, _)) => path(&parent, sub, false)?,
        None => parent,
    };
    let file = folder.join(f.rsplit('/').next().unwrap());
    let meta = fs::symlink_metadata(&file).map_err(err)?;
    if linked(&meta) || !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return Err("Document unavailable or exceeds 2 MiB.".into());
    }
    let b = fs::read(file).map_err(err)?;
    if digest(&b) != item.hash {
        return Err("Document has changed since import.".into());
    }
    Ok(String::from_utf8_lossy(&b).into_owned())
}
// Imports may route one loose ASI and sibling settings as a unit.
// Explicit directories, recipes and publisher layouts remain authoritative.
pub fn loose_asi(m: &Manifest) -> Option<&str> {
    if m.collection.is_some()
        || m.analysis.external_only
        || !m.analysis.installers.is_empty()
        || !m.omit.is_empty()
        || !m.extras.is_empty()
        || m.items.keys().any(|path| {
            matches!(
                path.rsplit('/')
                    .next()
                    .unwrap()
                    .to_ascii_lowercase()
                    .as_str(),
                "modvi.toml" | "modvi-recipe.json"
            )
        })
    {
        return None;
    }
    let (path, item) = m
        .items
        .iter()
        .find(|(p, i)| i.destination.is_some() && p.to_ascii_lowercase().ends_with(".asi"))?;
    let (base, name) = path.rsplit_once('/').unwrap_or(("", path));
    if base.split('/').any(|p| {
        matches!(
            p.to_ascii_lowercase().as_str(),
            "plugins" | "mods" | "scripts"
        )
    }) {
        return None;
    }
    let key = item.destination.as_deref()?;
    let prefix = if key.starts_with(":plugins/") {
        ":plugins/"
    } else {
        ""
    };
    let prefix = if m.prefix.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix}{}/", m.prefix)
    };
    for (p, i) in &m.items {
        let Some(dest) = &i.destination else { continue };
        let (dir, file) = p.rsplit_once('/').unwrap_or(("", p));
        if dir != base
            || dest.strip_prefix(&prefix) != Some(file)
            || (p != path
                && (!manage::config(file)
                    || !file
                        .rsplit_once('.')?
                        .0
                        .eq_ignore_ascii_case(name.rsplit_once('.')?.0)))
        {
            return None;
        }
    }
    Some(key)
}

// Only a self-contained ASI may change loader without a new package layout.
pub fn single_asi(m: &Manifest) -> Option<&str> {
    if m.collection.is_some()
        || m.analysis.external_only
        || !m.analysis.installers.is_empty()
        || !m.prefix.is_empty()
        || m.items.keys().any(|k| {
            matches!(
                k.rsplit('/').next().unwrap().to_ascii_lowercase().as_str(),
                "modvi.toml" | "modvi-recipe.json"
            )
        })
    {
        return None;
    }
    let mut keys = m.items.values().filter_map(|i| i.destination.as_deref());
    let key = keys.next()?;
    let name = key.strip_prefix(":plugins/").unwrap_or(key);
    (keys.next().is_none() && !name.contains('/') && name.to_ascii_lowercase().ends_with(".asi"))
        .then_some(key)
}
pub fn route_asi(m: &mut Manifest, loader: &str) -> Result<String> {
    let key = single_asi(m)
        .ok_or("Choose a standalone ASI without a fixed package layout.")?
        .to_owned();
    let name = key.strip_prefix(":plugins/").unwrap_or(&key);
    let dest = match loader {
        "plugins" => format!(":plugins/{name}"),
        "mods" => name.to_owned(),
        _ => return Err("Choose mods or plugins.".into()),
    };
    analysis::validate_key(&dest)?;
    for item in m.items.values_mut().filter(|i| i.destination.is_some()) {
        item.destination = Some(dest.clone());
    }
    describe_loader(m, loader);
    Ok(dest)
}
fn describe_loader(m: &mut Manifest, loader: &str) {
    m.analysis.loader = loader.into();
    m.analysis.plugin = loader == "plugins";
    m.analysis.requires_vise = m.analysis.plugin;
    m.analysis.directories = vec![loader.into()];
    m.analysis.method = format!("Managed {loader}");
    m.analysis.reason = format!("Selected ASI destination · {loader}/");
}
pub fn apply_loader(m: &mut Manifest, data: &mut Payload, loader: &str) -> Result<()> {
    if loader.is_empty() {
        return Ok(());
    }
    if loose_asi(m).is_none() {
        return Err(
            "Package layout changed. Review the author’s destinations before updating.".into(),
        );
    }
    let prefix = match loader {
        "plugins" => ":plugins/",
        "mods" => "",
        _ => return Err("Choose mods or plugins.".into()),
    };
    for (key, _) in data {
        let dest = format!("{prefix}{}", key.strip_prefix(":plugins/").unwrap_or(key));
        analysis::validate_key(&dest)?;
        let item = m
            .items
            .values_mut()
            .find(|i| i.destination.as_ref() == Some(key))
            .ok_or("Missing ASI mapping")?;
        item.destination = Some(dest.clone());
        *key = dest;
    }
    describe_loader(m, loader);
    m.analysis.loose_asi = loose_asi(m).ok_or("Invalid ASI layout")?.to_owned();
    m.folder.push_str(&format!("-{loader}"));
    Ok(())
}
