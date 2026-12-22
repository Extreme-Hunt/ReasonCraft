//! Move up and Move down on a snippet: with the mouse and the keyboard.

use eframe::egui::{Key, Modifiers, accesskit};
use egui_kittest::kittest::{NodeT, Queryable};
use reasoncraft::i18n::{FluentArgs, t_args};
use reasoncraft::settings::TextTab;
use reasoncraft_core::Document;

use crate::common::{H, app_with_doc, build};

fn harness_with(doc: Document) -> H {
    let mut app = app_with_doc(doc);
    app.settings.text_tab = TextTab::Snippets;
    let mut h = build(app);
    h.run();
    h
}

fn doc_with(count: usize) -> Document {
    let mut d = Document::new("Robots help people");
    for i in 1..=count {
        d.add_snippet(&i.to_string());
    }
    d
}

fn texts(h: &H) -> String {
    let doc = &h.state().tabs[0].doc;
    let texts: Vec<&str> = doc.snippets.iter().map(|s| s.text.as_str()).collect();
    texts.join(" ")
}

/// The name of the "up" or "down" button of snippet `n` of `count`.
fn button(way: &str, n: usize, count: usize) -> String {
    let mut args = FluentArgs::new();
    args.set("n", n);
    args.set("count", count);
    t_args(&format!("snippet.move_{way}_name"), &args)
}

fn focused(h: &H, name: &str) -> bool {
    h.get_by_label(name).is_focused()
}

#[test]
fn a_click_moves_a_snippet_one_place_in_one_step() {
    let mut h = harness_with(doc_with(3));
    h.get_by_label(&button("down", 1, 3)).click();
    h.run();
    assert_eq!(texts(&h), "2 1 3");
    h.get_by_label(&button("up", 3, 3)).click();
    h.run();
    assert_eq!(texts(&h), "2 3 1");
    assert_eq!(h.state().tabs[0].history.undo.len(), 2);
    let greyed = |name: &str| {
        let node = h.get_by_role_and_label(accesskit::Role::Button, name);
        node.accesskit_node().is_disabled()
    };
    assert!(greyed(&button("up", 1, 3)) && greyed(&button("down", 3, 3)));
    assert!(!greyed(&button("down", 1, 3)) && !greyed(&button("up", 3, 3)));
}

/// The focus stays on the button of the snippet that moves; at the end of
/// the list, where that button is greyed out, it goes to the other one.
#[test]
fn the_keyboard_moves_a_snippet_all_the_way() {
    let mut h = harness_with(doc_with(3));
    h.get_by_label(&button("down", 1, 3)).focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(texts(&h), "2 1 3");
    assert!(focused(&h, &button("down", 2, 3)));
    h.key_press(Key::Space);
    h.run();
    assert_eq!(texts(&h), "2 3 1");
    assert!(focused(&h, &button("up", 3, 3)), "the way back");
    for _ in 0..2 {
        h.key_press(Key::Enter);
        h.run();
    }
    assert_eq!(texts(&h), "1 2 3");
    assert!(focused(&h, &button("down", 1, 3)));
    // Undo works from the button.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(texts(&h), "2 1 3");
}

/// A snippet moved with the keyboard stays in view in a long list.
#[test]
fn a_moved_snippet_stays_in_view() {
    let mut h = harness_with(doc_with(30));
    h.get_by_label(&button("down", 1, 30)).focus();
    h.run();
    for n in 2..=30 {
        h.key_press(Key::Enter);
        h.run();
        let way = if n == 30 { "up" } else { "down" };
        let name = button(way, n, 30);
        let node = h.get_by_label(&name);
        assert!(node.is_focused(), "at {n}");
        let window = h.ctx.content_rect().shrink2(eframe::egui::vec2(0.0, 26.0));
        assert!(window.contains_rect(node.rect()), "{n}: {:?}", node.rect());
    }
    assert!(texts(&h).ends_with("30 1"));
}
