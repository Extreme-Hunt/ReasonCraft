//! The spelling pass and the document's language, and words written with
//! combining marks or soft hyphens.

use reasoncraft::actions::{Action, Spelling, apply};
use reasoncraft::i18n::t;
use reasoncraft_core::Item;

use crate::common::{H, harness_with_doc};
use crate::spelling::{current_word, map, wait_dictionary};
use egui_kittest::kittest::Queryable;

fn open(h: &mut H, lang: &str) {
    apply(h.state_mut(), Action::Spelling(Spelling::Open));
    h.run();
    wait_dictionary(h, lang);
}

#[test]
fn another_document_language_starts_the_pass_again() {
    let (d, ids) = map("the house", &["een fiets", "teh fietsenstalling"]);
    let mut h = harness_with_doc(d);
    let select = Action::Select(Some(Item::Box(ids[1])));
    apply(h.state_mut(), select);
    open(&mut h, "en");
    assert_eq!(current_word(&h).as_deref(), Some("een"));
    // In Dutch "een" is right: the pass goes on to the first Dutch error.
    apply(h.state_mut(), Action::SetDocLanguage("nl".into()));
    h.run();
    wait_dictionary(&mut h, "nl");
    assert_eq!(current_word(&h).as_deref(), Some("teh"));
    for _ in 0..4 {
        apply(h.state_mut(), Action::Spelling(Spelling::Ignore));
        h.run();
    }
    assert!(h.state().tabs[0].spelling.as_ref().unwrap().done);
    // A finished pass starts again too, from the box it started at, also
    // when undo changes the language back.
    apply(h.state_mut(), Action::Undo);
    h.run();
    assert_eq!(h.state().tabs[0].doc.meta.language, "en");
    assert_eq!(current_word(&h).as_deref(), Some("een"));
    assert_eq!(h.state().tabs[0].selection, Some(Item::Box(ids[1])));
}

#[test]
fn a_file_in_dutch_of_a_region_is_checked_as_dutch() {
    let (mut d, _) = map("Een fietsenstalling bij de fietz", &[]);
    d.meta.language = "nl-NL".into();
    let mut h = harness_with_doc(d);
    open(&mut h, "nl-NL");
    assert_eq!(current_word(&h).as_deref(), Some("fietz"));
    assert!(h.state().status_note.is_none(), "no failed dictionary");
    assert!(!h.state().spell.requested("en"));
}

#[test]
fn changing_a_word_with_marks_replaces_all_of_it() {
    let text = "é re\u{ad}cie\u{301}ve here, re\u{ad}cie\u{301}ve";
    let (d, ids) = map(text, &["re\u{ad}cie\u{301}ve"]);
    let mut h = harness_with_doc(d);
    open(&mut h, "en");
    let read = |h: &H, i: usize| h.state().tabs[0].doc.boxes[&ids[i]].text.clone();
    let word = current_word(&h).unwrap();
    assert_eq!(word, "re\u{ad}cie\u{301}ve");
    let hit = h.state().tabs[0].spelling.clone().unwrap().current.unwrap();
    assert_eq!(hit.range, 3..3 + word.len());
    let with = "receive".to_owned();
    apply(
        h.state_mut(),
        Action::Spelling(Spelling::Change {
            hit,
            with: with.clone(),
        }),
    );
    h.run();
    assert_eq!(read(&h, 0), "é receive here, re\u{ad}cie\u{301}ve");
    apply(
        h.state_mut(),
        Action::Spelling(Spelling::ChangeAll { word, with }),
    );
    h.run();
    assert_eq!(read(&h, 0), "é receive here, receive");
    assert_eq!(read(&h, 1), "receive");
    assert!(h.query_by_label(&t("spell.done")).is_some());
}

#[test]
fn change_all_reaches_words_beside_stray_soft_hyphens_and_marks() {
    let (d, ids) = map("\u{ad}teh teh\u{ad} \u{301}teh, te\u{301}h", &[]);
    let mut h = harness_with_doc(d);
    open(&mut h, "en");
    assert_eq!(current_word(&h).as_deref(), Some("teh"));
    let (word, with) = ("teh".to_owned(), "the".to_owned());
    apply(
        h.state_mut(),
        Action::Spelling(Spelling::ChangeAll { word, with }),
    );
    h.run();
    let text = &h.state().tabs[0].doc.boxes[&ids[0]].text;
    assert_eq!(text, "\u{ad}the the\u{ad} \u{301}the, te\u{301}h");
    assert_eq!(current_word(&h).as_deref(), Some("te\u{301}h"));
}
