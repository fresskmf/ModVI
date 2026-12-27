use super::*;
use serde_json::Value;
use std::{collections::HashSet, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: String,
    pub pack_version: String,
    #[serde(default)]
    pub target_game_build: String,
    #[serde(default)]
    pub requires: Value,
    #[serde(default)]
    pub preserve_paths_never_overwrite: Vec<String>,
    pub mods: Vec<Component>,
    #[serde(skip_deserializing)]
    pub repo: String,
    #[serde(skip_deserializing)]
    pub commit: String,
    #[serde(skip_deserializing)]
    pub missing: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub requires_prompt_hub: bool,
    #[serde(default)]
    pub hotkeys: Vec<String>,
    #[serde(default)]
    pub optional_synergies: Vec<String>,
    #[serde(default)]
    pub upstream: Value,
    pub files: Vec<File>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct File {
    pub pack_rel: String,
    pub install_rel: String,
    pub sha256: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub preserve_if_exists: bool,
}
fn safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && s != "."
        && s != ".."
}
fn parse(data: &[u8], repo: String, commit: String) -> Result<Catalog> {
    let mut cat: Catalog = serde_json::from_slice(data).map_err(err)?;
    if cat.schema != "gta6-mod-pack.v1" || cat.mods.is_empty() || cat.mods.len() > 256 {
        return Err("Unsupported collection format or size.".into());
    }
    if cat
        .requires
        .get("vise_min_version")
        .is_some_and(|v| !v.is_string())
        || cat
            .requires
            .get("vise_required_plugins")
            .is_some_and(|v| !v.is_array())
    {
        return Err("Invalid collection prerequisites.".into());
    }
    let mut ids = HashSet::new();
    for m in &cat.mods {
        if m.upstream.get("repo").is_some_and(|s| !s.is_string())
            || !safe(&m.id)
            || !ids.insert(m.id.to_lowercase())
            || m.name.trim().is_empty()
            || m.version.trim().is_empty()
            || m.files.is_empty()
            || m.files.len() > 512
        {
            return Err("Invalid or duplicate component.".into());
        }
        for f in &m.files {
            if !f.pack_rel.starts_with("pack/")
                || !f.pack_rel.split('/').all(safe)
                || f.sha256.len() != 64
                || !f.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                || f.size_bytes > MAX
            {
                return Err(format!("Invalid file record in {}", m.name));
            }
        }
    }
    cat.repo = repo;
    cat.commit = commit;
    Ok(cat)
}
fn repository(link: &str) -> Result<String> {
    let url = endpoint(link)?;
    Ok(url
        .strip_prefix("https://api.github.com/repos/")
        .and_then(|s| s.strip_suffix("/releases/latest"))
        .ok_or("Use the root repository URL.")?
        .to_string())
}
pub fn raw(repo: &str, commit: &str, path: &str) -> String {
    format!("https://raw.githubusercontent.com/{repo}/{commit}/{path}")
}
pub fn fetch(c: &Client, link: &str, revision: Option<&str>) -> Result<Option<Catalog>> {
    let repo = repository(link)?;
    let limit = 2 * 1024 * 1024;
    if revision.is_none() {
        let data = match get(c, &raw(&repo, "HEAD", "manifest.json"), limit) {
            Ok(data) => data,
            Err(e) if e.starts_with("No public release") => return Ok(None),
            Err(e) => return Err(e),
        };
        if serde_json::from_slice::<Value>(&data).unwrap_or_default()["schema"]
            != "gta6-mod-pack.v1"
        {
            return Ok(None);
        }
    }
    let commit = if let Some(s) = revision {
        s.to_owned()
    } else {
        let body = get(
            c,
            &format!("https://api.github.com/repos/{repo}/commits/HEAD"),
            8 * 1024 * 1024,
        )?;
        serde_json::from_slice::<Value>(&body).map_err(err)?["sha"]
            .as_str()
            .ok_or("Missing repository revision.")?
            .to_owned()
    };
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid repository commit.".into());
    }
    let data = get(c, &raw(&repo, &commit, "manifest.json"), limit)?;
    parse(&data, repo, commit).map(Some)
}
pub fn check(cat: &mut Catalog, runner: &Path) -> Result<()> {
    if crate::runner_name(runner).is_none() {
        return Err("Choose a supported runner.".into());
    }
    if let Some(min) = cat.requires["vise_min_version"].as_str() {
        let (tag, verified) = vise::metadata(runner);
        if !verified
            || !matches!(relation(min, &tag), "newer" | "current")
            || runner.join("xinput1_4.dll.off").exists()
            || runner.join("xinput1_4.dll.disabled").exists()
        {
            cat.missing
                .push(format!("Verified active VISE {min} or later"))
        }
    }
    if let Some(list) = cat.requires["vise_required_plugins"].as_array() {
        for name in list {
            let name = name.as_str().ok_or("Invalid plugin requirement")?;
            if !safe(name) || !runner.join("plugins").join(name).is_file() {
                cat.missing.push(format!("Plugin · {name}"))
            }
        }
    }
    for name in ["prompt_hub.luau", "prompt_helpers.luau"] {
        if !runner.join("scripts/lib").join(name).is_file() {
            cat.missing.push(format!("PromptHub · {name}"))
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn collection_catalog(link: String, runner: PathBuf) -> Result<Option<Catalog>> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut cat = fetch(&client()?, &link, None)?;
        if let Some(c) = cat.as_mut() {
            check(c, &runner)?;
        }
        Ok(cat)
    })
    .await
    .map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_records() {
        let mut v = serde_json::json!({"schema":"gta6-mod-pack.v1","pack_version":"1","mods":[{"id":"a","name":"A","version":"1","files":[{"pack_rel":"pack/bin/plugins/a.asi","install_rel":"bin/plugins/a.asi","sha256":"a".repeat(64),"size_bytes":3}]}]});
        let load = |v: &Value| parse(v.to_string().as_bytes(), "demo/repo".into(), "1".repeat(40));
        assert!(load(&v).is_ok());
        let row = v["mods"][0].clone();
        v["mods"].as_array_mut().unwrap().push(row);
        assert!(load(&v).is_err());
        v["mods"][1]["id"] = "b".into();
        v["mods"][0]["files"][0]["pack_rel"] = "pack/../a".into();
        assert!(load(&v).is_err());
    }
    #[test]
    #[ignore = "Requires an explicitly selected public GitHub collection"]
    fn public_catalog() {
        let link = std::env::var("MODVI_COLLECTION").unwrap();
        let c = fetch(&client().unwrap(), &link, None).unwrap().unwrap();
        println!("{} {} components at {}", c.repo, c.mods.len(), c.commit);
        let ids = c.mods.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        let data = download_selection(&client().unwrap(), &c, &ids).unwrap();
        println!(
            "Verified {} files",
            data.iter().map(|b| b.files.len()).sum::<usize>()
        );
        assert_eq!(data.len(), ids.len());
        if let Ok(dir) = std::env::var("MODVI_VISE_RUNNER") {
            let mut status = c.clone();
            check(&mut status, Path::new(&dir)).unwrap();
            println!("Missing prerequisites: {:?}", status.missing);
        }
        let temp = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::write(root.join("vodka.exe"), []).unwrap();
        crate::database(library.path()).unwrap();
        crate::install::manage::install_components(root, library.path(), data).unwrap();
        let entries =
            crate::install::manage::logical_inventory(root.to_owned(), library.path().to_owned())
                .unwrap();
        assert_eq!(entries.len(), ids.len());
        println!("{} isolated components, no execution", entries.len());
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Origin {
    pub repo: String,
    pub commit: String,
    pub component: Component,
    pub total: usize,
    pub pack_version: String,
}
impl Origin {
    pub fn key(&self) -> String {
        format!("collection:{}/{}", self.repo, self.component.id).to_lowercase()
    }
}
pub struct Bundle {
    pub expected: Option<String>,
    pub origin: Origin,
    pub files: Payload,
}
fn protected(path: &str, rule: &str) -> bool {
    let p = path.to_lowercase();
    let r = rule.to_lowercase();
    if r.ends_with('/') {
        return p.starts_with(&r);
    }
    if let Some((a, b)) = r.split_once('*') {
        return p.starts_with(a) && p.ends_with(b);
    }
    p == r
}
impl File {
    pub fn destination(&self) -> Result<Option<String>> {
        let path = &self.install_rel;
        if path != &self.pack_rel[5..] || !path.split('/').all(safe) {
            return Err(format!("Unsupported collection mapping: {path}"));
        }
        let lower = path.to_ascii_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");
        if !path.starts_with("bin/") && matches!(ext, "md" | "txt") {
            return Ok(None);
        }
        let rel = path
            .strip_prefix("bin/")
            .ok_or("Unsupported installation root")?;
        let key = if rel.starts_with("plugins/")
            && matches!(
                ext,
                "asi"
                    | "dll"
                    | "ini"
                    | "txt"
                    | "json"
                    | "cfg"
                    | "toml"
                    | "wav"
                    | "ogg"
                    | "png"
                    | "dds"
            ) {
            format!(":{rel}")
        } else if rel.starts_with("scripts/")
            && matches!(
                ext,
                "lua" | "luau" | "ini" | "json" | "txt" | "wav" | "ogg" | "png" | "cfg"
            )
        {
            format!(":{rel}")
        } else if let Some(name) = rel.strip_prefix("mods/").filter(|_| {
            matches!(
                ext,
                "asi" | "dll" | "ini" | "txt" | "cfg" | "json" | "toml" | "png" | "dds"
            )
        }) {
            name.to_string()
        } else {
            return Err(format!("Unsupported collection destination: {path}"));
        };
        crate::install::analysis::validate_key(&key)?;
        Ok(Some(key))
    }
}
fn selected(cat: &Catalog, ids: &[String]) -> Result<Vec<Component>> {
    let list = cat
        .mods
        .iter()
        .filter(|m| ids.contains(&m.id))
        .cloned()
        .collect::<Vec<_>>();
    if list.len() != ids.len() || ids.is_empty() {
        return Err("Select distinct components from this catalog.".into());
    }
    let mut left = MAX;
    for m in &list {
        let mut paths = HashSet::new();
        for f in &m.files {
            if let Some(dest) = f.destination()? {
                if f.preserve_if_exists
                    && !matches!(
                        dest.to_lowercase().rsplit('.').next(),
                        Some("ini" | "cfg" | "toml" | "json")
                    )
                {
                    return Err(format!(
                        "Unsupported preservation requirement: {}",
                        f.install_rel
                    ));
                }
                if !paths.insert(dest.to_lowercase())
                    || cat
                        .preserve_paths_never_overwrite
                        .iter()
                        .any(|r| protected(&f.install_rel, r))
                {
                    return Err(format!("Duplicate or protected path: {}", f.install_rel));
                }
            }
            left = left
                .checked_sub(f.size_bytes)
                .ok_or("Selection exceeds 256 MiB.")?;
        }
        if paths.is_empty() {
            return Err(format!("No deployable files in {}", m.name));
        }
    }
    Ok(list)
}
fn checked(file: &File, data: &[u8]) -> Result<()> {
    if file.size_bytes != data.len() as u64
        || !file
            .sha256
            .eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(data)))
    {
        return Err(format!(
            "Size or SHA-256 mismatch for {}. Nothing installed.",
            file.pack_rel
        ));
    }
    Ok(())
}
fn download_selection(c: &Client, cat: &Catalog, ids: &[String]) -> Result<Vec<Bundle>> {
    let mut result = vec![];
    for component in selected(cat, ids)? {
        let mut files = vec![];
        for f in &component.files {
            let data = get(c, &raw(&cat.repo, &cat.commit, &f.pack_rel), f.size_bytes)?;
            checked(f, &data)?;
            files.push((f.pack_rel.clone(), data));
        }
        result.push(Bundle {
            expected: None,
            origin: Origin {
                repo: cat.repo.clone(),
                commit: cat.commit.clone(),
                component,
                total: cat.mods.len(),
                pack_version: cat.pack_version.clone(),
            },
            files,
        });
    }
    Ok(result)
}

#[tauri::command]
pub async fn install_collection(
    link: String,
    revision: String,
    ids: Vec<String>,
    expected: std::collections::BTreeMap<String, String>,
    runner: PathBuf,
    library: PathBuf,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = client()?;
        let mut cat = fetch(&client, &link, Some(&revision))?.ok_or("Catalog missing")?;
        check(&mut cat, &runner)?;
        let prompt = selected(&cat, &ids)?.iter().any(|m| m.requires_prompt_hub);
        cat.missing
            .retain(|s| prompt || !s.starts_with("PromptHub"));
        if !cat.missing.is_empty() {
            return Err(format!("Missing prerequisites: {}", cat.missing.join(", ")));
        }
        let mut bundles = download_selection(&client, &cat, &ids)?;
        for b in &mut bundles {
            b.expected = expected.get(&b.origin.component.id).cloned();
        }
        crate::install::manage::install_components(&runner, &library, bundles)
    })
    .await
    .map_err(err)?
}
#[test]
fn mappings_and_hashes() {
    let mut f = File {
        install_rel: "bin/scripts/a.luau".into(),
        pack_rel: "pack/bin/scripts/a.luau".into(),
        sha256: format!("{:x}", Sha256::digest(b"test")),
        size_bytes: 4,
        preserve_if_exists: false,
    };
    assert_eq!(f.destination().unwrap().unwrap(), ":scripts/a.luau");
    assert!(checked(&f, b"test").is_ok());
    assert!(checked(&f, b"edit").is_err());
    for path in [
        "bin/../bad",
        "bin/vodka.exe",
        "bin/scripts/bad.exe",
        "bin/plugins/../x.asi",
        "bin/scripts/CON.lua",
    ] {
        f.pack_rel = format!("pack/{path}");
        f.install_rel = path.into();
        assert!(f.destination().is_err());
    }
    assert!(protected(
        "bin/plugins/foo_user.txt",
        "bin/plugins/foo*.txt"
    ));
}
