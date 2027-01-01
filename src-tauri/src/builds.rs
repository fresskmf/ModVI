use super::*;

fn catalog(db: &Connection, m: &Mod) -> Result<Vec<(String, Version)>> {
    let family = group(m);
    let mut q = db
        .prepare("SELECT state FROM managed ORDER BY rowid DESC")
        .map_err(err)?;
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for row in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
        let mut lib: Library = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
        for item in lib.linked.remove(&family).unwrap_or_default() {
            if seen.insert(item.1.source.clone()) {
                out.push(item)
            }
        }
    }
    // Prefer this installation's snapshots, including its own configuration edits.
    for v in m.builds.iter().chain(m.fork.iter()) {
        if seen.insert(v.source.clone()) {
            out.push((m.dev.clone(), v.clone()))
        } else if let Some(item) = out.iter_mut().find(|i| i.1.source == v.source) {
            item.1 = v.clone()
        }
    }
    Ok(out)
}

pub(super) fn work_build(
    db: &Connection,
    library: &Path,
    root: &Path,
    mut lib: Library,
    action: &str,
    arg: Value,
) -> Result<Value> {
    let id = arg["id"].as_str().ok_or("Select a package")?;
    let key = root.to_string_lossy();
    let mut before = deployed(&lib.mods);
    let mut m = lib.mods.remove(id).ok_or("Package no longer available")?;
    let options = catalog(db, &m)?;
    let base = m
        .official
        .as_ref()
        .map(|v| &v.manifest)
        .unwrap_or(&m.manifest);
    if action == "buildOpen" {
        let dir = vault::builds_dir(library, base, id)?;
        let explorer = PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows folder missing")?)
            .join("explorer.exe");
        std::process::Command::new(explorer)
            .arg(dir)
            .spawn()
            .map_err(err)?;
        return Ok(Value::Null);
    }
    if action == "buildList" {
        let original = m.official.as_ref().map(|v| &v.source).unwrap_or(&m.source);
        return Ok(
            json!({"folder":vault::builds_dir(library,base,id).ok(),"original":original,"active":m.source,"dev":options.iter().find(|i|!i.0.is_empty()).map(|i|&i.0),
     "options":options.iter().map(|(_,v)|&v.source).collect::<Vec<_>>() }),
        );
    }
    if action == "buildLink" {
        let family = group(&m);
        let clean = link_output(db, library, id, &mut m, &arg)?;
        let items = lib.linked.entry(family).or_default();
        items.retain(|(_, v)| v.source != clean.source);
        items.insert(0, (m.dev.clone(), clean));
        lib.mods.insert(id.into(), m);
        deploy(db, root, &key, before, deployed(&lib.mods), &lib)?;
        return Ok(Value::Null);
    }
    if m.pin || m.next.is_some() || m.disabled || !m.parked.is_empty() {
        return Err("Enable the mod, unpin and discard staged updates before switching.".into());
    }
    let choice = arg["choice"].as_str().ok_or("Choose a build")?;
    if choice == m.source {
        return Err("Already active.".into());
    }
    let mut files = Vec::new();
    let old_source = m.source.clone();
    for (k, h) in &mut m.files {
        if config(k)
            && let Some(bytes) = read(root, k)?
            && digest(&bytes) != *h
        {
            *h = store(db, &bytes)?;
            before.insert(k.clone(), h.clone());
            files.push(format!("Save edited settings · {}", analysis::location(k)));
        }
    }
    checks(root, &m, true)?;
    let current = m.files.clone();
    if m.official.as_ref().is_some_and(|v| v.source == choice) {
        select_build(&mut m, &json!("official"))?;
    } else {
        let (dev, v) = options
            .into_iter()
            .find(|(_, v)| v.source == choice)
            .ok_or("Build unavailable")?;
        if !m.builds.iter().any(|b| b.source == choice) {
            if let Some(prev) = m.fork.replace(v)
                && !m.builds.iter().any(|b| b.source == prev.source)
            {
                m.builds.push(prev)
            }
            m.dev = dev;
            select_build(&mut m, &json!("fork"))?;
        } else {
            select_build(&mut m, &json!(choice))?
        }
    }
    for hash in m.files.values() {
        blob(db, hash)?;
    }
    layout(root, &m, false, Some(&current))?;
    for k in current
        .keys()
        .chain(m.files.keys())
        .collect::<BTreeSet<_>>()
    {
        if current.get(k) != m.files.get(k) {
            let verb = if !current.contains_key(k) {
                "Add"
            } else if !m.files.contains_key(k) {
                "Withdraw"
            } else {
                "Replace"
            };
            files.push(format!("{verb} · {}", analysis::location(k)));
        }
    }
    let mut extras = Files::new();
    // Generated sibling INIs are never adopted for uninstall. Snapshot only with explicit consent.
    if arg["settings"] == true {
        let claims = if tequila(root) {
            marketplace(root)?
        } else {
            BTreeSet::new()
        };
        for k in current.keys().filter(|k| m.files.contains_key(*k)) {
            let Some((base, ext)) = k.rsplit_once('.') else {
                continue;
            };
            if !matches!(ext.to_lowercase().as_str(), "asi" | "dll") {
                continue;
            }
            let ini = format!("{base}.ini");
            let rel = analysis::location(&ini);
            if current
                .keys()
                .chain(m.files.keys())
                .any(|f| f.eq_ignore_ascii_case(&ini))
            {
                continue;
            }
            if claims.contains(&rel.to_lowercase())
                || lib
                    .mods
                    .values()
                    .any(|other| other.files.keys().any(|f| f.eq_ignore_ascii_case(&ini)))
            {
                continue;
            }
            if let Some(bytes) = read(root, &ini)? {
                let hash = store(db, &bytes)?;
                let dest = m
                    .sidecars
                    .get(choice)
                    .and_then(|f| f.get(&ini))
                    .cloned()
                    .unwrap_or_else(|| hash.clone());
                files.push(format!(
                    "Save current and {} · {rel}",
                    if dest == hash {
                        "keep settings"
                    } else {
                        "restore saved settings"
                    }
                ));
                m.sidecars
                    .entry(old_source.clone())
                    .or_default()
                    .insert(ini.clone(), hash.clone());
                before.insert(ini.clone(), hash);
                extras.insert(ini, dest);
            }
        }
    }
    let token = digest(
        &serde_json::to_vec(&(&key, id, &old_source, choice, &before, &m.files, &extras))
            .map_err(err)?,
    );
    lib.mods.insert(id.into(), m);
    check_owners(&lib.mods)?;
    if action == "buildPreview" {
        return Ok(json!({"token":token,"files":files,"from":old_source}));
    }
    if action != "buildApply" || arg["token"] != token {
        return Err("Files or selection changed. Review again.".into());
    }
    lib.activity.insert(0,json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs(),"text":format!("{} · Switched to {}",lib.mods[id].name,choice)}));
    let mut after = deployed(&lib.mods);
    after.extend(extras);
    deploy(db, root, &key, before, after, &lib)?;
    Ok(Value::Null)
}
