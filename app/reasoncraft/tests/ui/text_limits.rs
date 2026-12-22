//! UI tests for text fields at their length limit: what does not fit is
//! left out of what goes in, never cut from what was there, and the app
//! says so.

use eframe::egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::Queryable;
use reasoncraft::actions::Action;
use reasoncraft::doc_tab::DocTab;
use reasoncraft::i18n::t;
use reasoncraft::settings::TextTab;
use reasoncraft::shell::text_panel::capped_notice;
use reasoncraft_core::caps::MAX_COMMENT_CHARS;
use reasoncraft_core::essay::MAX_ESSAY_CHARS;
use reasoncraft_core::{Document, EssaySlot, Item, MAX_BOX_CHARS, MAX_SNIPPET_CHARS, NodeId};

use crate::common::{H, app_with_doc, harness};

fn tab(h: &H) -> &DocTab {
    &h.state().tabs[0]
}

fn note(h: &H) -> Option<&str> {
    h.state().status_note.as_deref()
}

/// A text of `max` characters but ten, ending in "END".
fn nearly_full(max: usize) -> String {
    format!("{}END", "a".repeat(max - 13))
}

/// `nearly_full(max)` after a long paste at its start: ten characters of
/// the paste fit, and the text's own end is still there.
fn assert_paste_was_cut(text: &str, max: usize) {
    assert_eq!(text.chars().count(), max);
    assert!(text.starts_with(&format!("{}a", "p".repeat(10))));
    assert!(text.ends_with("aEND"), "the text's own end was cut");
}

/// Paste far more than fits at the start of the focused field.
fn paste_at_start(h: &mut H) {
    h.key_press_modifiers(Modifiers::CTRL, Key::Home);
    h.run();
    h.event(Event::Paste("p".repeat(200_000)));
    h.run();
}

/// Give the field named `label` the keyboard. Not by a click: the middle
/// of a long text is out of view.
fn focus(h: &mut H, label: &str) {
    h.get_by_label(label).focus();
    h.run();
}

#[test]
fn a_long_paste_in_a_box_keeps_the_text_after_it() {
    let doc = Document::new(&nearly_full(MAX_BOX_CHARS));
    let root = doc.root;
    let mut h = harness(app_with_doc(doc));
    h.state_mut().tabs[0].begin_edit(root, false);
    h.run();
    paste_at_start(&mut h);
    assert_paste_was_cut(&tab(&h).doc.boxes[&root].text, MAX_BOX_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));
    assert_eq!(tab(&h).editing(), Some(root), "still editing");

    // Typing in a full box says so too, and changes nothing.
    h.state_mut().status_note = None;
    h.event(Event::Text("x".into()));
    h.run();
    assert_paste_was_cut(&tab(&h).doc.boxes[&root].text, MAX_BOX_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));

    // One history step for the whole edit.
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(tab(&h).history.undo.len(), 1);
}

#[test]
fn a_long_paste_in_a_comment_is_cut_with_a_note() {
    let doc = Document::new("Claim");
    let root = doc.root;
    let mut h = harness(app_with_doc(doc));
    h.state_mut().push(Action::OpenComments(root));
    h.run();
    h.event(Event::Paste("c".repeat(200_000)));
    h.run();
    let value = h.get_by_role(Role::MultilineTextInput).value();
    assert_eq!(value.unwrap().chars().count(), MAX_COMMENT_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));
    assert_eq!(tab(&h).comments_open, Some(root));
}

#[test]
fn a_long_paste_in_a_snippet_keeps_the_text_after_it() {
    let mut doc = Document::new("Claim");
    doc.add_snippet(&nearly_full(MAX_SNIPPET_CHARS));
    let mut app = app_with_doc(doc);
    app.settings.text_tab = TextTab::Snippets;
    let mut h = harness(app);
    focus(&mut h, &t("snippet.text"));
    paste_at_start(&mut h);
    assert_paste_was_cut(&tab(&h).doc.snippets[0].text, MAX_SNIPPET_CHARS);
    h.get_by_label(&capped_notice());

    // The notice goes once a change fits.
    h.key_press(Key::Delete);
    h.run();
    assert!(h.query_by_label(&capped_notice()).is_none());
}

#[test]
fn a_long_paste_in_a_citation_is_cut_with_a_note() {
    let mut doc = Document::new("Claim");
    doc.add_snippet("Quote");
    let mut app = app_with_doc(doc);
    app.settings.text_tab = TextTab::Snippets;
    let mut h = harness(app);
    focus(&mut h, &t("snippet.citation"));
    h.event(Event::Paste("c".repeat(200_000)));
    h.run();
    let source = tab(&h).doc.snippets[0].source.as_ref().expect("a source");
    assert_eq!(source.citation.chars().count(), MAX_BOX_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));
}

#[test]
fn a_long_paste_in_the_essay_keeps_the_text_after_it() {
    let mut doc = Document::new("Claim");
    doc.set_essay_text(EssaySlot::Intro, &nearly_full(MAX_ESSAY_CHARS))
        .unwrap();
    let mut app = app_with_doc(doc);
    app.settings.text_tab = TextTab::Essay;
    let mut h = harness(app);
    focus(&mut h, &t("essay.intro.field"));
    paste_at_start(&mut h);
    let text = tab(&h).doc.essay.text(EssaySlot::Intro).unwrap();
    assert_paste_was_cut(text, MAX_ESSAY_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));
}

/// Ctrl+Z in the inline editor goes back within this edit only, never to
/// what the box said during an earlier one.
#[test]
fn an_edit_starts_with_an_empty_undo_history() {
    let doc = Document::new("Claim");
    let root = doc.root;
    let mut h = harness(app_with_doc(doc));
    let text = |h: &H| tab(h).doc.boxes[&root].text.clone();
    h.state_mut().tabs[0].begin_edit(root, false);
    h.run();
    h.event(Event::Text(" one".into()));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    h.state_mut().push(Action::Undo);
    h.run();
    assert_eq!(text(&h), "Claim");

    h.state_mut().tabs[0].begin_edit(root, false);
    h.run();
    for mods in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
        h.key_press_modifiers(mods, Key::Z);
        h.run();
        assert_eq!(text(&h), "Claim");
    }
    // Within the edit it works.
    h.event(Event::Text(" two".into()));
    h.run();
    assert_eq!(text(&h), "Claim two");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(text(&h), "Claim");
}

/// Type "H" and "i" on the selected box `b` (which starts the edit), then
/// Ctrl+Z: the box says `before` again, and Ctrl+Y brings the text back.
fn typing_undoes_to(h: &mut H, b: NodeId, before: &str) {
    let text = |h: &H| tab(h).doc.boxes[&b].text.clone();
    assert_eq!(text(h), before);
    for typed in ["H", "i"] {
        h.event(Event::Text(typed.into()));
        h.run();
    }
    assert_eq!(text(h), format!("{before}Hi"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(text(h), before);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run();
    assert_eq!(text(h), format!("{before}Hi"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(text(h), before);
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(tab(h).editing(), None);
}

/// Text that starts an edit is in the box before the editor first shows;
/// Ctrl+Z takes it out all the same.
#[test]
fn ctrl_z_undoes_the_typing_that_started_the_edit() {
    let doc = Document::new("Claim");
    let root = doc.root;
    let mut h = harness(app_with_doc(doc));
    h.state_mut().tabs[0].selection = Some(Item::Box(root));
    h.run();
    // The first edit ever of this box, and a later one.
    typing_undoes_to(&mut h, root, "Claim");
    typing_undoes_to(&mut h, root, "Claim");
}

/// Tab and the first character in one frame: the new box gets the text
/// before its editor ever showed.
#[test]
fn ctrl_z_undoes_the_first_text_of_a_new_box() {
    let doc = Document::new("Claim");
    let root = doc.root;
    let mut h = harness(app_with_doc(doc));
    h.state_mut().tabs[0].selection = Some(Item::Box(root));
    h.run();
    let events = &mut h.input_mut().events;
    events.push(Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    events.push(Event::Text("H".into()));
    h.step();
    h.run();
    let new = tab(&h).editing().expect("the new premise is edited");
    assert_ne!(new, root);
    assert_eq!(tab(&h).doc.boxes[&new].text, "H");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(tab(&h).doc.boxes[&new].text, "");
    h.key_press(Key::Escape);
    h.run();
    // Empty and selected: typing starts its next edit.
    typing_undoes_to(&mut h, new, "");
}

#[test]
fn a_long_paste_in_the_replacement_is_cut_with_a_note() {
    let mut h = harness(app_with_doc(Document::new("Claim")));
    h.state_mut().push(Action::OpenFind { replace: true });
    h.run();
    h.state_mut()
        .push(Action::SetReplaceText(nearly_full(MAX_BOX_CHARS)));
    h.run();
    focus(&mut h, &t("find.replacement"));
    paste_at_start(&mut h);
    assert_paste_was_cut(&tab(&h).find.replacement, MAX_BOX_CHARS);
    assert_eq!(note(&h), Some(t("status.text_cut").as_str()));
}
