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
    let mut ids = HashSet::new();
    for m in &cat.mods {
        if !safe(&m.id)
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
        assert!(!c.mods.is_empty());
    }
}
