use super::*;
use serde_json::{Value, json};
pub(crate) fn collect(text: &str, origin: &str, out: &mut Vec<Value>) {
    collect_requirements(text, origin, out);
    for line in text.lines().take(5000).filter(|l| l.len() < 600) {
        if out.len() >= 48 {
            break;
        }
        // Expose literal installation evidence for review. Only the two
        // validated loader roots can be requested by the preview.
        let lower = line.to_ascii_lowercase();
        if lower.contains(".asi")
            && (lower.contains("plugins") || lower.contains("mods"))
            && ["copy ", "extract ", "place ", "put ", "move ", "install "]
                .iter()
                .any(|verb| lower.contains(verb))
            && !(lower.contains("vicehook") && lower.contains("vise"))
        {
            out.push(json!({"origin":origin,"line":line,"kind":"Destination","name":"ASI"}));
        }

        if lower.contains("vise")
            && (lower.contains("minimum") || lower.contains("recommended"))
            && lower.contains('+')
        {
            out.push(json!({"origin":origin,"line":line,"kind":"Version","name":"VISE"}));
        }
    }
}
fn collect_requirements(text: &str, origin: &str, out: &mut Vec<Value>) {
    let mut requirements = false;
    for raw in text.lines().take(5000) {
        if out.len() >= 36 {
            break;
        }
        let line = raw.trim();
        if line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim().to_ascii_lowercase();
            requirements = matches!(
                heading.as_str(),
                "requirements"
                    | "dependencies"
                    | "prerequisites"
                    | "what you need"
                    | "required mods"
            );
            continue;
        }
        if line.is_empty() || line.len() > 600 {
            continue;
        }
        let cleaned = line
            .to_lowercase()
            .replace('’', "'")
            .replace(['*', '`', '_'], "");
        let mut plain = cleaned.as_str();
        let mut flattened = String::new();
        while let Some((left, rest)) = plain.split_once("](") {
            flattened.push_str(left);
            let Some((_, tail)) = rest.split_once(')') else {
                break;
            };
            plain = tail;
        }
        flattened.push_str(plain);
        let words = flattened
            .split(|c: char| !c.is_ascii_alphanumeric())
            .collect::<Vec<_>>();
        if words.contains(&"vise")
            && words.contains(&"vicehook")
            && ![
                "not",
                "never",
                "without",
                "don't",
                "doesn't",
                "no",
                "avoid",
                "instead",
                "incompatible",
            ]
            .iter()
            .any(|w| flattened.split_whitespace().any(|v| v == *w))
            && ([
                "vise or vicehook",
                "vicehook or vise",
                "vise / vicehook",
                "vicehook / vise",
                "vicehook/vise",
                "vise/vicehook",
            ]
            .iter()
            .any(|s| flattened.contains(s))
                || (words.contains(&"plugins")
                    && words.contains(&"mods")
                    && words.contains(&"asi")))
        {
            out.push(json!({"origin":origin,"line":line,"kind":"Alternative","name":"ASI loader"}));
            continue;
        }
        for clause in flattened
            .split(['.', ';', '!', '?', ','])
            .flat_map(|part| part.split(" but "))
        {
            let words = clause
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            let phrase = words.join(" ");
            let has = |choices: &[&str]| choices.iter().any(|s| phrase.contains(s));
            for (needle, label) in [
                ("vise", "VISE"),
                ("vicehook", "ViceHook"),
                ("native mods", "Native mods"),
            ] {
                if !(format!(" {phrase} ")).contains(&format!(" {needle} ")) {
                    continue;
                }
                let kind = if has(&[
                    "don't need",
                    "doesn't need",
                    "doesn't require",
                    "don't require",
                    "does not require",
                    "do not require",
                    "not required",
                    "not needed",
                    "no need for",
                    "without the need",
                    "do not need",
                    "does not need",
                ]) || phrase == format!("no {needle}")
                    || phrase.contains(&format!("no {needle} required"))
                {
                    "Not required"
                } else if has(&["optional", "recommended", "not mandatory"]) {
                    "Optional"
                } else if has(&[
                    " not ",
                    "never ",
                    "without ",
                    "instead of",
                    " or ",
                    "if you",
                    "unless ",
                    "no longer",
                    "do not ",
                    "don't ",
                ]) {
                    continue;
                } else if words.iter().any(|s| {
                    matches!(
                        *s,
                        "requires" | "require" | "required" | "needs" | "need" | "must"
                    )
                }) || phrase.contains(&format!("install {needle}"))
                    || phrase.contains(&format!("enable {needle}"))
                    || phrase.contains(&format!("turn on {needle}"))
                    || (requirements && phrase == needle)
                {
                    "Required"
                } else {
                    continue;
                };
                if !out
                    .iter()
                    .any(|x| x["name"] == label && x["kind"] == kind && x["origin"] == origin)
                {
                    out.push(json!({"name":label,"kind":kind,"origin":origin,"line":line}));
                }
            }
        }
        if requirements
            && line.len() < 220
            && !out.iter().any(|x| x["line"] == line)
            && out.iter().filter(|x| x["kind"] == "Review").count() < 6
        {
            out.push(
                json!({"name":"Other instructions","kind":"Review","origin":origin,"line":line}),
            );
        }
    }
}

fn docs(link: &str, tag: &str) -> Result<Value> {
    let ep = endpoint(link)?;
    let url = ep
        .strip_suffix("/releases/latest")
        .ok_or("Use a repository link")?;
    if tag.is_empty()
        || tag.len() > 128
        || tag.contains(['#', '?', '\\'])
        || tag.split('/').any(|v| matches!(v, "." | ".." | ""))
    {
        return Err("No supported release tag".into());
    }
    let c = client()?;
    let mut evidence = vec![];
    let mut errors = vec![];
    let mut sources = vec![];
    let mut readme = Url::parse(&format!("{url}/readme")).map_err(err)?;
    readme.query_pairs_mut().append_pair("ref", tag);
    let mut notes = Url::parse(&format!("{url}/releases/tags")).map_err(err)?;
    notes
        .path_segments_mut()
        .map_err(|_| "Invalid tag")?
        .push(tag);
    for (name, request) in [
        (
            "README",
            c.get(readme)
                .header("Accept", "application/vnd.github.raw+json"),
        ),
        ("Release notes", c.get(notes)),
    ] {
        let fetch = || -> Result<String> {
            let res = request
                .timeout(Duration::from_secs(12))
                .send()
                .map_err(|_| "Connection failed")?;
            if res.status().as_u16() != 200 {
                return Err(format!("HTTP {}", res.status().as_u16()));
            }
            let mut data = vec![];
            res.take(1048577).read_to_end(&mut data).map_err(err)?;
            if data.len() > 1048576 {
                return Err("Document too large".into());
            }
            if name == "Release notes" {
                let doc: Value = serde_json::from_slice(&data).map_err(err)?;
                if doc["tag_name"] != tag {
                    return Err("Release tag mismatch".into());
                }
                Ok(doc["body"].as_str().unwrap_or_default().into())
            } else {
                String::from_utf8(data).map_err(err)
            }
        };
        match fetch() {
            Ok(body) => {
                sources.push(name);
                collect(&body, name, &mut evidence)
            }
            Err(e) => errors.push(format!("{name} · {e}")),
        }
    }
    Ok(json!({"evidence":evidence,"errors":errors,"sources":sources}))
}

#[tauri::command]
pub async fn dependency_docs(link: String, tag: String) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || docs(&link, &tag))
        .await
        .map_err(err)?
}

#[test]
fn distinguish_negative_optional_and_ambiguous() {
    let mut e = vec![];
    collect(
        "You don’t need ViceHook or VISE.\nTurn on **Native mods**.\nUsing VISE?\nNo longer requires VISE.\nVISE is optional.\nRequires [VISE](https://github.com/example/tool).",
        "README",
        &mut e,
    );
    assert_eq!(e.len(), 5, "{e:?}");
    assert_eq!(e[0]["kind"], "Not required");
    assert_eq!(e[1]["kind"], "Not required");
    assert_eq!(e[2]["kind"], "Required");
    assert_eq!(e[3]["kind"], "Optional");
    assert_eq!(e[4]["kind"], "Required");
}
#[cfg(test)]
#[test]
#[ignore = "Requires an installed runner and a public GitHub release. Read only."]
fn live_evidence_and_guard() {
    let root = PathBuf::from(std::env::var("MODVI_CHECK_ROOT").unwrap());
    let status = framework_status(root.clone()).unwrap();
    let t = status["installed"].as_str().unwrap();
    assert!(super::vise::current(&root, t).unwrap());
    println!("Same-version setup blocked: {t}");
    let report = docs(
        &std::env::var("MODVI_CHECK_REPO").unwrap(),
        &std::env::var("MODVI_CHECK_TAG").unwrap(),
    )
    .unwrap();
    println!("Evidence {report}");
    assert!(!report["evidence"].as_array().unwrap().is_empty());
}

#[test]
fn loader_alternatives() {
    for line in [
        "Requires ViceHook OR VISE.",
        "With ViceHook put Mod.asi into mods. With VISE use plugins.",
    ] {
        let mut output = vec![];
        collect(line, "README", &mut output);
        assert_eq!(output.len(), 1);
        assert_eq!(output[0]["kind"], "Alternative");
    }
}

#[test]
#[ignore = "Read the selected tagged GitHub README and release notes"]
fn tagged_destinations() {
    let d = docs(
        &std::env::var("MODVI_TEST_REPO").unwrap(),
        &std::env::var("MODVI_OLD_TAG").unwrap(),
    )
    .unwrap();
    println!("Evidence {d}");
    assert!(
        d["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "Destination")
    );
}
