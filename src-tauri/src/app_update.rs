use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::{Update, UpdaterExt};

const FEED: &str = "https://github.com/fresskmf/ModVI/releases/latest/download/latest.json";
const KEY: Option<&str> = option_env!("MODVI_UPDATER_PUBLIC_KEY");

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
                "https://github.com/fresskmf/ModVI/releases/download/v{version}/ModVI-{version}-x64-Setup.exe"
            )
}

async fn latest(app: &AppHandle) -> Result<Option<Update>, String> {
    let updater = app
        .updater_builder()
        .endpoints(vec![FEED.parse().map_err(|_| "Invalid release endpoint")?])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(60))
        .pubkey(KEY.unwrap_or_default())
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
        trusted: KEY.is_some_and(|k| !k.trim().is_empty()),
    })
}

#[tauri::command]
pub async fn download_app_update(app: AppHandle, version: String) -> Result<(), String> {
    if KEY.is_none_or(|k| k.trim().is_empty()) {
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
    let url =
        "https://github.com/fresskmf/ModVI/releases/download/v1.2.3/ModVI-1.2.3-x64-Setup.exe";
    assert!(valid_source("1.2.3", url));
    assert!(!valid_source("1.2.4", url));
    assert!(!valid_source("1.2.3", &url.replace("fresskmf", "other")));
    assert!(!valid_source(
        "1.2.3-beta",
        &url.replace("1.2.3", "1.2.3-beta")
    ));
}
