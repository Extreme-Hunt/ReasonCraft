//! Every bundled dictionary comes with its licence, word for word: in the
//! app, and in THIRD-PARTY.md, which every package carries.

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

/// `path` from the repository's root, with `\n` line ends.
fn text(path: &str) -> String {
    read(&root().join(path)).replace("\r\n", "\n")
}

/// The fenced blocks of `markdown`, without their fences.
fn fenced(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in markdown.lines() {
        match (&mut open, line.starts_with("```")) {
            (None, true) => open = Some(String::new()),
            (None, false) => {}
            (Some(_), true) => blocks.extend(open.take()),
            (Some(block), false) => {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    assert!(open.is_none(), "a fence is left open");
    blocks
}

/// The appendix holds the licences word for word: the American one, the
/// lines in which the British one differs from it, and the Dutch one.
#[test]
fn the_notices_hold_the_licence_texts() {
    let licence = |name: &str| text(&format!("crates/reasoncraft_spell/dict/{name}/LICENSE"));
    let notices = text("THIRD-PARTY.md");
    let (before, appendix) = notices
        .split_once("\n## Appendix: dictionary licences\n")
        .expect("the appendix");
    let dictionaries = before
        .split("\n## ")
        .find(|s| s.starts_with("Dictionaries\n"));
    assert!(
        dictionaries
            .unwrap()
            .contains("[appendix](#appendix-dictionary-licences)")
    );
    let (american, british) = (licence("en"), licence("en-GB"));
    let lines = american.lines().count();
    assert_eq!(british.lines().count(), lines);
    let differ: Vec<(usize, &str)> = (american.lines().zip(british.lines()).enumerate())
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (_, b))| (i, b))
        .collect();
    let at: Vec<usize> = differ.iter().map(|d| d.0).collect();
    assert_eq!(at, [0, lines - 2, lines - 1], "the first and the last two");
    let differ: String = differ.iter().flat_map(|d| [d.1, "\n"]).collect();
    let blocks = fenced(appendix);
    assert_eq!(blocks.len(), 3);
    for (block, wanted, name) in [
        (&blocks[0], &american, "en"),
        (&blocks[1], &differ, "en-GB's own lines"),
        (&blocks[2], &licence("nl"), "nl"),
    ] {
        assert!(block == wanted, "{name}: not word for word");
    }
}

/// Every package copies THIRD-PARTY.md: the MSI and the zip for Windows,
/// the DMG, and the packages for Linux.
#[test]
fn every_package_carries_the_notices() {
    let has = |path: &str, wanted: &str| {
        let found = text(path).lines().any(|l| {
            let l = l.trim();
            !l.starts_with('#') && l.contains(wanted)
        });
        assert!(found, "{path}: {wanted}");
    };
    let windows = "packaging/windows/package.ps1";
    has(
        windows,
        "(Join-Path $Root 'THIRD-PARTY.md') -Destination $AppNotices",
    );
    has(windows, "\"AppNoticesDir=$AppNotices\"");
    let msi = "packaging/windows/reasoncraft.wxs";
    has(msi, "<ComponentGroupRef Id=\"AppNotices\" />");
    has(msi, "<Files Include=\"$(var.AppNoticesDir)\\**\" />");
    has(
        windows,
        "foreach ($f in 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE', 'THIRD-PARTY.md')",
    );
    has(
        "packaging/env.sh",
        "for f in README.md LICENSE-MIT LICENSE-APACHE THIRD-PARTY.md; do",
    );
    has(
        "packaging/macos/package.sh",
        "copy_docs \"$APP/Contents/Resources\"",
    );
    // All Linux packages are made from the one staged tree.
    has(
        "packaging/linux/package.sh",
        "copy_docs \"$STAGE/usr/share/doc/reasoncraft\"",
    );
    has("packaging/linux/nfpm.yaml", "- src: ${STAGE}/usr/share/");
    has(
        "packaging/linux/flatpak/io.github.Extreme_Hunt.ReasonCraft.bundle.yml",
        "cp -R share/doc/reasoncraft /app/share/doc/",
    );
}
