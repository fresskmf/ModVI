use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::{Update, UpdaterExt};

const REPO: &str = include_str!("../release-repo.txt");
const KEY: &str = include_str!("../updater.pub");

#[derive(serde::Serialize)]
pub struct Status {
    version: Option<String>,
    notes: Option<String>,
    trusted: bool,
}

fn valid_source(version: &str, url: &str) -> bool {
    let mut parts = version.split('.');
    (0..3).all(|_| parts.next().is_some_and(|s| s.parse::<u64>().is_ok()))
        && parts.next().is_none()
        && url
            == format!(
                "https://github.com/{}/releases/download/v{version}/ModVI-{version}-x64-Setup.exe",
                REPO.trim()
            )
}

async fn latest(app: &AppHandle) -> Result<Option<Update>, String> {
    let feed = format!(
        "https://github.com/{}/releases/latest/download/latest.json",
        REPO.trim()
    );
    let updater = app
        .updater_builder()
        .endpoints(vec![feed.parse().map_err(|_| "Invalid release endpoint")?])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(60))
        .pubkey(KEY.trim())
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|_| "Couldn’t read the public ModVI release feed. Check your connection or try again after a release is published.")?;
    if let Some(u) = &update {
        if !valid_source(&u.version, u.download_url.as_str()) || u.signature.trim().is_empty() {
            return Err("Unexpected release source or missing signature.".into());
        }
    }
    Ok(update)
}

#[tauri::command]
pub async fn app_update_status(app: AppHandle) -> Result<Status, String> {
    let update = latest(&app).await?;
    Ok(Status {
        version: update.as_ref().map(|u| u.version.clone()),
        notes: update.and_then(|u| u.body),
        trusted: !KEY.trim().is_empty(),
    })
}

#[tauri::command]
pub async fn download_app_update(app: AppHandle, version: String) -> Result<(), String> {
    if KEY.trim().is_empty() {
        return Err("This build has no updater key.".into());
    }
    let update = latest(&app)
        .await?
        .filter(|u| u.version == version)
        .ok_or("Release changed. Check again before downloading.")?;
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "Download or signature verification failed. Nothing was installed.")?;
    let approved = app.dialog().message(format!(
        "Install verified ModVI {version}? ModVI will close and may restart. Finish any mod operations and back up your library first. Standalone users will start Windows setup. Cancel to discard the download."
    )).buttons(MessageDialogButtons::OkCancel).blocking_show();
    if approved {
        update.install(bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[test]
fn restrict_release_sources() {
    let url = &format!(
        "https://github.com/{}/releases/download/v1.2.3/ModVI-1.2.3-x64-Setup.exe",
        REPO.trim()
    );
    assert!(valid_source("1.2.3", url));
    assert!(!valid_source("1.2.4", url));
    assert!(!valid_source("1.2.3", &url.replace("fresskmf", "other")));
    assert!(!valid_source(
        "1.2.3-beta",
        &url.replace("1.2.3", "1.2.3-beta")
    ));
}

#[cfg(test)]
#[test]
#[ignore = "Checks a packaged Windows release after signing."]
fn verify_windows_artifacts() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use minisign_verify::{PublicKey, Signature};
    use std::{fs, path::Path};
    fn decode(data: &str) -> String {
        String::from_utf8(STANDARD.decode(data.trim()).unwrap()).unwrap()
    }
    let key = PublicKey::decode(&decode(KEY)).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../preview/windows")
        .join(version);
    let feed: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("latest.json")).unwrap()).unwrap();
    assert_eq!(feed["version"], version);
    let target = &feed["platforms"]["windows-x86_64"];
    assert!(valid_source(version, target["url"].as_str().unwrap()));
    for suffix in ["x64-Setup.exe", "x64.exe"] {
        let name = format!("ModVI-{version}-{suffix}");
        let mut data = fs::read(dir.join(&name)).unwrap();
        let raw = fs::read_to_string(dir.join(format!("{name}.sig"))).unwrap();
        if suffix == "x64-Setup.exe" {
            assert_eq!(target["signature"], raw.trim())
        }
        let signature = Signature::decode(&decode(&raw)).unwrap();
        key.verify(&data, &signature, true).unwrap();
        assert!(
            signature
                .trusted_comment()
                .split('\t')
                .any(|s| s == format!("version:{version}"))
        );
        data[0] ^= 1;
        assert!(key.verify(&data, &signature, true).is_err());
    }
}
