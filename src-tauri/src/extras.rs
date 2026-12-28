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
        package_path(&name)?;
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
    package_path(p)?;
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
pub(crate) fn required() -> &'static [&'static str] {
    &["vise_core.dll", "xinput1_4.dll", "ViceHook.dll"]
}
pub(crate) fn presence(root: &Path) -> Vec<String> {
    required()
        .iter()
        .filter(|f| !root.join(f).is_file())
        .map(|f| f.to_string())
        .collect()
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
