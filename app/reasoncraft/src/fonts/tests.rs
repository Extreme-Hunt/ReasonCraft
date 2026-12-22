use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::testing::{SCRIPTS, with_broken, with_fs_type};
use super::*;

fn chars(text: &str) -> BTreeSet<char> {
    text.chars().collect()
}

/// A computer with `files` as its fonts.
fn computer(files: Vec<Vec<u8>>) -> Finder {
    Finder::new(move |db| files.iter().for_each(|f| db.load_font_data(f.clone())))
}

/// [`SCRIPTS`] as a family of another name of the same length.
fn renamed(bytes: &[u8], name: &str) -> Vec<u8> {
    let wide = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_be_bytes).collect() };
    let mut out = bytes.to_vec();
    for (old, new) in [
        (wide("ReasonCraft Test Scripts"), wide(name)),
        (
            b"ReasonCraft Test Scripts".to_vec(),
            name.as_bytes().to_vec(),
        ),
    ] {
        assert_eq!(old.len(), new.len());
        while let Some(at) = out.windows(old.len()).position(|w| w == old) {
            out[at..at + old.len()].copy_from_slice(&new);
        }
    }
    out
}

const OTHER: &str = "Another Font For Scripts";

#[test]
fn a_font_is_found_for_the_characters_it_has() {
    let mut finder = computer(vec![SCRIPTS.to_vec()]);
    let found = finder.find(&chars("שλ中"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].family, "ReasonCraft Test Scripts");
    // In use already: not taken twice.
    assert!(finder.find(&chars("한")).is_empty());
    assert!(
        computer(vec![SCRIPTS.to_vec()])
            .find(&chars("λ"))
            .is_empty()
    );
    assert!(Finder::none().find(&chars("ש")).is_empty());
}

#[test]
fn installed_fonts_are_listed_once() {
    let lists = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&lists);
    let mut finder = Finder::new(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(lists.load(Ordering::SeqCst), 0, "not before a search");
    finder.find(&chars("ש"));
    finder.find(&chars("中"));
    assert_eq!(lists.load(Ordering::SeqCst), 1);
}

/// A PDF may not hold a font whose licence bits forbid it, so the window
/// does not use it either, and both take the next one.
#[test]
fn fonts_that_may_not_be_embedded_are_passed_over() {
    for (bits, allowed) in [
        (0x0000, true),
        (0x0002, false),
        (0x0004, true),
        (0x0008, true),
        (0x000A, true),
        (0x0104, false),
        (0x0200, false),
    ] {
        let found = computer(vec![with_fs_type(bits)]).find(&chars("ש"));
        assert_eq!(found.len(), usize::from(allowed), "{bits:#06x}");
    }
    let next = renamed(SCRIPTS, OTHER);
    let found = computer(vec![with_fs_type(2), next]).find(&chars("ש"));
    assert_eq!(found[0].family, OTHER);
}

/// A damaged font file costs nothing but itself.
#[test]
fn broken_fonts_are_passed_over() {
    let mut cut = SCRIPTS.to_vec();
    cut.truncate(SCRIPTS.len() / 2);
    let mut broken = vec![cut, b"no font at all".to_vec(), Vec::new()];
    for tag in [
        b"glyf", b"loca", b"head", b"hhea", b"hmtx", b"maxp", b"cmap",
    ] {
        broken.push(with_broken(tag, 0xFF));
        broken.push(with_broken(tag, 0));
    }
    for file in &broken {
        // Whatever it answers, it does not panic, and what it gives draws.
        for font in computer(vec![file.clone()]).find(&chars("ש中")) {
            assert!(check::usable(&font, "ש中"));
        }
    }
    broken.push(renamed(SCRIPTS, OTHER));
    let found = computer(broken).find(&chars("ש中"));
    assert!(!found.is_empty());
}

#[test]
fn a_font_that_fails_the_check_is_not_tried_again() {
    // Its outlines are unreadable, which only drawing shows.
    let mut finder = computer(vec![with_broken(b"glyf", 0xFF)]);
    let tried = |f: &Finder| f.faces.as_ref().map(|(_, faces)| faces.len());
    assert!(finder.find(&chars("ש")).is_empty());
    assert_eq!(tried(&finder), Some(0), "struck off the list");
    assert!(finder.find(&chars("中")).is_empty());
}

#[test]
fn private_characters_are_no_reason_to_search() {
    let missing = Missing::default();
    let family = FontFamily::Proportional;
    for (cluster, noted) in [("\u{E0A0}", false), ("\u{F0001}", false), ("中", true)] {
        let request = FallbackRequest {
            cluster,
            family: &family,
        };
        assert!(missing.font_for(&request).is_none());
        assert_eq!(!missing.take().is_empty(), noted, "{cluster:?}");
    }
}

/// The window's fallback order is egui's fonts, then the computer's in the
/// order they were found; the exports use the same.
#[test]
fn window_and_exports_have_the_same_fonts_in_the_same_order() {
    let mut second = testing::scripts();
    second.family = OTHER.to_owned();
    second.data = Arc::new(FontData::from_owned(renamed(SCRIPTS, OTHER)));
    let system = [second, testing::scripts()];
    let defs = definitions(&system);
    let window: Vec<usize> = defs.families[&FontFamily::Proportional]
        .iter()
        .map(|name| defs.font_data[name].bytes().as_ptr() as usize)
        .collect();
    let egui = FontDefinitions::default().families[&FontFamily::Proportional].len();
    assert_eq!(window.len(), egui + 2);
    let fonts = ExportFonts::new(&system);
    let families: Vec<&str> = fonts.families().skip(egui).collect();
    assert_eq!(families, [OTHER, "ReasonCraft Test Scripts"]);
}

#[test]
fn fonts_stop_at_the_most_that_may_be_in_use() {
    let size = SCRIPTS.len() as u64;
    for (fonts, bytes, room) in [
        (MAX_FONTS - 1, MAX_BYTES - size, true),
        (MAX_FONTS, 0, false),
        (0, MAX_BYTES - size + 1, false),
    ] {
        let mut finder = computer(vec![SCRIPTS.to_vec()]);
        (finder.fonts, finder.bytes) = (fonts, bytes);
        assert_eq!(finder.find(&chars("ש")).len(), usize::from(room));
    }
}
