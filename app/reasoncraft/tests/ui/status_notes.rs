//! Status notes: those about the safety of the user's work stay until they
//! are dismissed, and every note has a tooltip with its full text.

use std::path::PathBuf;

use eframe::egui::{self, Key, Role};
use egui_kittest::kittest::Queryable;
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::{Action, apply};
use reasoncraft::file_ops::open_into_app;
use reasoncraft::i18n::{FluentArgs, t, t_args};
use reasoncraft::shell::statusbar::NOTE_SECS;
use reasoncraft_core::{Document, MAX_BOX_CHARS};

use crate::common::{H, build, settle};

/// A map file `name` in `dir` with a text longer than a box keeps.
fn cut_file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    let mut doc = Document::new("c");
    doc.boxes[&doc.root].text = "x".repeat(MAX_BOX_CHARS + 1);
    reasoncraft_core::file::save(&doc, &path).unwrap();
    path
}

/// An app without autosave that opened two maps, each cut: the three notes.
fn with_three_notes(dir: &tempfile::TempDir, size: egui::Vec2) -> (H, Vec<String>) {
    let taken = dir.path().join("taken");
    std::fs::write(&taken, "").unwrap();
    let app = ReasonCraftApp::new_for_test_with_recovery(taken);
    let mut h = crate::common::builder()
        .with_size(size)
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    for name in ["one.rcraft", "two.rcraft"] {
        let path = cut_file(dir, name);
        open_into_app(h.state_mut(), &path);
        settle(&mut h);
    }
    let cut = t("status.open_cut");
    let notes = vec![
        t("recovery.unavailable"),
        format!("one.rcraft: {cut}"),
        format!("two.rcraft: {cut}"),
    ];
    (h, notes)
}

fn dismiss(note: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("note", note);
    t_args("status.dismiss_note", &args)
}

fn wait_out(h: &mut H) {
    // Each kittest step moves egui's clock by a quarter of a second.
    for _ in 0..(NOTE_SECS * 4.0) as usize + 2 {
        h.step();
    }
}

#[test]
fn notes_about_the_safety_of_work_stay_until_dismissed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, notes) = with_three_notes(&dir, egui::vec2(1400.0, 900.0));
    apply(h.state_mut(), Action::AddReason);
    apply(h.state_mut(), Action::StopEditing);
    wait_out(&mut h);
    // All three show in the window, one above the other, above the bar.
    let window = h.ctx.content_rect();
    let bar = h.get_by_label(&t("status.toggle_theme")).rect();
    let mut last = f32::NEG_INFINITY;
    for note in &notes {
        let at = h.get_by_label(note).rect();
        assert!(window.contains_rect(at), "{at:?}");
        assert!(at.top() >= last && at.bottom() <= bar.top(), "{at:?}");
        last = at.bottom();
    }
    // The buttons with the mouse, in any order; the others stay.
    h.get_by_label(&dismiss(&notes[1])).click();
    h.run();
    assert!(h.query_by_label(&notes[0]).is_some());
    assert!(h.query_by_label(&notes[1]).is_none());
    assert!(h.query_by_label(&notes[2]).is_some());
}

/// F6 goes to the notes; the focus moves on to the next one, and to the
/// bar after the last.
#[test]
fn notes_are_dismissed_with_the_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, notes) = with_three_notes(&dir, egui::vec2(1400.0, 900.0));
    for _ in 0..8 {
        if h.get_by_label(&dismiss(&notes[0])).is_focused() {
            break;
        }
        h.key_press(Key::F6);
        h.run();
    }
    h.key_press(Key::Tab);
    h.run();
    for next in [Some(2), Some(0), None] {
        h.key_press(Key::Enter);
        h.run();
        match next {
            Some(i) => assert!(h.get_by_label(&dismiss(&notes[i])).is_focused(), "{i}"),
            None => assert!(h.state().lasting_notes.is_empty()),
        }
    }
    let focused = h.ctx.memory(|m| m.focused()).expect("the bar has it");
    let at = h.ctx.read_response(focused).unwrap().rect;
    assert!(at.top() > h.ctx.content_rect().bottom() - 40.0, "{at:?}");
}

/// In the smallest window at a large size the notes scroll, and leave the
/// map room; Tab still brings each button into view.
#[test]
fn many_notes_leave_the_map_room() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, notes) = with_three_notes(&dir, egui::vec2(800.0, 500.0));
    h.state_mut().settings.ui_scale = 1.5;
    h.run();
    let map = h.get_by_role(Role::Canvas).rect();
    let shown = std::mem::take(&mut h.state_mut().lasting_notes);
    h.run();
    let without = h.get_by_role(Role::Canvas).rect();
    assert!(
        map.height() > without.height() / 2.0,
        "{map:?} of {without:?}"
    );
    h.state_mut().lasting_notes = shown;
    h.run();
    for note in &notes {
        h.get_by_label(&dismiss(note)).focus();
        h.run();
        let at = h.get_by_label(&dismiss(note)).rect();
        let bar = h.get_by_label(&t("status.toggle_theme")).rect();
        // To the pixel: scrolling stops on whole ones.
        assert!(
            at.top() >= map.bottom() - 1.0 && at.bottom() <= bar.top() + 1.0,
            "{at:?} between {map:?} and {bar:?}"
        );
    }
}

/// A new note about the same thing replaces the old one.
#[test]
fn opening_the_same_file_again_says_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = cut_file(&dir, "one.rcraft");
    let mut h = build(ReasonCraftApp::new_for_test());
    for _ in 0..2 {
        open_into_app(h.state_mut(), &path);
        settle(&mut h);
    }
    assert_eq!(h.state().lasting_notes.len(), 1);
}

/// A passing note stops before the zoom controls; its tooltip has all of
/// it, and so has a lasting note's.
#[test]
fn every_note_has_a_tooltip_with_its_full_text() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, notes) = with_three_notes(&dir, egui::vec2(1400.0, 900.0));
    let long = "A passing note that is far too long. ".repeat(10);
    h.state_mut().status_note = Some(long.clone());
    h.step();
    let at = h.get_by_label(&long).rect();
    assert!(at.right() < h.get_by_label(&t("status.toggle_theme")).rect().left());
    for note in [&long, &notes[1]] {
        let at = h.get_by_label(note).rect();
        h.event(egui::Event::PointerMoved(
            at.left_center() + egui::vec2(5.0, 0.0),
        ));
        for _ in 0..4 {
            h.step();
        }
        assert_eq!(h.get_all_by_label(note).count(), 2, "with its tooltip");
        h.event(egui::Event::PointerMoved(egui::pos2(700.0, 400.0)));
        h.step();
    }
}
