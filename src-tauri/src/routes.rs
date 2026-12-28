use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    version: String,
    #[serde(default)]
    dependencies: Vec<String>,
    files: BTreeMap<String, String>,
}

type Routes = BTreeMap<String, String>;

fn runtime(f: &str) -> bool {
    let s = f.to_ascii_lowercase();
    (analysis::script_file(&s) || s.ends_with(".asi") || s.ends_with(".dll"))
        && !s
            .split('/')
            .any(|p| matches!(p, "tests" | "test.lua" | "test.luau"))
}

fn add(routes: &mut Routes, f: &str, path: &str) -> Result<()> {
    valid(path)?;
    let (dir, rel) = path
        .split_once('/')
        .ok_or("Expected a destination folder and file")?;
    let ext = |s: &str| {
        s.rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default()
    };
    let executable = runtime(f);
    if rel
        .rsplit('/')
        .next()
        .unwrap()
        .eq_ignore_ascii_case("mod.json")
        || ext(f) != ext(rel)
        || !(executable
            || manage::config(f)
            || matches!(vault::category(f), "Asset")
            || ext(f) == "txt")
        || (analysis::script_file(f) && !executable)
        || vault::archived(f)
        || f.rsplit('/')
            .next()
            .unwrap()
            .eq_ignore_ascii_case("modvi.toml")
        || (executable && (analysis::script_file(f) != (dir == "scripts")))
    {
        return Err(format!("Unsupported mapping: {f} → {path}"));
    }
    let key = match dir {
        "mods" => rel.into(),
        "plugins" | "scripts" => format!(":{path}"),
        _ => return Err("Use only mods/, plugins/ or scripts/ in modvi.toml.".into()),
    };
    analysis::validate_key(&key)?;
    routes.insert(f.into(), key);
    Ok(())
}

// Only accept literal, file-specific destinations in bundled instructions.
// Never use arbitrary paths, commands or links from prose.
fn suggested_dirs(files: &Payload) -> Result<BTreeMap<String, String>> {
    let mut dirs = BTreeMap::new();
    let mut budget = 1048576;
    for (path, b) in files {
        if !instruction(path) || b.len() > budget {
            continue;
        }
        budget -= b.len();
        let Ok(text) = std::str::from_utf8(b) else {
            continue;
        };
        for line in text.lines().take(5000).filter(|l| l.len() < 600) {
            let line = line
                .to_ascii_lowercase()
                .replace('\\', "/")
                .replace(['*', '\x60'], "");
            if [
                "don't", " not ", "never ", "avoid ", "remove ", "delete ", " or ",
            ]
            .iter()
            .any(|term| line.contains(term))
            {
                continue;
            }
            let words = line.split_whitespace().collect::<Vec<_>>();
            for triple in words.windows(3) {
                let file = triple[0];
                if !file.ends_with(".asi") || !matches!(triple[1], "in" | "into" | "to" | "under") {
                    continue;
                }
                let dir = triple[2]
                    .trim_end_matches(['/', ',', '.', ';', ':'])
                    .rsplit('/')
                    .next()
                    .unwrap();
                if matches!(dir, "plugins" | "mods")
                    && dirs
                        .insert(file.to_owned(), dir.to_owned())
                        .is_some_and(|d| d != dir)
                {
                    return Err(format!(
                        "Conflicting instructions for {file}. Supply a layout recipe or modvi.toml."
                    ));
                }
            }
        }
    }
    Ok(dirs)
}
fn instruction(f: &str) -> bool {
    let name = f.rsplit('/').next().unwrap().to_ascii_lowercase();
    matches!(
        name.split('.').next(),
        Some("install" | "readme" | "installation" | "requirements" | "dependencies")
    ) && matches!(
        name.rsplit('.').next(),
        Some("txt" | "md" | "markdown" | "rst" | "readme" | "install")
    )
}
fn docs(files: &Payload, a: &mut analysis::Analysis) {
    let mut budget = 1024 * 1024;
    for (f, b) in files {
        if analysis::support_path(f)
            || !instruction(f)
            || b.len() > budget
            || a.documents.len() >= 12
        {
            continue;
        }
        if let Ok(text) = std::str::from_utf8(b) {
            budget -= b.len();
            a.documents.push(f.clone());
            crate::github::dependencies::collect(text, f, &mut a.evidence);
        }
    }
}

pub fn inspect(files: &Payload, source: &str) -> Result<(analysis::Analysis, Option<Routes>)> {
    let mut a = analysis::Analysis::default();
    let mut routes = Routes::new();
    let mut manifests = files.iter().filter(|(f, _)| {
        !analysis::support_path(f)
            && f.rsplit('/')
                .next()
                .unwrap()
                .eq_ignore_ascii_case("modvi.toml")
    });
    let declaration = manifests.next();
    if manifests.next().is_some() {
        return Err("Multiple manifests. Select one package folder.".into());
    }
    let recipe = files
        .iter()
        .any(|(f, _)| f.eq_ignore_ascii_case("modvi-recipe.json"));
    if !recipe && declaration.is_none() {
        if let Some(mut setup) = analysis::assisted_bundle(files)? {
            docs(files, &mut setup);
            return Ok((setup, None));
        }
        if files
            .iter()
            .any(|(p, _)| p.to_ascii_lowercase().ends_with(".so"))
            && !files
                .iter()
                .any(|(p, _)| runtime(p) || analysis::is_setup(p))
        {
            return Err("Linux shared library (.so) detected. Choose the Windows release ZIP for this runner.".into());
        }
    }
    if let Some((path, b)) = declaration {
        if b.len() > 65536 {
            return Err("modvi.toml exceeds 64 KiB.".into());
        }
        let d: Declaration = toml::from_str(std::str::from_utf8(b).map_err(err)?)
            .map_err(|e| format!("Invalid modvi.toml: {e}"))?;
        if d.version.trim().is_empty()
            || d.version.len() > 64
            || d.version.chars().any(char::is_control)
            || d.files.is_empty()
        {
            return Err("Expected a version and [files] in modvi.toml.".into());
        }
        let base = &path[..path.rfind('/').map_or(0, |i| i + 1)];
        for (name, dst) in d.files {
            package_path(&name)?;
            let f = format!("{base}{name}");
            if !files.iter().any(|(p, _)| *p == f) {
                return Err(format!("Missing manifest file: {f}"));
            }
            add(&mut routes, &f, &dst)?;
        }
        for dep in d.dependencies {
            if dep.trim().is_empty() || dep.len() > 80 || dep.chars().any(char::is_control) {
                return Err("Invalid dependency name".into());
            }
            let name = match dep.to_ascii_lowercase().as_str() {
                "vise" => "VISE",
                "vicehook" => "ViceHook",
                "native mods" => "Native mods",
                "vise-luau.asi" => "vise-luau.asi",
                _ => &dep,
            };
            a.evidence.push(
                serde_json::json!({"origin":"modvi.toml","kind":"Required","name":name,"line":dep}),
            );
        }
        a.version = d.version;
        a.reason = format!(
            "modvi.toml · {} · Review the declared file destinations.",
            a.version
        );
    } else if !recipe && infer(files, &mut routes)? {
        a.reason="Package layout detected. Verify the destination of each file. Unmapped files stay in the library.".into();
    } else {
        let mut a = analysis::inspect(files, source)?;
        docs(files, &mut a);
        return Ok((a, None));
    }
    a.installers = files
        .iter()
        .filter(|(f, _)| !analysis::support_path(f) && analysis::is_setup(f))
        .map(|(f, _)| f.clone())
        .collect();
    a.script = routes
        .values()
        .any(|k| k.starts_with(":scripts/") && analysis::script_file(k));
    a.plugin = routes.values().any(|k| k.starts_with(":plugins/"));
    a.requires_vise = a.script || a.plugin || a.evidence.iter().any(|e| e["name"] == "VISE");
    docs(files, &mut a);
    Ok((a, Some(routes)))
}

// Strip a common packaging wrapper, preserving explicit runner directories.
fn infer(files: &Payload, routes: &mut Routes) -> Result<bool> {
    let entries: Vec<_> = files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| runtime(p))
        .collect();
    let scripts = entries.iter().any(|p| analysis::script_file(p));
    let binary = entries.iter().any(|p| !analysis::script_file(p));
    let explicit = |p: &str| p.split('/').any(|s| s.eq_ignore_ascii_case("plugins"));
    let mods = entries
        .iter()
        .any(|p| p.split('/').any(|s| s.eq_ignore_ascii_case("mods")));
    let roots = entries.iter().filter(|p| !p.contains('/')).count();
    let hints = match suggested_dirs(files) {
        Ok(dirs) => dirs,
        // A loose ASI has a review-time chooser. Do not reject that preview
        // when two instruction files disagree, or override an explicit root.
        Err(_)
            if entries.len() == 1
                && entries[0].to_ascii_lowercase().ends_with(".asi")
                && (mods
                    || explicit(entries[0])
                    || files.iter().all(|(p, _)| {
                        p == entries[0]
                            || vault::archived(p)
                            || (manage::config(p)
                                && p.rsplit_once('.').map(|x| x.0)
                                    == entries[0].rsplit_once('.').map(|x| x.0))
                    })) =>
        {
            BTreeMap::new()
        }
        Err(e) => return Err(e),
    };
    let guided = entries
        .iter()
        .any(|p| !p.contains('/') && hints.contains_key(&p.to_ascii_lowercase()));
    if !(guided || scripts && binary || (mods || roots > 0) && entries.iter().any(|p| explicit(p)))
    {
        return Ok(false);
    }
    let mut base = "";
    while let Some((part, _)) = entries[0][base.len()..].split_once('/') {
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "scripts" | "plugins" | "mods"
        ) {
            break;
        }
        let candidate = &entries[0][..base.len() + part.len() + 1];
        if !entries.iter().all(|p| p.starts_with(candidate)) {
            break;
        }
        base = candidate;
    }
    for (f, _) in files {
        let Some(rel) = f.strip_prefix(base) else {
            continue;
        };
        if vault::archived(f) || f.eq_ignore_ascii_case("modvi-recipe.json") {
            continue;
        }
        let lower = rel.to_ascii_lowercase();
        let dir = lower.split('/').next().unwrap();
        if matches!(dir, "mods" | "plugins" | "scripts") && rel.contains('/') {
            if !runtime(f) && analysis::script_file(f) {
                continue;
            }
            if runtime(f)
                || manage::config(f)
                || vault::category(f) == "Asset"
                || lower.ends_with(".txt")
            {
                add(routes, f, &format!("{dir}/{}", &rel[dir.len() + 1..]))?;
            }
        } else if runtime(f) {
            if rel.contains('/') {
                return Err(format!(
                    "Ambiguous location for {f}. Choose a package root or supply modvi.toml."
                ));
            }
            let dest = if analysis::script_file(f) {
                "scripts"
            } else if lower.ends_with(".asi") {
                hints.get(&lower).map(String::as_str).unwrap_or("plugins")
            } else {
                "mods"
            };
            add(routes, f, &format!("{dest}/{rel}"))?;
        }
    }
    // Only associate loose settings when exactly one matching entry point exists.
    for (f, _) in files {
        if !manage::config(f) || routes.contains_key(f) {
            continue;
        }
        let Some(rel) = f.strip_prefix(base) else {
            continue;
        };
        if rel.contains('/') {
            continue;
        }
        let stem = rel.rsplit_once('.').unwrap().0;
        let dirs = routes
            .iter()
            .filter(|(p, _)| {
                runtime(p)
                    && p.rsplit('/')
                        .next()
                        .unwrap()
                        .rsplit_once('.')
                        .unwrap()
                        .0
                        .eq_ignore_ascii_case(stem)
            })
            .map(|(_, k)| analysis::location(k).split('/').next().unwrap().to_owned())
            .collect::<BTreeSet<_>>();
        if dirs.len() == 1 {
            add(routes, f, &format!("{}/{rel}", dirs.first().unwrap()))?
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_precedence_and_validation() {
        let plan = |text: &str| {
            vault::plan(
                "sample.zip",
                &vec![
                    ("pkg/modvi.toml".into(), text.as_bytes().to_vec()),
                    ("pkg/modvi-recipe.json".into(), b"{}".to_vec()),
                    ("pkg/runtime/foo.asi".into(), vec![1]),
                    ("pkg/demo.lua".into(), vec![2]),
                    ("pkg/other.asi".into(), vec![3]),
                    ("pkg/setup.exe".into(), vec![4]),
                ],
                "",
                "",
                &[],
                &[],
            )
        };
        let text = r#"version="1.2"
dependencies=["VISE","Other plugin"]
[files]
"runtime/foo.asi"="plugins/foo.asi"
"demo.lua"="scripts/demo.lua""#;
        let (manifest, data) = plan(text).unwrap();
        assert_eq!(manifest.analysis.version, "1.2");
        assert_eq!(manifest.analysis.evidence.len(), 2);
        assert_eq!(data.len(), 2);
        for bad in [
            "../foo.asi",
            "mods/../foo.asi",
            "/foo.asi",
            "plugins/foo.exe",
            "scripts/foo.asi",
            "plugins/CON.asi",
        ] {
            assert!(plan(&text.replace("plugins/foo.asi", bad)).is_err());
        }
        assert!(plan(&format!("{text}\n\"other.asi\"=\"plugins/FOO.asi\"")).is_err());
        assert!(plan(&format!("{text}\n\"setup.exe\"=\"plugins/setup.exe\"")).is_err());
        assert!(plan(&text.replace("runtime/foo.asi", "missing.asi")).is_err());
    }
    #[test]
    fn documented_plugin_destination() {
        let files = vec![
            ("demo.asi".into(), vec![1]),
            (
                "INSTALL.txt".into(),
                b"Copy demo.asi into plugins. Requires VISE.".to_vec(),
            ),
        ];
        let (m, data) = vault::plan("demo", &files, "", "", &[], &[]).unwrap();
        assert_eq!(data[0].0, ":plugins/demo.asi");
        assert_eq!(m.analysis.evidence[0]["name"], "VISE");
    }
    #[test]
    fn wrapped_multi_root() {
        let files = [
            "pkg/mods/demo.dll",
            "pkg/scripts/S.lua",
            "pkg/plugins/X.asi",
            "pkg/plugins/X.ini",
            "pkg/scripts/lib/data.json",
            "pkg/README.md",
        ]
        .into_iter()
        .map(|p| (p.to_string(), vec![1]))
        .collect();
        let (_, data) = vault::plan("demo", &files, "", "", &[], &[]).unwrap();
        assert_eq!(
            data.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            [
                "demo.dll",
                ":scripts/S.lua",
                ":plugins/X.asi",
                ":plugins/X.ini",
                ":scripts/lib/data.json"
            ]
        );
    }
}
