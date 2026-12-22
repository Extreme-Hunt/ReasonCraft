use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use resvg::usvg::fontdb::Source;

use super::testing::{SCRIPTS, with_broken, with_fs_type, with_weight, without};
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
    let egui = definitions(&[]).families[&FontFamily::Proportional].len();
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

/// Characters that show nothing do not cost the font that has them.
#[test]
fn a_blank_character_leaves_its_font_for_the_next_search() {
    for blank in ["\u{3000}", "\u{2800}", "\u{1160}"] {
        let mut finder = computer(vec![SCRIPTS.to_vec()]);
        let mut found = finder.find(&chars(blank));
        found.extend(finder.find(&chars("中")));
        assert_eq!(found.len(), 1, "{blank:?}");
    }
}

/// Of the faces of one family the regular one is taken, also when a
/// lighter one has more of the text.
#[test]
fn the_regular_weight_of_a_family_is_taken() {
    let regular = without(SCRIPTS, '字');
    let light = with_weight(SCRIPTS, 300);
    let heavy = with_weight(SCRIPTS, 700);
    let size = |f: &SystemFont| f.data.bytes().to_vec();
    for files in [
        vec![light.clone(), regular.clone(), heavy.clone()],
        vec![heavy.clone(), light.clone(), regular.clone()],
    ] {
        let found = computer(files).find(&chars("中字"));
        assert_eq!(found.len(), 1, "one face of a family");
        assert!(size(&found[0]) == regular);
    }
    // Without a regular one, the nearest.
    let found = computer(vec![heavy, light.clone()]).find(&chars("中字"));
    assert!(size(&found[0]) == light);
}

/// A font file that makes its reader panic after `reads` reads.
struct Trap(AtomicUsize);

impl AsRef<[u8]> for Trap {
    fn as_ref(&self) -> &[u8] {
        let left = self.0.fetch_sub(1, Ordering::SeqCst);
        assert!(left > 0 && left < 1000, "a parser fails");
        SCRIPTS
    }
}

/// A font a parser fails on costs that font only, wherever it fails; also
/// while the installed fonts are listed.
#[test]
fn a_panic_costs_one_font() {
    let other = renamed(SCRIPTS, OTHER);
    for reads in 0..12 {
        let other = other.clone();
        let mut finder = Finder::new(move |db| {
            db.load_font_data(other.clone());
            let trap = Arc::new(Trap(AtomicUsize::new(reads)));
            db.load_font_source(Source::Binary(trap));
        });
        let found = finder.find(&chars("中"));
        assert_eq!(found.len(), 1, "after {reads} reads");
        // And the search goes on afterwards.
        finder.find(&chars("ש"));
    }
}

/// A mark alone is no reason to take a font: egui shows a letter in the
/// first font that has it, whatever fonts have its marks.
#[test]
fn marks_do_not_take_a_font_of_their_own() {
    let mut finder = computer(vec![SCRIPTS.to_vec()]);
    assert!(finder.find(&chars("\u{0E48}")).is_empty());
    assert_eq!(finder.find(&chars("ก\u{0E48}")).len(), 1);
}

/// Every mark of a letter without a font counts when one is chosen.
#[test]
fn the_marks_of_a_missing_letter_are_noted() {
    let missing = Missing::default();
    let family = FontFamily::Proportional;
    let request = FallbackRequest {
        cluster: "ก\u{0E48}",
        family: &family,
    };
    missing.font_for(&request);
    assert_eq!(missing.take(), chars("ก\u{0E48}"));
}
