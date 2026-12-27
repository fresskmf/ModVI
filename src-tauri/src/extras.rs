use super::*;
use std::process::{Command, Stdio};
fn seven() -> Result<Command> {
    for base in [
        std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("7-Zip/7z.exe")),
        std::env::var_os("USERPROFILE")
            .map(|p| PathBuf::from(p).join("scoop/apps/7zip/current/7z.exe")),
    ]
    .into_iter()
    .flatten()
    {
        if base.is_file() {
            let mut c = Command::new(base);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x08000000);
            }
            c.stdin(Stdio::null()).stderr(Stdio::null());
            return Ok(c);
        }
    }
    Err("Install 7-Zip in Program Files or via Scoop.".into())
}
fn pipe(mut cmd: Command, left: &mut u64) -> Result<Vec<u8>> {
    let mut child = cmd.stdout(Stdio::piped()).spawn().map_err(err)?;
    let bytes = take_file(child.stdout.take().unwrap(), left);
    if bytes.is_err() {
        let _ = child.kill();
    }
    if !child.wait().map_err(err)?.success() {
        return Err("Unreadable or protected archive.".into());
    }
    bytes
}
pub fn archive(src: &Path) -> Result<Payload> {
    if src.metadata().map_err(err)?.len() > LIMIT {
        return Err("Archive exceeds 256 MiB".into());
    }
    let mut cmd = seven()?;
    cmd.args(["l", "-slt", "-ba", "-sccUTF-8", "--"]).arg(src);
    let list = String::from_utf8(pipe(cmd, &mut 4194304)?)
        .map_err(err)?
        .replace('\r', "");
    let mut files = vec![];
    let mut left = LIMIT;
    for (index, entry) in list.trim().split("\n\n").enumerate() {
        if index >= MAX {
            return Err("Too many entries".into());
        }
        let field = |key: &str| entry.lines().find_map(|line| line.strip_prefix(key));
        if field("Folder = ") == Some("+")
            || field("Attributes = ").is_some_and(|v| v.starts_with('D'))
        {
            continue;
        }
        let rel = field("Path = ").ok_or("No file path")?;
        let name = rel.replace('\\', "/");
        valid(&name)?;
        if name.starts_with('@')
            || field("Symbolic Link = ").is_some()
            || field("Hard Link = ").is_some()
        {
            return Err("Unsupported link or filename".into());
        }
        let size = field("Size = ")
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or("Missing size")?;
        if size > left {
            return Err("Expanded archive exceeds 256 MiB".into());
        }
        let mut cmd = seven()?;
        cmd.args(["x", "-so", "-spd", "--"]).arg(src).arg(rel);
        let bytes = pipe(cmd, &mut left)?;
        if bytes.len() as u64 != size {
            return Err(format!("Size mismatch for {name}"));
        }
        files.push((name, bytes));
    }
    Ok(files)
}
pub fn recipe(files: Payload, prefix: &str) -> Result<Payload> {
    let p = prefix.trim().trim_matches('/');
    if p.is_empty() {
        return Ok(files);
    }
    valid(p)?;
    let start = format!("{p}/");
    Ok(files
        .into_iter()
        .filter_map(|(path, b)| path.strip_prefix(&start).map(|s| (s.to_string(), b)))
        .collect())
}
#[tauri::command]
pub async fn drop_package(
    state: tauri::State<'_, Pending>,
    runner: PathBuf,
    library: PathBuf,
    path: PathBuf,
    prefix: String,
) -> Result<Preview> {
    let source = path
        .file_name()
        .ok_or("Drop one archive or folder")?
        .to_string_lossy()
        .to_string();
    let files = tauri::async_runtime::spawn_blocking(move || local(&path))
        .await
        .map_err(err)??;
    prepare_plan(
        &state,
        runner,
        library,
        source,
        files,
        &prefix,
        "",
        &[],
        &[],
    )
}
pub(crate) fn required(vise: bool) -> &'static [&'static str] {
    if vise {
        &["vise_core.dll", "xinput1_4.dll", "ViceHook.dll"]
    } else {
        &[
            "plugins/modmee.asi",
            "plugins/modmee_core/modmee_core.dll",
            "plugins/modmee_core/modmee_garment.exe",
        ]
    }
}
pub(crate) fn presence(root: &Path, vise: bool) -> Vec<String> {
    required(vise)
        .iter()
        .filter(|f| !root.join(f).is_file())
        .map(|f| f.to_string())
        .collect()
}
#[tauri::command]
pub async fn guide(app: tauri::AppHandle, kind: String, runner: PathBuf) -> Result<String> {
    if kind == "check" {
        let mut lines = vec![];
        for (name, vise) in [("VISE", true), ("Modmee", false)] {
            let missing = presence(&runner, vise);
            lines.push(if missing.is_empty() {
                format!("{name} · expected files present. Verify version separately.")
            } else {
                format!("{name} · missing or disabled: {}", missing.join(", "))
            })
        }
        return Ok(lines.join("\n"));
    }
    if kind == "vise" || kind == "modmee" {
        let url = if kind == "vise" {
            "https://github.com/letilav0/VISE/releases"
        } else {
            "https://github.com/Modmee/modmee-character-editor/releases"
        };
        Command::new(
            PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows not found")?)
                .join("explorer.exe"),
        )
        .arg(url)
        .spawn()
        .map_err(err)?;
        return Ok(
            "Opened official releases. Download and extract the trusted package separately.".into(),
        );
    }
    if !presence(&runner, true).is_empty() {
        return Err(
            "VISE files missing or disabled. Check the selected runner and install VISE first."
                .into(),
        );
    }
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Modmee Setup", &["exe"])
        .blocking_pick_file()
    else {
        return Err("Setup canceled.".into());
    };
    let file = file.into_path().map_err(err)?;
    if file.file_name().and_then(|s| s.to_str()) != Some("Install Modmee.exe") {
        return Err("Choose Install Modmee.exe from the extracted folder.".into());
    }
    let base = file.parent().unwrap();
    let payload = base.join("payload/editor/plugins");
    if !payload.is_dir() {
        return Err("Missing payload/editor/plugins. Extract the whole Universal ZIP.".into());
    }
    let files = local(&payload)?;
    let matches = || {
        required(false).iter().all(|p| {
            files.iter().any(|(f, b)| {
                Some(f.as_str()) == p.strip_prefix("plugins/")
                    && fs::read(runner.join(p)).is_ok_and(|x| x == *b)
            })
        })
    };
    let before = matches();
    if !app.dialog().message(format!("Run {}? Only continue if you trust this external installer. Close VODKA first. Confirm the VISE destination. ModVI cannot undo external changes.",file.display())).buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel).blocking_show(){return Err("Setup canceled.".into())}
    let status = Command::new(&file)
        .current_dir(base)
        .status()
        .map_err(err)?;
    Ok(if status.success() && !before && matches() {
        "All required Modmee binaries now match. Verify with F5 in game."
    } else {
        "Update unconfirmed. Check the VISE directory and installer log."
    }
    .into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        let p = recipe(
            vec![("bin/a.dll".into(), vec![1]), ("src/a".into(), vec![])],
            "bin",
        )
        .unwrap();
        assert_eq!(p[0].0, "a.dll");
        assert_eq!(p.len(), 1)
    }
    #[test]
    fn real_seven_zip() {
        let Ok(mut cmd) = seven() else { return };
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("test.7z");
        fs::write(temp.path().join("test.dll"), b"fixture").unwrap();
        assert!(
            cmd.current_dir(temp.path())
                .args(["a", "test.7z", "test.dll"])
                .stdout(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(archive(&path).unwrap()[0].1, b"fixture")
    }
}
