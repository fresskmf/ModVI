use crate::install::{self, analysis};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

pub struct Claim {
    pub name: String,
    pub framework: bool,
    pub hash: String,
}
pub type Claims = BTreeMap<String, Claim>;
pub fn frameworks(root: &Path) -> Claims {
    let mut claims = Claims::new();
    for (name, file) in [("VISE", ".vise-install-manifest.json")] {
        let path = root.join(file);
        if !fs::symlink_metadata(&path)
            .is_ok_and(|m| m.is_file() && !install::linked(&m) && m.len() <= 1048576)
        {
            continue;
        }
        let Some(doc) = fs::File::open(path)
            .ok()
            .and_then(|f| serde_json::from_reader::<_, Value>(f.take(1048576)).ok())
        else {
            continue;
        };
        let Some(paths) = doc["installed_files"].as_array() else {
            continue;
        };
        for raw in paths.iter().filter_map(Value::as_str) {
            let path = raw.replace('\\', "/").to_lowercase();
            if !(path.starts_with("mods/")
                || path.starts_with("plugins/")
                || path.starts_with("scripts/"))
                || path.contains(':')
                || path.split('/').any(|s| matches!(s, "" | "." | ".."))
            {
                continue;
            }
            let Some(hash) = doc["file_hashes"][raw]
                .as_str()
                .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            else {
                continue;
            };
            claims.insert(
                path,
                Claim {
                    name: name.into(),
                    framework: true,
                    hash: hash.into(),
                },
            );
        }
    }
    claims
}
pub fn load(root: &Path, db: &rusqlite::Connection) -> Result<Claims, String> {
    let mut claims = frameworks(root);
    for (key, name, hash) in install::assisted::tracked(db, root)? {
        claims
            .entry(analysis::location(&key).to_lowercase())
            .or_insert(Claim {
                name,
                framework: false,
                hash,
            });
    }
    Ok(claims)
}
pub fn matches(path: &Path, claim: &Claim) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).is_ok()
        && format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&claim.hash)
}
pub fn protect<'a>(claims: &Claims, keys: impl Iterator<Item = &'a String>) -> Result<(), String> {
    for key in keys {
        let path = analysis::location(key).to_lowercase();
        if let Some(c) = claims.get(&path) {
            return Err(format!(
                "{path} is also recorded by {}. Review ownership in Inventory before removing mods.",
                c.name
            ));
        }
    }
    Ok(())
}
#[test]
#[ignore = "Read-only inventory check on a runner with VISE installed"]
fn installed_framework_inventory() {
    let root = std::env::var_os("MODVI_VISE_RUNNER").expect("Set MODVI_VISE_RUNNER");
    let root = Path::new(&root);
    let entries = crate::scan(root).unwrap();
    let mut count = 0;
    for e in entries.iter().filter(|e| e.framework && e.kind == "ASI") {
        assert_eq!(e.owner.as_deref(), Some("VISE"));
        assert_eq!(e.verified, Some(true), "{}", e.path);
        println!("Verified {}", e.path);
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn manifest_ownership() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("vodka.exe"), []).unwrap();
    fs::create_dir(root.join("plugins")).unwrap();
    let file = root.join("plugins/example.asi");
    fs::write(&file, b"original").unwrap();
    fs::write(root.join("plugins/vise-luau.asi"), b"unknown").unwrap();
    let hash = format!("{:x}", Sha256::digest(b"original"));
    fs::write(
        root.join(".vise-install-manifest.json"),
        serde_json::json!({
            "installed_files":["Plugins/Example.asi","plugins/../other.asi"],
            "file_hashes":{"Plugins/Example.asi":hash,"plugins/../other.asi":hash}
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(frameworks(root).len(), 1);
    let scan = crate::scan(root).unwrap();
    let entry = scan.iter().find(|e| e.framework).unwrap();
    assert_eq!(entry.owner.as_deref(), Some("VISE"));
    assert_eq!(entry.verified, Some(true));
    assert!(scan.iter().any(|e| e.owner.is_none()));
    fs::write(file, b"edited").unwrap();
    assert!(
        crate::scan(root)
            .unwrap()
            .iter()
            .any(|e| e.framework && e.verified == Some(false))
    );
    assert!(
        protect(
            &frameworks(root),
            [":plugins/example.asi".to_string()].iter()
        )
        .is_err()
    );
}
