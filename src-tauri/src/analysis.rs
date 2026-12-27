use super::*;

pub const PLUGINS: &str = ":plugins/";
pub fn location(key: &str) -> String {
    if let Some(f) = key.strip_prefix(PLUGINS) {
        format!("plugins/{f}")
    } else {
        format!("mods/{key}")
    }
}
pub fn validate_key(key: &str) -> Result<()> {
    valid(key.strip_prefix(PLUGINS).unwrap_or(key))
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
    pub payload: String,
    pub installers: Vec<String>,
    pub requires_vise: bool,
    pub reason: String,
    pub plugin: bool,
    pub external_only: bool,
}

fn is_setup(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    name.ends_with(".exe")
        && (name.starts_with("setup")
            || name.starts_with("install")
            || name.ends_with("installer.exe"))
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
            valid(&r.payload)?;
        }
        a.plugin = match r.destination.as_str() {
            "plugins" => true,
            "mods" => false,
            _ => return Err("Recipe destination must be mods or plugins.".into()),
        };
        if let Some(path) = r.installer {
            valid(&path)?;
            if !path.to_ascii_lowercase().ends_with(".exe")
                || !files.iter().any(|(f, _)| f == &path)
            {
                return Err("Recipe installer is missing or unsupported.".into());
            }
            a.installers = vec![path]
        }
        a.payload = r.payload;
        a.requires_vise = r.requires_vise;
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
        a.external_only = !native && !a.installers.is_empty();
        a.reason = if a.external_only {
            "No supported managed payload found."
        } else {
            "Native mod layout detected."
        }
        .into();
    }
    a.method = if a.external_only {
        "Installer"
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
        if f.eq_ignore_ascii_case("modvi-recipe.json") || a.installers.contains(&f) {
            continue;
        }
        if let Some(rel) = f.strip_prefix(&prefix) {
            valid(rel)?;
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
    if a.plugin {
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
#[tauri::command]
pub async fn stage_setup(
    app: tauri::AppHandle,
    state: tauri::State<'_, Pending>,
    token: u64,
    installer: String,
) -> Result<PathBuf> {
    use tauri::Manager;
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
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    let path =
        tauri::async_runtime::spawn_blocking(move || extract(&base, &pack.original, &installer))
            .await
            .map_err(err)??;
    let explorer = PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows unavailable")?)
        .join("explorer.exe");
    std::process::Command::new(explorer)
        .arg(path.parent().ok_or("Missing parent")?)
        .spawn()
        .map_err(err)?;
    Ok(path)
}

fn extract(base: &Path, files: &Payload, installer: &str) -> Result<PathBuf> {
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
        valid(f)?;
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
    valid(installer)?;
    let path = dir.join(installer);
    if !path.is_file() {
        return Err("Missing installer".into());
    }
    Ok(path)
}
