use crate::{
    err,
    install::{Payload, Pending, Preview, prepare, zip_files},
};
use reqwest::{Url, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read},
    path::PathBuf,
    time::Duration,
};

type Result<T> = std::result::Result<T, String>;
const MAX: u64 = 256 * 1024 * 1024;

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Asset {
    id: u64,
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}
#[derive(Deserialize, Serialize)]
pub struct Release {
    #[serde(default)]
    body: Option<String>,
    tag_name: String,
    assets: Vec<Asset>,
    prerelease: bool,
}

fn endpoint(link: &str) -> Result<String> {
    let message = "Use https://github.com/owner/repo or a GitHub releases/tag link.";
    let url = Url::parse(link.trim()).map_err(|_| message)?;
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(message.into());
    }
    let path = url.path().trim_matches('/');
    let mut parts = path.split('/');
    let owner = parts.next().ok_or(message)?;
    let repo = parts.next().ok_or(message)?.trim_end_matches(".git");
    for value in [owner, repo] {
        if value.is_empty()
            || matches!(value, "." | "..")
            || !value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        {
            return Err(message.into());
        }
    }
    let tail = parts.collect::<Vec<_>>().join("/");
    let suffix = match tail.as_str() {
        "" | "releases" | "releases/latest" => "latest".to_owned(),
        t if t.starts_with("releases/tag/") && t.len() > 13 => {
            format!("tags/{}", t[13..].replace('/', "%2F"))
        }
        _ => return Err(message.into()),
    };
    Ok(format!(
        "https://api.github.com/repos/{owner}/{repo}/releases/{suffix}"
    ))
}

fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "api.github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
                    | "github-releases.githubusercontent.com"
            )
        )
}
fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("ModVI/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .redirect(Policy::custom(|a| {
            if a.previous().len() < 6 && allowed(a.url()) {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()
        .map_err(err)
}
fn get(client: &Client, url: &str, max: u64) -> Result<Vec<u8>> {
    let target = Url::parse(url).map_err(err)?;
    if !allowed(&target) {
        return Err("Unexpected download host.".into());
    }
    let response = client
        .get(target)
        .send()
        .map_err(|e| e.without_url().to_string())?;
    match response.status().as_u16() {
        200 => {}
        404 => return Err("No public release found. Check the repository or tag.".into()),
        403 | 429 => {
            return Err(
                "GitHub denied this request or reached its rate limit. Try again later.".into(),
            );
        }
        status => return Err(format!("GitHub returned HTTP {status}.")),
    }
    let mut bytes = vec![];
    response
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > max {
        return Err("Response exceeds the download limit.".into());
    }
    Ok(bytes)
}
fn lookup(client: &Client, link: &str) -> Result<Release> {
    let raw = get(client, &endpoint(link)?, 4 * 1024 * 1024)?;
    let mut release: Release = serde_json::from_slice(&raw).map_err(err)?;
    release
        .assets
        .retain(|a| a.name.to_ascii_lowercase().ends_with(".zip"));
    if release.assets.is_empty() {
        return Err("This release has no ZIP assets. GitHub source archives are excluded.".into());
    }
    Ok(release)
}
fn verify(asset: &Asset, data: &[u8]) -> Result<()> {
    if data.len() as u64 != asset.size {
        return Err("Incomplete download.".into());
    }
    if let Some(expected) = &asset.digest {
        if !expected.eq_ignore_ascii_case(&format!("sha256:{:x}", Sha256::digest(data))) {
            return Err("Release checksum did not match. Download discarded.".into());
        }
    }
    Ok(())
}
fn download_bytes(asset: &Asset) -> Result<Vec<u8>> {
    if asset.size > MAX {
        return Err("ZIP exceeds 256 MiB.".into());
    }
    let url = Url::parse(&asset.browser_download_url).map_err(err)?;
    if url.host_str() != Some("github.com") || !url.path().contains("/releases/download/") {
        return Err("Unexpected release URL.".into());
    }
    let bytes = get(&client()?, url.as_str(), MAX)?;
    verify(asset, &bytes)?;
    Ok(bytes)
}
fn download(asset: &Asset) -> Result<Payload> {
    zip_files(Cursor::new(download_bytes(asset)?))
}
#[tauri::command]
pub async fn github_release(link: String) -> Result<Release> {
    tauri::async_runtime::spawn_blocking(move || lookup(&client()?, &link))
        .await
        .map_err(err)?
}
#[tauri::command]
pub async fn github_preview(
    state: tauri::State<'_, Pending>,
    link: String,
    asset_id: u64,
    tag: String,
    runner: PathBuf,
    library: PathBuf,
) -> Result<Preview> {
    let (name, files) = tauri::async_runtime::spawn_blocking(move || {
        let release = lookup(&client()?, &link)?;
        let asset = release
            .assets
            .into_iter()
            .find(|a| a.id == asset_id && release.tag_name == tag)
            .ok_or("Release changed. Refresh before downloading.")?;
        let name = format!(
            "{} · {} · {}",
            link.split(['?', '#']).next().unwrap_or("GitHub"),
            tag,
            asset.name
        );
        let files = download(&asset)?;
        Ok::<_, String>((name, files))
    })
    .await
    .map_err(err)??;
    prepare(&state, runner, library, name, files)
}

#[tauri::command]
pub async fn check_release(link: String, beta: bool) -> Result<Release> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = client()?;
        if !beta {
            return lookup(&c, &link);
        }
        let endpoint = endpoint(&link)?;
        let raw = get(&c, endpoint.trim_end_matches("/latest"), 4 * 1024 * 1024)?;
        let list: Vec<Release> = serde_json::from_slice(&raw).map_err(err)?;
        let mut first = list.into_iter().next().ok_or("No releases")?;
        first
            .assets
            .retain(|a| a.name.to_lowercase().ends_with(".zip"));
        Ok(first)
    })
    .await
    .map_err(err)?
}
pub fn release_files(repo: &str, tag: &str, id: u64) -> Result<(String, Payload)> {
    let release = lookup(&client()?, &format!("{repo}/releases/tag/{tag}"))?;
    let a = release
        .assets
        .iter()
        .find(|a| a.id == id && release.tag_name == tag)
        .ok_or("Release changed")?;
    Ok((
        format!("{repo} · {tag} · {}", a.name),
        crate::install::layout(download(a)?)?,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        let url = "https://github.com/user/repo";
        assert_eq!(
            endpoint(url).unwrap(),
            "https://api.github.com/repos/user/repo/releases/latest"
        );
        assert!(
            endpoint(&format!("{url}/releases/tag/v1.1.0"))
                .unwrap()
                .ends_with("tags/v1.1.0")
        );
        for bad in [
            "http://github.com/a/b",
            "https://github.com.example.org/a/b",
            "https://github.com/a/b/tree/main",
            "https://127.0.0.1/a/b",
        ] {
            assert!(endpoint(bad).is_err())
        }
    }
    #[test]
    fn checksum() {
        let mut a = Asset {
            id: 123,
            name: "test.zip".into(),
            size: 3,
            digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
            browser_download_url: String::new(),
        };
        assert!(verify(&a, b"abc").is_ok());
        assert!(verify(&a, b"xyz").is_err());
        a.digest = None;
        assert!(verify(&a, b"ab").is_err());
    }
    #[test]
    #[ignore = "network test; downloads a public release to memory only"]
    fn vc_network_archive() {
        let r = lookup(
            &client().unwrap(),
            "https://github.com/boink821-ux/VCnetwork/releases/tag/v1.4.1",
        )
        .unwrap();
        let a = r
            .assets
            .iter()
            .find(|a| a.name == "VC.Network.1.4.1.zip")
            .unwrap();
        let files = crate::install::layout(download(a).unwrap()).unwrap();
        assert!(files.iter().any(|(p, _)| p == "casino.dll"));
        assert!(files.iter().any(|(p, _)| p == "phonemod-v7.dll"));
        println!("{} destination files", files.len());
    }
}
fn dependency_zip(kind: &str) -> Result<(String, Asset)> {
    let (repo, prefix, suffix) = match kind {
        "vise" => ("letilav0/VISE", "VISE-Runner-Bundle-", "-windows-x64.zip"),
        "modmee" => (
            "Modmee/modmee-character-editor",
            "ModmeeCharacterEditor-",
            "-Universal.zip",
        ),
        _ => return Err("Unknown dependency.".into()),
    };
    let r = lookup(&client()?, &format!("https://github.com/{repo}"))?;
    let mut assets = r.assets.into_iter().filter(|a| {
        a.name.starts_with(prefix)
            && a.name.ends_with(suffix)
            && a.name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    });
    let asset = assets
        .next()
        .ok_or("No recognized Windows package. Review the official release.")?;
    if assets.next().is_some() {
        return Err("Multiple bundles. Choose from official releases.".into());
    }
    Ok((format!("{repo} · {}", r.tag_name), asset))
}
#[tauri::command]
pub async fn dependency(
    app: tauri::AppHandle,
    runner: PathBuf,
    kind: String,
    compare: bool,
) -> Result<String> {
    use std::io::Write;
    use tauri_plugin_dialog::DialogExt;
    let vise = kind == "vise";
    let (source, asset) = tauri::async_runtime::spawn_blocking(move || dependency_zip(&kind))
        .await
        .map_err(err)??;
    let question = format!(
        "{}\n{} · {:.1} MiB\n{}",
        source,
        asset.name,
        asset.size as f64 / 1048576.,
        if compare {
            "Download in memory to compare installed files with this release?"
        } else {
            "Download this ZIP? Setup is separate."
        }
    );
    if !app
        .dialog()
        .message(question)
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
        .blocking_show()
    {
        return Ok("Canceled.".into());
    }
    let name = asset.name.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || download_bytes(&asset))
        .await
        .map_err(err)??;
    if compare {
        let files = zip_files(Cursor::new(bytes))?;
        let mut results = vec![source];
        for path in crate::install::extras::required(vise) {
            let checks = if vise {
                format!("/{path}")
            } else {
                format!("payload/editor/{path}")
            };
            let expected = files.iter().find(|(f, _)| {
                if vise {
                    f.ends_with(&checks) || f == path
                } else {
                    f == &checks
                }
            });
            let state = match expected {
                None => "Unknown bundle layout",
                Some((_, b)) => match std::fs::read(runner.join(path)) {
                    Ok(actual) if &actual == b => "Matches",
                    Ok(_) => "Different",
                    Err(_) => "Missing or unreadable",
                },
            };
            results.push(format!("{path} · {state}"))
        }
        results.push("File comparison only. Confirm loading in game.".into());
        return Ok(results.join("\n"));
    }
    let Some(file) = app
        .dialog()
        .file()
        .set_file_name(&name)
        .add_filter("ZIP", &["zip"])
        .blocking_save_file()
    else {
        return Ok("Canceled.".into());
    };
    let path = file.into_path().map_err(err)?;
    if path.extension().unwrap_or_default() != "zip" || path.starts_with(&runner) {
        return Err("Save a new ZIP outside the runner.".into());
    }
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(err)?;
    f.write_all(&bytes).map_err(err)?;
    f.sync_all().map_err(err)?;
    Ok(format!(
        "Saved {}. Extract separately, follow the author’s setup instructions and verify files here.",
        path.display()
    ))
}
#[cfg(test)]
#[test]
#[ignore = "Downloads release assets to memory only"]
fn verify_dependency_layouts() {
    for kind in ["vise", "modmee"] {
        let (source, asset) = dependency_zip(kind).unwrap();
        let files = download(&asset).unwrap();
        for path in crate::install::extras::required(kind == "vise") {
            let suffix = if kind == "vise" {
                format!("/{path}")
            } else {
                format!("payload/editor/{path}")
            };
            assert!(
                files.iter().any(|(f, _)| f.ends_with(&suffix) || f == path),
                "{source} missing {path}"
            );
        }
    }
}
