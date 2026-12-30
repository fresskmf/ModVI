use super::*;
use crate::install::extras::required;
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

fn run_setup(folder: &Path, destination: &str, uninstall: bool) -> Result<std::process::Output> {
    // cmd.exe interprets forward slashes in its own executable path as switches.
    let shell = PathBuf::from(std::env::var_os("WINDIR").ok_or("No Windows directory")?)
        .join("System32")
        .join("cmd.exe");
    let mut command = std::process::Command::new(shell);
    command.current_dir(folder).args([
        "/d",
        "/v:off",
        "/c",
        "Install-VISE.cmd",
        if uninstall { "/uninstall" } else { "/install" },
        destination,
    ]);
    if !uninstall {
        command.arg("--no-trainer");
    }
    command
        .output()
        .map_err(|e| format!("Cannot start VISE setup in {}: {e}", folder.display()))
}

#[cfg(all(test, windows))]
#[test]
fn setup_passes_windows_arguments() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("Mock setup");
    fs::create_dir(&folder).unwrap();
    fs::write(
        folder.join("Install-VISE.cmd"),
        b"@echo off\r\necho [%~1][%~2][%~3]\r\n",
    )
    .unwrap();
    for path in [r"C:\Runner", r"C:\My Games\VODKA"] {
        for removal in [false, true] {
            let output = run_setup(&folder, path, removal).unwrap();
            assert!(output.status.success(), "{output:?}");
            let expected = if removal {
                format!("[/uninstall][{path}][]")
            } else {
                format!("[/install][{path}][--no-trainer]")
            };
            assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), expected);
        }
    }
}

fn read_json(file: &Path) -> Value {
    fs::File::open(file)
        .ok()
        .and_then(|f| serde_json::from_reader(f.take(1048576)).ok())
        .unwrap_or(Value::Null)
}
pub(super) fn metadata(root: &Path) -> (String, bool) {
    let bundle = read_json(&root.join("vise-bundle.json"));
    let manifest = read_json(&root.join(".vise-install-manifest.json"));
    let tag = bundle["version"]
        .as_str()
        .filter(|v| version(v).is_some())
        .map(|s| format!("v{}", s.trim_start_matches(['v', 'V'])))
        .unwrap_or_default();
    let matches = !tag.is_empty()
        && required().iter().all(|&f| {
            manifest["file_hashes"][f].as_str().is_some_and(|h| {
                fs::read(root.join(f))
                    .is_ok_and(|b| format!("{:x}", Sha256::digest(b)).eq_ignore_ascii_case(h))
            })
        });
    (tag, matches)
}
fn lock(parent: &Path) -> Result<fs::File> {
    fs::create_dir_all(parent).map_err(err)?;
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(parent.join("vise.lock"))
        .map_err(err)?;
    f.try_lock()
        .map_err(|_| "Another VISE operation is already running.")?;
    Ok(f)
}
fn package(parent: &Path, asset: &Asset) -> Result<(String, Payload)> {
    let sha = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|v| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Missing official SHA-256 digest")?;
    let cache = parent.join("cache");
    fs::create_dir_all(&cache).map_err(err)?;
    let path = cache.join(format!("{sha}.zip"));
    let bytes = if path.try_exists().map_err(err)? {
        if fs::metadata(&path).map_err(err)?.len() != asset.size {
            return Err("Cached ZIP size changed. Review the cache before retrying.".into());
        }
        let b = fs::read(&path).map_err(err)?;
        verify(asset, &b)?;
        b
    } else {
        let b = download_bytes(asset)?;
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(err)?;
        out.write_all(&b).map_err(err)?;
        out.sync_all().map_err(err)?;
        b
    };
    Ok((sha.into(), zip_files(Cursor::new(bytes))?))
}
fn exact(dir: &Path, files: &Payload) -> bool {
    let mut expected = std::collections::BTreeMap::new();
    for (path, b) in files {
        let Some((_, rel)) = path.split_once('/') else {
            return false;
        };
        expected.insert(dir.join(rel), b);
    }
    if expected.len() != files.len() {
        return false;
    }
    for e in walkdir::WalkDir::new(dir).follow_root_links(false) {
        let Ok(e) = e else { return false };
        let Ok(meta) = fs::symlink_metadata(e.path()) else {
            return false;
        };
        if crate::install::linked(&meta) {
            return false;
        }
        if meta.is_dir() {
            continue;
        }
        let Some(data) = expected.remove(e.path()) else {
            return false;
        };
        if meta.len() != data.len() as u64 || !fs::read(e.path()).is_ok_and(|b| b == *data) {
            return false;
        }
    }
    expected.is_empty()
}
fn copies(parent: &Path, files: &Payload) -> Result<Vec<PathBuf>> {
    let mut list = vec![];
    for entry in fs::read_dir(parent).map_err(err)? {
        let e = entry.map_err(err)?;
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name
            .strip_prefix("vise-")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()))
            && e.file_type().map_err(err)?.is_dir()
            && exact(&e.path(), files)
        {
            list.push(e.path())
        }
    }
    list.sort();
    Ok(list)
}
fn reusable(parent: &Path, sha: &str, files: Payload) -> Result<PathBuf> {
    if let Some(path) = copies(parent, &files)?.pop() {
        return Ok(path);
    }
    let dir = parent.join(format!("vise-{sha}"));
    if dir.exists() {
        return Err("The retained installer differs from the official bundle. Inspect the folder before retrying.".into());
    }
    fs::create_dir(&dir).map_err(err)?;
    stage_vise(&dir, files.clone())?;
    if !exact(&dir, &files) {
        return Err("Extracted VISE files did not verify.".into());
    }
    Ok(dir)
}

pub(super) fn current(root: &Path, tag: &str) -> Result<bool> {
    let status = framework_status(root.to_owned())?;
    if status["off"] == true {
        return Err("Disabled proxy detected. Review the launcher switch first.".into());
    }
    let current = status["installed"].as_str().unwrap_or("");
    if !current.is_empty() {
        match relation(current,tag){
 "current" if status["verified"]==true=>return Ok(true),
 "newer" if status["verified"]==true=>return Ok(false),
 "older"=>return Err("Your installed VISE is newer. Downgrade blocked.".into()),
 _=>return Err("VISE is already registered but its files differ. Compare with latest and review the installation before making changes.".into())
 }
    }
    if required().iter().any(|p| root.join(p).exists()) {
        return Err("Existing proxy or VISE files detected without a verified version. Compare with latest before proceeding.".into());
    }
    Ok(false)
}

#[tauri::command]
pub async fn install_vise(app: AppHandle, runner: PathBuf) -> Result<String> {
    let parent = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    tauri::async_runtime::spawn_blocking(move||{
 let _guard=lock(&parent)?;
 let dest=runner.to_str().ok_or("Unsupported runner path")?;
 if !runner.is_absolute()||dest.starts_with("\\\\")||dest.contains(['"','%', '!', '&','|','^','<','>','\r','\n']){return Err("Choose a local Windows runner folder without shell punctuation.".into())}
 let tequila=crate::runners::is_tequila(&runner);
 let validate=|| -> Result<()> {
    if tequila {crate::install::manage::shared::tequila_vise_target(&runner)}
    else if crate::runner_name(&runner).is_some(){Ok(())}
    else {Err("Runner changed or unsupported. Reconnect the runner.".into())}
 };
 validate()?;
 let (source,asset)=dependency_zip("vise")?;
 let tag=source.split(" · ").nth(1).ok_or("Missing VISE version")?;
 if current(&runner,tag)?{return Ok(format!("{source} · Already installed and verified. No changes."))}
 let normalized=runner.canonicalize().map_err(err)?.to_string_lossy().to_lowercase();
 let receipt=parent.join(format!("installed-{:x}.json",Sha256::digest(format!("{normalized}|{tag}").as_bytes())));
 if receipt.exists(){return Err("This VISE version already completed setup for this runner. Check for external changes before restoring.".into())}
 if !app.dialog().message(format!("{source}\nVerify and reuse the official bundle or download it if missing? Run Install-VISE.cmd without the optional trainer for {dest}? Close the runner and game. Back up the runner first. Setup can replace the input proxy.")).buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok("Canceled.".into())}
 let (sha,files)=package(&parent,&asset)?;
 let folder=reusable(&parent,&sha,files)?;
 let _manage=crate::install::manage::LOCK.try_lock().map_err(|_|"A mod operation is running. Retry after it finishes.")?;
 if current(&runner,tag)?{return Ok(format!("{source} · Already installed."))}
 validate()?;
 if tequila && runner.canonicalize().map_err(err)?.to_string_lossy().to_lowercase()!=normalized {return Err("Runner folder changed.".into())}
 let output=run_setup(&folder,dest,false)?;
 let message=format!("{}\n{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
 let code=output.status.code().unwrap_or(-1);
 let log=parent.join(format!("vise-result-{:x}.log",Sha256::digest(normalized.as_bytes())));
 let saved=fs::write(&log,format!("{source}\nExit {code}\n{message}")).is_ok();
 let ok=output.status.success()&&required().iter().all(|f|fs::read(folder.join(f)).is_ok_and(|expected|fs::read(runner.join(f)).is_ok_and(|b|b==expected)));
 if ok && (!tequila || metadata(&runner)==(tag.to_string(),true)){
 fs::write(receipt,json!({"source":source,"digest":sha}).to_string()).map_err(err)?;
 return Ok(format!("{source} · Core files verified. Setup retained at {}",folder.display()))
 }
 let tail=message.lines().rev().filter(|l|!l.trim().is_empty()).take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
 Err(format!("{source} · Setup not verified (exit {code}). {}\n{tail}\n{}",if code==3{"Close the runner and game before retrying."}else if message.contains("volume label syntax"){ "Windows rejected the command path. Check the runner folder and installer log." }else{"Recheck the runner and review the installer log before retrying."},if saved{format!("Installer log: {}",log.display())}else{"Could not save installer log.".into()}))
 }).await.map_err(err)?
}

fn removal_target(runner: &Path, tag: &str) -> Result<String> {
    let dest = runner.to_str().ok_or("Unsupported runner path")?;
    if !runner.is_absolute()
        || dest.starts_with("\\\\")
        || dest.contains(['"', '%', '!', '&', '|', '^', '<', '>', '\r', '\n'])
        || crate::runner_name(runner).is_none()
    {
        return Err("Select a local runner without shell punctuation.".into());
    }
    if !current(runner, tag)? {
        return Err(
            "Removal needs a verified matching VISE release. Review the original publisher setup."
                .into(),
        );
    }
    Ok(dest.to_string())
}

#[tauri::command]
pub async fn uninstall_vise(app: AppHandle, runner: PathBuf) -> Result<String> {
    let parent = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    tauri::async_runtime::spawn_blocking(move||{
        let _guard=lock(&parent)?;
        let (source,asset)=dependency_zip("vise")?;
        let tag=source.split(" · ").nth(1).ok_or("Missing VISE version")?;
        let dest=removal_target(&runner,tag)?;
        let status=framework_status(runner.clone())?;
        let others=status["dependents"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        let digest=asset.digest.as_deref().and_then(|d|d.strip_prefix("sha256:")).ok_or("No published digest")?;
        if !parent.join("cache").join(format!("{digest}.zip")).is_file()&&!app.dialog().message("Download the official VISE ZIP for verification? Removal requires separate approval.").buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok("Canceled.".into())}
        let (_,files)=package(&parent,&asset)?;
        let folder=reusable(&parent,digest,files.clone())?;
        let message=format!("Remove {source} from {dest}?\n\nRun the verified publisher uninstaller. It can remove framework files and restore previous proxy DLLs. Dependent mods may stop loading.\nOther ASI plugins: {}\n\nClose the game and launcher and back up the runner first. This is outside ModVI undo.",if others.is_empty(){"none detected"}else{&others});
        if !app.dialog().message(message).buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok("Canceled. VISE was kept.".into())}
        let _manage=crate::install::manage::LOCK.try_lock().map_err(|_|"Another mod operation is running.")?;
        removal_target(&runner,tag)?;
        if !exact(&folder,&files){return Err("Installer changed. Review again.".into())}
        let normalized=runner.canonicalize().map_err(err)?.to_string_lossy().to_lowercase();
        let receipt=parent.join(format!("installed-{:x}.json",Sha256::digest(format!("{normalized}|{tag}").as_bytes())));
        let output=run_setup(&folder,&dest,true)?;
        if !output.status.success()||runner.join("vise_core.dll").try_exists().map_err(err)?||runner.join(".vise-install-manifest.json").try_exists().map_err(err)?{
            return Err(format!("VISE removal unconfirmed (exit {:?}). Close VODKA and review remaining files in Inventory.",output.status.code()))
        }
        if read_json(&receipt)["digest"]==digest {fs::remove_file(receipt).map_err(err)?;}
        Ok("VISE removed by the publisher. Review any remaining files in Inventory.".into())
    }).await.map_err(err)?
}
#[test]
fn refuse_unverified_removal() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("vodka.exe"), []).unwrap();
    assert!(removal_target(root.path(), "v1.1.0").is_err());
    fs::write(root.path().join("vise_core.dll"), b"changed").unwrap();
    assert!(removal_target(root.path(), "v1.1.0").is_err());
    assert!(root.path().join("vise_core.dll").exists());
}

#[tauri::command]
pub async fn review_vise_copies(app: AppHandle, runner: PathBuf) -> Result<String> {
    let parent = app
        .path()
        .app_local_data_dir()
        .map_err(err)?
        .join("installers");
    tauri::async_runtime::spawn_blocking(move||{
 let _guard=lock(&parent)?;
 let (source,asset)=dependency_zip("vise")?;
 let digest=asset.digest.as_deref().and_then(|s|s.strip_prefix("sha256:")).ok_or("No published digest")?;
 if !parent.join("cache").join(format!("{digest}.zip")).is_file()&&!app.dialog().message("Download the official ZIP to verify duplicate folders? Nothing will be removed without a separate confirmation.").buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok("Canceled.".into())}
 let (_,files)=package(&parent,&asset)?;
 let mut dirs=copies(&parent,&files)?;
 if dirs.len()<2{return Ok("No duplicate verified installer folders found.".into())}
 let manifest=read_json(&runner.join(".vise-install-manifest.json"));
 let keep=dirs.iter().position(|p|p.file_name().and_then(|s|s.to_str())==manifest["bundle_name"].as_str()).unwrap_or(dirs.len()-1);
 let retained=dirs.remove(keep);
 let paths=dirs.iter().map(|p|p.display().to_string()).collect::<Vec<_>>().join("\n");
 if !app.dialog().message(format!("{source}\nRemove these {} identical extracted copies permanently?\n{paths}\nKeep {}. No runner files will be removed.",dirs.len(),retained.display())).buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok("No copies removed.".into())}
 for d in &dirs{
 if !exact(d,&files){return Err("Bundle changed. Review again.".into())}
 for (name,_) in &files{
 let rel=name.split_once('/').ok_or("Unexpected bundle path")?.1;
 fs::remove_file(d.join(rel)).map_err(err)?;
 }
 for e in walkdir::WalkDir::new(d).contents_first(true).follow_root_links(false){
 let e=e.map_err(err)?;
 if e.file_type().is_dir(){fs::remove_dir(e.path()).map_err(err)?}
 }
 }
 Ok(format!("Removed {} verified duplicate folders. One copy retained.",dirs.len()))
 }).await.map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_and_recheck() -> Result<()> {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let files = vec![
            (
                "VISE-Runner-Bundle-1-windows-x64/Install-VISE.cmd".into(),
                vec![1],
            ),
            (
                "VISE-Runner-Bundle-1-windows-x64/vise_core.dll".into(),
                vec![2],
            ),
        ];
        let guard = lock(root)?;
        assert!(lock(root).is_err());
        drop(guard);
        let first = reusable(root, "abc", files.clone())?;
        assert_eq!(first, reusable(root, "abc", files.clone())?);
        fs::write(first.join("unexpected"), [5]).unwrap();
        assert!(reusable(root, "abc", files).is_err());
        fs::write(root.join("vodka.exe"), []).unwrap();
        let mut hashes = json!({});
        for f in required() {
            fs::write(root.join(f), b"test").unwrap();
            hashes[*f] = format!("{:x}", Sha256::digest(b"test")).into();
        }
        fs::write(root.join("vise-bundle.json"), r#"{"version":"1.1.0"}"#).unwrap();
        fs::write(
            root.join(".vise-install-manifest.json"),
            json!({"file_hashes":hashes}).to_string(),
        )
        .unwrap();
        assert!(current(root, "v1.1.0")?);
        assert!(current(root, "v1.2.0").is_ok_and(|done| !done));
        assert!(current(root, "v1.0.0").is_err());
        fs::rename(root.join("vodka.exe"), root.join("tequila.exe")).unwrap();
        fs::write(root.join("tequila-portable.txt"), []).unwrap();
        assert!(current(root, "v1.1.0")?);
        fs::write(root.join("xinput1_4.dll.off"), []).unwrap();
        assert!(current(root, "v1.1.0").is_err());
        fs::remove_file(root.join("xinput1_4.dll.off")).unwrap();
        fs::write(root.join("vise_core.dll"), b"edit").unwrap();
        assert!(current(root, "v1.1.0").is_err());
        Ok(())
    }
}
