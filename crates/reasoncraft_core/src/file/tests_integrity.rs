//! What is saved opens again, and what opening leaves out is said.

use std::path::Path;

use serde_json::Value;

use super::tests::{write_zip, zip_with};
use super::*;
use crate::ids::Parent;
use crate::model::{BoxKind, CardKind, Document, ImageRef};
use crate::package::{Package, asset_key};

/// A map with a fault no edit should make: a claim under a premise.
fn faulty() -> Document {
    let mut d = Document::new("Claim");
    let root = Parent::Box(d.root);
    let (_, p) = d.add_card(root, CardKind::Reason, "why").unwrap();
    let c = d.add_box(Parent::Box(p), BoxKind::Note, "lost?").unwrap();
    d.boxes[&c].kind = BoxKind::Claim;
    assert!(d.validate().is_err());
    d
}

#[test]
fn a_faulty_map_is_not_saved_and_the_file_stays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.rcraft");
    let good = Document::new("good");
    save(&good, &path).unwrap();
    let refused = save(&faulty(), &path);
    assert!(
        matches!(refused, Err(FileError::InternalFault(_))),
        "{refused:?}"
    );
    assert_eq!(open(&path).unwrap(), good);
}

/// A recovery copy of a faulty map is written, and opens with every text.
#[test]
fn a_recovery_copy_of_a_faulty_map_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.rcraft");
    save_package_private(&Package::new(faulty()), &path).unwrap();
    let copy = open_package(&path).expect("the copy opens");
    assert!(copy.repaired, "it says that it was rearranged");
    let back = &copy.doc;
    let mut texts: Vec<_> = back.boxes.values().map(|b| b.text.as_str()).collect();
    texts.sort_unstable();
    assert_eq!(texts, ["Claim", "lost?", "why"]);
    // Saved again it is a map like any other, as is a sound map's copy.
    save_package(&copy, &path).unwrap();
    assert!(!open_package(&path).unwrap().repaired);
    save_package_private(&copy, &path).unwrap();
    assert!(!open_package(&path).unwrap().repaired);
}

#[test]
fn unusable_image_shapes_and_widths_are_replaced_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.rcraft"), dir.path().join("b.rcraft"));
    let mut d = Document::new("C");
    let root = d.root;
    d.boxes[&root].image = Some(ImageRef::new("a.png".into(), 0.5));
    d.boxes[&root].width = Some(200.0);
    let json = serde_json::to_string(&d).unwrap();
    // `null` is what earlier builds wrote for an infinite value.
    for bad in ["1e300", "-1e300", "0", "-2.5", "1e-300", "null"] {
        let json = json
            .replace("\"aspect\":0.5", &format!("\"aspect\":{bad}"))
            .replace("\"width\":200.0", &format!("\"width\":{bad}"));
        write_zip(&a, &json);
        let opened = open(&a).unwrap_or_else(|e| panic!("{bad}: {e}"));
        let node = &opened.boxes[&root];
        assert_eq!(node.image.as_ref().unwrap().aspect, 1.0, "{bad}");
        assert_eq!(node.width, None, "{bad}: the default width");
        save(&opened, &b).unwrap();
        assert_eq!(open(&b).unwrap(), opened, "{bad}");
    }
    write_zip(&a, &json);
    assert_eq!(open(&a).unwrap(), d, "usable values stay");
}

/// Two entries whose names differ in bytes but read the same: one in the
/// old code page (0x82 is é), one in UTF-8.
#[test]
fn entries_with_the_same_name_keep_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.rcraft"), dir.path().join("b.rcraft"));
    let doc = Document::new("C");
    zip_with(
        &a,
        &doc,
        &[("caf#.bin", b"first"), ("caf\u{E9}.bin", b"second")],
    );
    let mut bytes = std::fs::read(&a).unwrap();
    while let Some(at) = bytes.windows(8).position(|w| w == b"caf#.bin") {
        bytes[at + 3] = 0x82;
    }
    std::fs::write(&a, bytes).unwrap();
    let pkg = open_package(&a).unwrap();
    assert!(pkg.cut_on_open, "the user is told");
    let entries: Vec<_> = (pkg.other_entries.iter())
        .map(|(n, b)| (n.as_str(), &b[..]))
        .collect();
    assert_eq!(entries, [("caf\u{E9}.bin", &b"first"[..])]);
    save_package(&pkg, &b).unwrap();
    assert_eq!(open_package(&b).unwrap().other_entries, pkg.other_entries);
}

#[test]
fn an_image_whose_bytes_do_not_match_its_name_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rcraft");
    let key = asset_key("png", b"real");
    let mut d = Document::new("C");
    let root = d.root;
    d.boxes[&root].image = Some(ImageRef::new(key.clone(), 1.0));
    zip_with(&path, &d, &[(&format!("images/{key}"), b"other")]);
    let pkg = open_package(&path).unwrap();
    assert!(pkg.assets.is_empty());
    assert!(pkg.cut_on_open, "the user is told");
}

fn image_entries(path: &Path) -> Vec<String> {
    let z = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let names = z.file_names().map(|n| n.unwrap().into_owned());
    names
        .filter(|n| n.starts_with("images/") && n != "images/")
        .collect()
}

/// An image no known field names may belong to a field from a newer
/// version, which is kept too.
#[test]
fn an_image_only_a_newer_field_names_survives() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.rcraft"), dir.path().join("b.rcraft"));
    let theirs = asset_key("png", b"theirs");
    let ours = asset_key("png", b"ours");
    let mut d = Document::new("C");
    let root = d.root;
    d.boxes[&root].image = Some(ImageRef::new(ours.clone(), 1.0));
    d.extra
        .insert("cover_image".into(), Value::from(theirs.clone()));
    let (theirs_entry, ours_entry) = (format!("images/{theirs}"), format!("images/{ours}"));
    zip_with(
        &a,
        &d,
        &[(&theirs_entry, b"theirs"), (&ours_entry, b"ours")],
    );
    let mut pkg = open_package(&a).unwrap();
    assert!(!pkg.cut_on_open);
    // Showing the same image in a box writes it once; an image the map
    // used and no longer does is still left out.
    pkg.doc.boxes[&root].image = Some(ImageRef::new(theirs.clone(), 1.0));
    save_package(&pkg, &b).unwrap();
    assert_eq!(image_entries(&b), [theirs_entry.as_str()]);
    let mut pkg = open_package(&a).unwrap();
    pkg.doc.boxes[&root].image = None;
    save_package(&pkg, &b).unwrap();
    assert_eq!(image_entries(&b), [theirs_entry]);
    let back = open_package(&b).unwrap();
    assert_eq!(&*back.assets.get(&theirs).unwrap(), b"theirs");
    assert_eq!(back.doc, pkg.doc);
}

/// File systems take 255 characters in a name; the temporary file's name
/// must not be what goes past it.
#[test]
fn a_very_long_file_name_saves() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{}.rcraft", "n".repeat(238)));
    let d = Document::new("C");
    save(&d, &path).unwrap();
    assert_eq!(open(&path).unwrap(), d);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
