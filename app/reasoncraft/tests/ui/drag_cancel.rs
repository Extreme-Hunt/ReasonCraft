//! Esc while something is dragged cancels the drag: neither the Esc nor
//! the release of the button after it drops anything.

use eframe::egui::{self, Event, Key, Modifiers, Pos2};
use egui_kittest::kittest::Queryable;
use reasoncraft::canvas::measure::{EguiMeasure, MeasureCache};
use reasoncraft::i18n::t;
use reasoncraft::settings::TextTab;
use reasoncraft::shell::text_panel::chip_label;
use reasoncraft_core::{CardKind, Document, Layout, LayoutParams, Parent, layout};

use crate::common::{H, app_with_doc, glide, harness, harness_with_doc};

fn layout_of(h: &H) -> Layout {
    let mut cache = MeasureCache::default();
    layout(
        &h.state().tabs[0].doc,
        &EguiMeasure::new(&h.ctx, &mut cache),
        &LayoutParams::default(),
    )
}

fn screen(h: &H, world: Pos2) -> Pos2 {
    h.state().tabs[0].camera.world_to_screen(world)
}

fn root_on_screen(h: &H) -> Pos2 {
    screen(h, layout_of(h).boxes[&h.state().tabs[0].doc.root].center())
}

/// Press at `from` and move to `to` over several frames (no release).
fn drag_to(h: &mut H, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.run();
    h.drag_at(from);
    h.run();
    for at in glide(h, from, to) {
        h.event(Event::PointerMoved(at));
        h.run();
    }
}

/// With a drag at `at` under way: Esc, a move with the button still down,
/// and the release all leave the document and its history as they were.
fn esc_cancels_the_drag(h: &mut H, at: Pos2) {
    let before = h.state().tabs[0].doc.clone();
    let unchanged = |h: &H, when: &str| {
        let tab = &h.state().tabs[0];
        assert!(tab.doc == before, "{when} changed the document");
        assert_eq!(tab.history.undo.len(), 0, "{when} recorded a step");
    };
    h.key_press(Key::Escape);
    h.run();
    unchanged(h, "Esc");
    h.event(Event::PointerMoved(at + egui::vec2(3.0, 0.0)));
    h.run();
    h.drop_at(at);
    h.run();
    unchanged(h, "the release after Esc");
}

/// The root with reason cards "a", "b", "c", and the way from "c" to the
/// gap between "a" and "b".
fn three_cards() -> (H, Pos2, Pos2) {
    let mut d = Document::new("Claim");
    let root = Parent::Box(d.root);
    let [a, b, c] = ["a", "b", "c"].map(|t| d.add_card(root, CardKind::Reason, t).unwrap().0);
    let h = harness_with_doc(d);
    let l = layout_of(&h);
    let (ra, rb) = (l.cards[&a], l.cards[&b]);
    let gap = egui::pos2((ra.right() + rb.left()) / 2.0, ra.center().y);
    let (from, to) = (screen(&h, l.cards[&c].center()), screen(&h, gap));
    (h, from, to)
}

#[test]
fn esc_cancels_a_card_drag() {
    let (mut h, from, to) = three_cards();
    drag_to(&mut h, from, to);
    esc_cancels_the_drag(&mut h, to);
    // The next drag works as ever.
    drag_to(&mut h, from, to);
    h.drop_at(to);
    h.run();
    assert_eq!(h.state().tabs[0].history.undo.len(), 1);
}

/// Drop at `to` with Esc pressed (and let go again, if `tapped`) just
/// before, all in one frame: a slow frame gathers that much input. Put in
/// the input at once, as `h.event` gives every event a frame of its own.
fn release_with_esc_in_one_frame(h: &mut H, to: Pos2, tapped: bool) {
    let esc = |pressed| Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = &mut h.input_mut().events;
    events.push(esc(true));
    if tapped {
        events.push(esc(false));
    }
    events.push(Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.run();
}

#[test]
fn esc_wins_over_a_release_in_the_same_frame() {
    for tapped in [false, true] {
        let (mut h, from, to) = three_cards();
        drag_to(&mut h, from, to);
        release_with_esc_in_one_frame(&mut h, to, tapped);
        let steps = h.state().tabs[0].history.undo.len();
        assert_eq!(steps, 0, "a card, tapped: {tapped}");

        let mut h = with_snippets(&["a", "b", "c"]);
        let at = handles(&h);
        let (from, to) = (at[2], at[0] - egui::vec2(0.0, 20.0));
        drag_to(&mut h, from, to);
        release_with_esc_in_one_frame(&mut h, to, tapped);
        let steps = h.state().tabs[0].history.undo.len();
        assert_eq!(steps, 0, "a snippet, tapped: {tapped}");
    }
}

/// Another button's release ends egui's drag; that is no drop either.
#[test]
fn a_secondary_release_does_not_drop_a_card() {
    let (mut h, from, to) = three_cards();
    drag_to(&mut h, from, to);
    h.event(Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
    assert_eq!(h.state().tabs[0].history.undo.len(), 0);
}

#[test]
fn esc_cancels_a_building_panel_drag() {
    let mut h = harness_with_doc(Document::new("Claim"));
    let to = root_on_screen(&h);
    let from = h
        .get_all_by_label(&t("action.add_note"))
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("panel item")
        .rect()
        .center();
    drag_to(&mut h, from, to);
    esc_cancels_the_drag(&mut h, to);
}

fn with_snippets(texts: &[&str]) -> H {
    let mut d = Document::new("Claim");
    for text in texts {
        d.add_snippet(text);
    }
    let mut app = app_with_doc(d);
    app.settings.text_tab = TextTab::Snippets;
    harness(app)
}

/// The centres of the snippets' handles, top to bottom.
fn handles(h: &H) -> Vec<Pos2> {
    let mut at: Vec<Pos2> = h
        .get_all_by_label(&t("snippet.drag"))
        .map(|n| n.rect().center())
        .collect();
    at.sort_by(|a, b| a.y.total_cmp(&b.y));
    at
}

#[test]
fn esc_cancels_reordering_snippets() {
    let mut h = with_snippets(&["a", "b", "c"]);
    let at = handles(&h);
    let (from, to) = (at[2], at[0] - egui::vec2(0.0, 20.0));
    drag_to(&mut h, from, to);
    esc_cancels_the_drag(&mut h, to);
}

#[test]
fn esc_cancels_dragging_a_snippet_to_the_map() {
    // The selected text, by its chip.
    let mut h = with_snippets(&["Robots help"]);
    h.get_by_label(&t("snippet.text")).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    let chip = h.get_by_label(&chip_label("Robots help")).rect().center();
    let to = root_on_screen(&h);
    drag_to(&mut h, chip, to);
    esc_cancels_the_drag(&mut h, to);

    // The whole snippet, by its handle with Alt.
    let mut h = with_snippets(&["Robots help", "b"]);
    let from = handles(&h)[0];
    let to = root_on_screen(&h);
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    drag_to(&mut h, from, to);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    esc_cancels_the_drag(&mut h, to);
}
