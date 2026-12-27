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

fn version(tag: &str) -> Option<semver::Version> {
    let tag = tag.trim().trim_start_matches(['v', 'V']);
    let end = tag.find(['-', '+']).unwrap_or(tag.len());
    let core = &tag[..end];
    let suffix = &tag[end..];
    let normalized = match core.matches('.').count() {
        1 => format!("{core}.0{suffix}"),
        2 => tag.to_string(),
        _ => return None,
    };
    semver::Version::parse(&normalized).ok()
}

pub fn relation(installed: &str, proposed: &str) -> &'static str {
    if installed == proposed && !installed.is_empty() {
        return "current";
    }
    match (version(installed), version(proposed)) {
        (Some(a), Some(b)) => match b.cmp_precedence(&a) {
            std::cmp::Ordering::Greater => "newer",
            std::cmp::Ordering::Equal => "current",
            std::cmp::Ordering::Less => "older",
        },
        _ => "review",
    }
}

fn eligible(r: &Release, beta: bool) -> bool {
    beta || (!r.prerelease && !version(&r.tag_name).is_some_and(|v| !v.pre.is_empty()))
}

fn supported(asset: &Asset) -> bool {
    asset.size > 0 && asset.size <= MAX && asset.name.to_ascii_lowercase().ends_with(".zip")
}

fn candidate(list: Vec<Release>, beta: bool) -> Result<Release> {
    let mut items = list.into_iter().filter(|r| eligible(r, beta));
    let first = items.next().ok_or("No releases on this channel.")?;
    // An unfamiliar latest tag deserves review, not a guessed version.
    if version(&first.tag_name).is_none() {
        return Ok(first);
    }
    Ok(items.fold(first, |best, r| {
        if relation(&best.tag_name, &r.tag_name) == "newer" {
            r
        } else {
            best
        }
    }))
}

#[tauri::command]
pub async fn check_release(
    link: String,
    beta: bool,
    installed: String,
) -> Result<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = client()?;
        let endpoint = endpoint(&link)?;
        let list = if beta {
            let raw = get(&c, endpoint.trim_end_matches("/latest"), 4 * 1024 * 1024)?;
            serde_json::from_slice::<Vec<Release>>(&raw).map_err(err)?
        } else {
            let raw = get(&c, &endpoint, 4 * 1024 * 1024)?;
            vec![serde_json::from_slice::<Release>(&raw).map_err(err)?]
        };
        let mut r = candidate(list, beta)?;
        r.assets.retain(supported);
        let mut result = serde_json::to_value(&r).map_err(err)?;
        result["relation"] = relation(&installed, &r.tag_name).into();
        Ok::<_, String>(result)
    })
    .await
    .map_err(err)?
}

#[test]
fn update_policy() {
    assert_eq!(relation("v0.9.9", "0.9.13"), "newer");
    assert_eq!(relation("v1.2", "1.2.0+build"), "current");
    assert_eq!(relation("1.2.3", "1.2.3-rc.1"), "older");
    assert_eq!(relation("1.2.3-beta.2", "1.2.3-beta.10"), "newer");
    assert_eq!(relation("nightly", "1.2.3"), "review");
    let list = || {
        ["v1.0.0", "v2.0.0-rc.1", "v1.1.0"]
            .map(|tag| Release {
                body: None,
                tag_name: tag.into(),
                prerelease: false,
                assets: vec![],
            })
            .into_iter()
            .collect()
    };
    assert_eq!(candidate(list(), false).unwrap().tag_name, "v1.1.0");
    assert_eq!(candidate(list(), true).unwrap().tag_name, "v2.0.0-rc.1");
    let mut a = Asset {
        id: 1,
        name: "mod.ZIP".into(),
        size: MAX,
        digest: None,
        browser_download_url: String::new(),
    };
    assert!(supported(&a));
    a.size += 1;
    assert!(!supported(&a));
}

pub fn release_files(repo: &str, tag: &str, id: u64, beta: bool) -> Result<(String, Payload)> {
    let release = lookup(&client()?, &format!("{repo}/releases/tag/{tag}"))?;
    let a = release
        .assets
        .iter()
        .find(|a| a.id == id && release.tag_name == tag && eligible(&release, beta) && supported(a))
        .ok_or("Release changed")?;
    Ok((format!("{repo} · {tag} · {}", a.name), download(a)?))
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
        if kind == "vise" {
            let dir = tempfile::tempdir().unwrap();
            stage_vise(dir.path(), files.clone()).unwrap();
        }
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
#[tauri::command]
pub async fn zip_link(
    state: tauri::State<'_, Pending>,
    runner: PathBuf,
    library: PathBuf,
    link: String,
) -> Result<Preview> {
    let url = Url::parse(&link).map_err(err)?;
    if !allowed(&url)
        || url.host_str() != Some("github.com")
        || !url.path().contains("/releases/download/")
        || !url.path().to_lowercase().ends_with(".zip")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Use a public GitHub release asset URL ending in .zip.".into());
    }
    let parts: Vec<_> = url.path().trim_start_matches('/').split('/').collect();
    if parts.len() != 6 || parts[2] != "releases" || parts[3] != "download" {
        return Err("Expected a GitHub release ZIP link.".into());
    }
    let repo = format!("https://github.com/{}/{}", parts[0], parts[1]);
    let tag = parts[4].to_string();
    let path = url.path().to_owned();
    let (source, files) = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let release = lookup(&client()?, &format!("{repo}/releases/tag/{tag}"))?;
        let asset = release
            .assets
            .iter()
            .find(|a| Url::parse(&a.browser_download_url).is_ok_and(|u| u.path() == path))
            .ok_or("Asset not found on this release.")?;
        Ok((
            format!("{repo} · {} · {}", release.tag_name, asset.name),
            download(asset)?,
        ))
    })
    .await
    .map_err(err)??;
    prepare(&state, runner, library, source, files)
}

#[tauri::command]
pub fn framework_status(runner: PathBuf) -> Result<serde_json::Value> {
    if crate::runner_name(&runner).is_none() {
        return Err("Select a supported runner folder.".into());
    }
    let missing = crate::install::extras::presence(&runner, true);
    let fingerprint = if missing.is_empty() {
        let mut hasher = Sha256::new();
        for path in crate::install::extras::required(true) {
            let mut input = std::fs::File::open(runner.join(path))
                .map_err(err)?
                .take(MAX);
            std::io::copy(&mut input, &mut hasher).map_err(err)?;
        }
        format!("{:x}", hasher.finalize())
    } else {
        String::new()
    };
    let editor = runner.join("plugins/modmee.asi").is_file()
        || runner.join("plugins/.disabled/modmee.asi").is_file();
    Ok(
        serde_json::json!({"fingerprint":fingerprint,"missing":missing,"total":crate::install::extras::required(true).len(),"editor":editor,"vice":runner.join("ViceHook.dll").is_file(),"off":runner.join("xinput1_4.dll.off").exists()||runner.join("xinput1_4.dll.disabled").exists()}),
    )
}
fn stage_vise(base: &std::path::Path, files: Payload) -> Result<PathBuf> {
    use std::io::Write;
    let scripts: Vec<_> = files
        .iter()
        .filter(|(p, _)| p.ends_with("/Install-VISE.cmd"))
        .collect();
    if scripts.len() != 1 {
        return Err("Unexpected VISE installer layout.".into());
    }
    let folder = scripts[0]
        .0
        .split('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    if !folder.starts_with("VISE-Runner-Bundle-") || !folder.ends_with("-windows-x64") {
        return Err("Unknown VISE package.".into());
    }
    for (p, bytes) in files {
        let rel = p
            .strip_prefix(&format!("{folder}/"))
            .ok_or("Unexpected file outside the VISE bundle.")?;
        if rel.is_empty()
            || rel.contains('\\')
            || rel.contains(':')
            || rel.split('/').any(|v| matches!(v, "" | "." | ".."))
        {
            return Err("Unexpected bundle path.".into());
        }
        let dest = base.join(rel);
        std::fs::create_dir_all(dest.parent().ok_or("Invalid bundle path")?).map_err(err)?;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(dest)
            .map_err(err)?;
        file.write_all(&bytes).map_err(err)?;
    }
    if !base.join("Install-VISE.cmd").is_file() || !base.join("vise_core.dll").is_file() {
        return Err("Incomplete VISE bundle.".into());
    }
    Ok(base.to_owned())
}
#[tauri::command]
pub async fn install_vise(app: tauri::AppHandle, runner: PathBuf) -> Result<String> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    if crate::runner_name(&runner).is_none() || !runner.is_absolute() {
        return Err("Runner unavailable.".into());
    }
    let dest = runner.to_str().ok_or("Unsupported folder name")?.to_owned();
    if dest.starts_with("\\\\")
        || dest.contains(['"', '%', '!', '&', '|', '^', '<', '>', '\r', '\n'])
    {
        return Err("This path needs manual setup. Download the Windows bundle instead.".into());
    }
    if runner.join("xinput1_4.dll.off").exists() || runner.join("xinput1_4.dll.disabled").exists() {
        return Err("Disabled proxy detected. Review it in the launcher before installing.".into());
    }
    let (source, asset) = tauri::async_runtime::spawn_blocking(|| dependency_zip("vise"))
        .await
        .map_err(err)??;
    if asset.digest.is_none() {
        return Err("No published checksum. Review the official release manually.".into());
    }
    if !app.dialog().message(format!("{source}\n{}\nDownload, verify and run the publisher’s Install-VISE.cmd for {}?\nClose the game and launcher. This modifies the runner and may replace its xinput1_4.dll. ModVI cannot undo external setup.",asset.name,dest)).buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel).blocking_show(){return Ok("Canceled.".into())}
    let parent = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    tauri::async_runtime::spawn_blocking(move || {
        let files = download(&asset)?;
        std::fs::create_dir_all(&parent).map_err(err)?;
        let temp = parent.join(format!(
            "vise-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(err)?
                .as_nanos()
        ));
        std::fs::create_dir(&temp).map_err(err)?;
        let targets: Vec<_> = crate::install::extras::required(true)
            .iter()
            .map(|p| {
                let bytes = files
                    .iter()
                    .find(|(f, _)| f.ends_with(&format!("/{p}")))
                    .ok_or("Unsupported VISE bundle layout.")?;
                Ok((runner.join(p), Sha256::digest(&bytes.1)))
            })
            .collect::<Result<_>>()?;
        stage_vise(&temp, files)?;
        let shell = PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows folder unavailable")?)
            .join("System32/cmd.exe");
        let status = std::process::Command::new(shell)
            .current_dir(&temp)
            .args(["/d", "/v:off", "/c", "Install-VISE.cmd", "/install", &dest])
            .status()
            .map_err(err)?;
        let ok = status.success()
            && targets
                .iter()
                .all(|(p, hash)| std::fs::read(p).is_ok_and(|v| Sha256::digest(v) == *hash));
        Ok(format!(
            "{source} · {}. Setup retained at {}",
            if ok {
                "Core files verified"
            } else {
                "Installation unconfirmed. Review installer output"
            },
            temp.display()
        ))
    })
    .await
    .map_err(err)?
}
#[test]
fn isolated_vise_staging() {
    let folder = tempfile::tempdir().unwrap();
    let data = vec![
        (
            "VISE-Runner-Bundle-1-windows-x64/Install-VISE.cmd".into(),
            vec![],
        ),
        (
            "VISE-Runner-Bundle-1-windows-x64/vise_core.dll".into(),
            vec![1],
        ),
    ];
    assert!(stage_vise(folder.path(), data).is_ok());
    assert!(stage_vise(folder.path(), vec![]).is_err());
}
