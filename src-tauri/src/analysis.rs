use super::*;

pub const PLUGINS: &str = ":plugins/";
pub fn location(key: &str) -> String {
    if let Some(f) = key.strip_prefix(":scripts/") {
        format!("scripts/{f}")
    } else if let Some(f) = key.strip_prefix(PLUGINS) {
        format!("plugins/{f}")
    } else {
        format!("mods/{key}")
    }
}
pub fn validate_key(key: &str) -> Result<()> {
    valid(
        key.strip_prefix(PLUGINS)
            .or_else(|| key.strip_prefix(":scripts/"))
            .unwrap_or(key),
    )
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Recipe {
    payload: String,
    destination: String,
    #[serde(default)]
    installer: Option<String>,
    #[serde(default)]
    requires_vise: bool,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Analysis {
    pub method: String,
    pub loader: String,
    pub loose_asi: String,
    pub documents: Vec<String>,
    pub evidence: Vec<serde_json::Value>,
    pub directories: Vec<String>,
    pub version: String,
    pub payload: String,
    pub installers: Vec<String>,
    pub requires_vise: bool,
    pub reason: String,
    pub plugin: bool,
    pub script: bool,
    pub external_only: bool,
}

// Detect distribution support folders before looking for game entry points.
pub(super) fn support_path(path: &str) -> bool {
    path.split('/').any(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "_installer" | "_internal" | "site-packages" | "installer_files" | "setup_files"
        )
    })
}

pub(super) fn assisted_bundle(files: &Payload) -> Result<Option<Analysis>> {
    if !files.iter().any(|(p, _)| support_path(p)) {
        return Ok(None);
    }
    let installers: Vec<_> = files
        .iter()
        .filter(|(p, _)| !support_path(p) && is_setup(p))
        .map(|(p, _)| p.clone())
        .collect();
    if installers.is_empty() {
        return Err("This package contains installer support files but no recognized setup. Choose the mod payload folder or provide a package manifest.".into());
    }
    Ok(Some(Analysis{
        external_only:true,installers,method:"Publisher setup".into(),
        reason:"Bundled installer runtime detected. Use publisher setup to prepare the required files. ModVI keeps installer dependencies out of the game folders.".into(),
        ..Default::default()
    }))
}
pub(super) fn is_setup(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    name.ends_with(".exe")
        && (name.starts_with("setup")
            || name.starts_with("install")
            || name.ends_with("installer.exe"))
}

pub fn script_file(path: &str) -> bool {
    matches!(
        path.rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .as_deref(),
        Some("lua" | "luau")
    )
}

fn script_root(files: &Payload) -> Result<Option<String>> {
    let mut roots = std::collections::BTreeSet::new();
    for (name, _) in files.iter().filter(|(f, _)| script_file(f)) {
        let mut parts = name.split('/').collect::<Vec<_>>();
        parts.pop();
        if let Some(i) = parts.iter().position(|s| s.eq_ignore_ascii_case("scripts")) {
            parts.truncate(i + 1);
        }
        roots.insert(parts.join("/"));
    }
    if roots.len() > 1 {
        return Err(
            "Multiple script locations. Select a single source folder with a layout recipe.".into(),
        );
    }
    Ok(roots.pop_first())
}

pub fn inspect(files: &Payload, source: &str) -> Result<Analysis> {
    let mut a = Analysis::default();
    let mut roots = std::collections::BTreeSet::new();
    let mut native = false;
    let mut declared = None;
    for (f, b) in files {
        if is_setup(f) {
            a.installers.push(f.clone())
        }
        if f.eq_ignore_ascii_case("modvi-recipe.json") {
            if b.len() > 16384 {
                return Err("Recipe exceeds 16 KiB.".into());
            }
            declared = Some(serde_json::from_slice::<Recipe>(b).map_err(err)?)
        }
        let lower = f.to_ascii_lowercase();
        if lower.ends_with(".asi") || lower.ends_with(".dll") {
            if !lower.contains('/') || lower.split('/').any(|c| c == "mods") {
                native = true
            }
            if let Some((dir, _)) = f.rsplit_once('/') {
                if dir
                    .rsplit('/')
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case("plugins"))
                    && lower.ends_with(".asi")
                {
                    roots.insert(dir.to_string());
                }
            }
        }
    }
    if let Some(r) = declared {
        if let Some(v) = r.version {
            if source.split(" · ").nth(1) != Some(&v) {
                return Err("Recipe version does not match this release.".into());
            }
        }
        if !r.payload.is_empty() {
            package_path(&r.payload)?;
        }
        a.script = r.destination == "scripts";
        a.plugin = match r.destination.as_str() {
            "plugins" => true,
            "mods" | "scripts" => false,
            _ => return Err("Recipe destination must be mods, plugins or scripts.".into()),
        };
        if let Some(path) = r.installer {
            package_path(&path)?;
            if !path.to_ascii_lowercase().ends_with(".exe")
                || !files.iter().any(|(f, _)| f == &path)
            {
                return Err("Recipe installer is missing or unsupported.".into());
            }
            a.installers = vec![path]
        }
        a.payload = r.payload;
        a.requires_vise = r.requires_vise || a.script;
        a.reason = "Package recipe · verify its instructions before choosing".into();
    } else if roots.len() == 1 && !native {
        a.payload = roots.pop_first().unwrap();
        a.plugin = true;
        a.requires_vise = true;
        a.reason =
            "ASI plugin layout detected. Check the author’s instructions before copying directly."
                .into();
    } else if !roots.is_empty() {
        return Err(
            "Multiple possible installation roots. Choose a specific payload or provide a recipe."
                .into(),
        );
    } else {
        if !native && let Some(dir) = script_root(files)? {
            a.payload = dir;
            a.script = true;
            a.requires_vise = true;
            a.reason="Script package detected. Check VISE and vise-luau.asi, then review each script before continuing.".into();
        } else {
            a.external_only = !native && !a.installers.is_empty();
            a.reason = if a.external_only {
                "No supported managed payload found."
            } else {
                "Native mod layout detected."
            }
            .into();
        }
    }
    a.method = if a.external_only {
        "Installer"
    } else if a.script {
        "Managed scripts"
    } else if a.plugin {
        "Managed plugins"
    } else {
        "Managed mods"
    }
    .into();
    Ok(a)
}

pub fn mapped(files: Payload, a: &Analysis) -> Result<(String, Payload)> {
    let prefix = if a.payload.is_empty() {
        String::new()
    } else {
        format!("{}/", a.payload)
    };
    let mut selected = vec![];
    for (f, b) in files {
        if support_path(&f)
            || f.eq_ignore_ascii_case("modvi-recipe.json")
            || a.installers.contains(&f)
        {
            continue;
        }
        if let Some(rel) = f.strip_prefix(&prefix) {
            package_path(rel)?;
            if a.script {
                let lower = rel.to_ascii_lowercase();
                let ext = lower.rsplit('.').next().unwrap_or("");
                if !matches!(
                    ext,
                    "lua"
                        | "luau"
                        | "cfg"
                        | "ini"
                        | "json"
                        | "toml"
                        | "png"
                        | "wav"
                        | "ogg"
                        | "txt"
                        | "md"
                        | "rst"
                        | "markdown"
                ) {
                    continue;
                }
                if lower == "test.lua" || lower == "test.luau" || lower.starts_with("tests/") {
                    continue;
                }
            }
            if a.plugin {
                let lower = rel.to_ascii_lowercase();
                let ext = lower.rsplit('.').next().unwrap_or("");
                if matches!(
                    ext,
                    "cmd" | "ps1" | "vbs" | "bat" | "lnk" | "msi" | "com" | "scr" | "sys" | "jar"
                ) || (ext == "exe" && !rel.contains('/'))
                {
                    return Err(format!("Unsupported plugin payload: {rel}"));
                }
            }
            selected.push((rel.to_string(), b));
        }
    }
    if a.plugin || a.script {
        Ok((prefix, selected))
    } else {
        let (inner, files) = normalize(selected)?;
        Ok((format!("{prefix}{inner}"), files))
    }
}

#[test]
fn generic_recipe_and_layout() {
    let files = vec![
        ("Setup Demo.exe".into(), vec![]),
        ("demo/plugins/Example.asi".into(), vec![1]),
        ("demo/plugins/bin/helper.exe".into(), vec![2]),
    ];
    let a = inspect(&files, "demo").unwrap();
    assert!(a.plugin && a.requires_vise);
    assert_eq!(a.installers.len(), 1);
    assert_eq!(mapped(files, &a).unwrap().1.len(), 2);
    let bad = vec![(
        "modvi-recipe.json".into(),
        br#"{"payload":"../bad","destination":"plugins"}"#.to_vec(),
    )];
    assert!(inspect(&bad, "demo").is_err());
    assert!(validate_key(":plugins/../bad").is_err());
}
pub(super) fn extract(base: &Path, files: &Payload, installer: &str) -> Result<PathBuf> {
    fs::create_dir_all(base).map_err(err)?;
    if linked(&fs::symlink_metadata(base).map_err(err)?) {
        return Err("Linked installer folder".into());
    }
    let dir = base.join(format!(
        "setup-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(err)?
            .as_nanos()
    ));
    fs::create_dir(&dir).map_err(err)?;
    let mut seen = HashSet::new();
    for (f, bytes) in files {
        package_path(f)?;
        if !seen.insert(f.to_lowercase()) {
            return Err("Duplicate file".into());
        }
        let file = dir.join(f);
        fs::create_dir_all(file.parent().ok_or("Missing parent")?).map_err(err)?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .map_err(err)?
            .write_all(bytes)
            .map_err(err)?;
        if fs::read(&file).map_err(err)? != *bytes {
            return Err("Extracted file differs from source".into());
        }
    }
    package_path(installer)?;
    let path = dir.join(installer);
    if !path.is_file() {
        return Err("Missing installer".into());
    }
    Ok(path)
}
