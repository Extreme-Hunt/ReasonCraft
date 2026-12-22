//! Every bundled dictionary comes with its licence: whole in the app, which
//! every package holds, and named in THIRD-PARTY.md, which the packages
//! carry beside it.

use std::path::{Path, PathBuf};

use reasoncraft::shell::about::licences::BUNDLED;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_dictionary_comes_with_its_licence() {
    let dicts = root().join("crates/reasoncraft_spell/dict");
    let notices = read(&root().join("THIRD-PARTY.md"));
    let sums = read(&dicts.join("SHA256SUMS"));
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dicts).unwrap() {
        let entry = entry.unwrap();
        if !entry.file_type().unwrap().is_dir() {
            continue;
        }
        let name = entry.file_name().into_string().unwrap();
        let licence = read(&entry.path().join("LICENSE"));
        let shown = BUNDLED.iter().any(|(_, text)| *text == licence);
        assert!(shown, "{name}: the whole licence is under About");
        assert!(notices.contains(&format!("`dict/{name}`")), "{name}");
        for file in ["LICENSE", "index.aff", "index.dic"] {
            let listed = |l: &str| l.ends_with(&format!("  {name}/{file}"));
            assert!(sums.lines().any(listed), "{name}/{file} has its SHA-256");
        }
        names.push(name);
    }
    names.sort();
    assert_eq!(names, ["en", "en-GB", "nl"]);
}

#[test]
fn the_packages_carry_the_notices() {
    for script in ["packaging/env.sh", "packaging/windows/package.ps1"] {
        assert!(
            read(&root().join(script)).contains("THIRD-PARTY.md"),
            "{script}"
        );
    }
}
