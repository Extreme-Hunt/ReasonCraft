//! The map for screen readers: the canvas says what is selected, has a
//! node per box and card (on screen or not) with the selection as its
//! active descendant, which a screen reader can focus or scroll to, describes "Move to…", and the inline editor is named by
//! the box it edits.

use super::*;
use reasoncraft_core::Acceptance;

/// The canvas node: its value and its description.
fn canvas(h: &H) -> (String, Option<String>) {
    let node = h.get_by_role(accesskit::Role::Canvas);
    let n = node.accesskit_node();
    (n.value().unwrap_or_default(), n.description())
}

/// The label of the canvas's active descendant, if it has one.
fn active(h: &H) -> Option<String> {
    let node = h.get_by_role(accesskit::Role::Canvas);
    let n = node.accesskit_node();
    n.active_descendant().and_then(|d| d.label())
}

fn reason_text(n: usize) -> String {
    let mut args = FluentArgs::new();
    args.set("n", n);
    args.set("total", 2);
    t_args("a11y.map.position", &args)
}

#[test]
fn the_canvas_says_what_is_selected() {
    let (mut h, reason) = sample_harness();
    act(&mut h, Action::Select(None));
    let (value, _) = canvas(&h);
    assert_eq!(value, t("a11y.map.nothing"));
    assert_eq!(active(&h), None);

    act(&mut h, Action::Select(Some(Item::Box(reason))));
    act(&mut h, Action::SetAcceptance(Some(Acceptance::Accept)));
    let (value, _) = canvas(&h);
    for part in [
        t("a11y.map.supports"),
        t("a11y.map.accept"),
        "They recieve love".to_owned(),
    ] {
        assert!(value.contains(&part), "{part:?} in {value:?}");
    }
    // The card of the reason is first of the root's two cards.
    let card = h.state().tabs[0]
        .doc
        .cards
        .values()
        .find(|c| c.premises.contains(&reason))
        .unwrap()
        .id;
    act(&mut h, Action::Select(Some(Item::Card(card))));
    let (value, _) = canvas(&h);
    assert!(value.contains(&reason_text(1)), "{value:?}");
    let mut args = FluentArgs::new();
    args.set("role", t("a11y.map.supports"));
    assert!(value.contains(&t_args("a11y.map.card", &args)), "{value:?}");
}

#[test]
fn boxes_are_nodes_and_the_selection_is_active() {
    let (mut h, _) = sample_harness();
    let root = h.state().tabs[0].doc.root;
    // A node per box and card shown, under the canvas, named by its
    // description.
    let canvas = h.get_by_role(accesskit::Role::Canvas);
    let items: Vec<String> = canvas
        .children()
        .filter(|n| n.accesskit_node().role() == accesskit::Role::TreeItem)
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect();
    assert!(
        items.iter().any(|l| l.contains("They recieve love")),
        "{items:?}"
    );
    assert!(
        items.iter().any(|l| l.contains("They scratch")),
        "{items:?}"
    );
    let claim = items.iter().find(|l| l.contains("Cats are fine pets"));
    assert!(
        claim.is_some_and(|l| l.starts_with(&t("a11y.map.claim"))),
        "{items:?}"
    );
    // The arrows move the active descendant.
    act(&mut h, Action::Select(Some(Item::Box(root))));
    assert!(active(&h).is_some_and(|l| l.contains("Cats are fine pets")));
    h.key_press(Key::ArrowDown);
    h.run();
    let now = active(&h).expect("an active descendant");
    assert!(!now.contains("Cats are fine pets"), "{now:?}");
}

#[test]
fn move_to_is_described_and_the_editor_is_named() {
    let (mut h, reason) = sample_harness();
    act(&mut h, Action::Select(Some(Item::Box(reason))));
    act(&mut h, Action::StartConnect);
    let (_, description) = canvas(&h);
    let description = description.expect("Move to… is described");
    assert!(description.contains("They recieve love"), "{description:?}");
    act(&mut h, Action::CancelConnect);
    assert_eq!(canvas(&h).1, None);

    act(&mut h, Action::Select(Some(Item::Box(reason))));
    act(&mut h, Action::Edit);
    let mut args = FluentArgs::new();
    args.set("what", t("a11y.map.supports"));
    let name = t_args("a11y.map.editing", &args);
    let editor = h.get_by_role(accesskit::Role::MultilineTextInput);
    assert_eq!(editor.accesskit_node().label(), Some(name));
}

/// The tree items under the canvas, with their labels.
fn tree_items(h: &H) -> Vec<(String, egui::Rect)> {
    let canvas = h.get_by_role(accesskit::Role::Canvas);
    canvas
        .children()
        .filter(|n| n.accesskit_node().role() == accesskit::Role::TreeItem)
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .collect()
}

fn canvas_rect(h: &H) -> egui::Rect {
    h.state().tabs[0].viewport.expect("the map has been shown")
}

/// Pan the map far away from its items.
fn pan_away(h: &mut H) {
    h.state_mut().tabs[0].camera.offset += egui::vec2(-20_000.0, 15_000.0);
    h.run();
}

#[test]
fn off_screen_items_are_nodes_too() {
    let (mut h, _) = sample_harness();
    let doc = &h.state().tabs[0].doc;
    let total = doc.boxes.len() + doc.cards.len();
    pan_away(&mut h);
    let items = tree_items(&h);
    assert_eq!(items.len(), total, "{items:?}");
    for text in ["Cats are fine pets", "They recieve love", "They scratch"] {
        assert!(items.iter().any(|(l, _)| l.contains(text)), "{text}");
    }
    let view = canvas_rect(&h);
    assert!(items.iter().all(|(_, r)| !view.intersects(*r)));
}

#[test]
fn screen_reader_focus_selects_and_reveals() {
    let (mut h, _) = sample_harness();
    pan_away(&mut h);
    scratch_item(&h).focus();
    h.run();
    let tab = &h.state().tabs[0];
    // The first item named after the objection is its card.
    let card = tab
        .doc
        .cards
        .values()
        .find(|c| {
            c.premises
                .iter()
                .any(|p| tab.doc.boxes[p].text == "They scratch")
        })
        .unwrap()
        .id;
    assert_eq!(tab.selection, Some(Item::Card(card)));
    let view = canvas_rect(&h);
    let node = scratch_item(&h);
    assert!(
        view.intersects(node.rect()),
        "{:?} in {view:?}",
        node.rect()
    );
    // The map has the keyboard focus, and AccessKit reports the focus on
    // its active descendant, the selected item.
    assert!(scratch_item(&h).is_focused());
    assert_eq!(
        h.ctx.memory(|m| m.focused()),
        Some(reasoncraft::canvas::canvas_id())
    );
}

#[test]
fn scroll_into_view_reveals_without_selecting() {
    let (mut h, _) = sample_harness();
    act(&mut h, Action::Select(None));
    pan_away(&mut h);
    scratch_item(&h).scroll_to_me();
    h.run();
    assert_eq!(h.state().tabs[0].selection, None);
    let view = canvas_rect(&h);
    let node = scratch_item(&h);
    assert!(
        view.intersects(node.rect()),
        "{:?} in {view:?}",
        node.rect()
    );
}

#[test]
fn five_hundred_boxes_each_get_a_node() {
    let mut d = Document::new("Claim");
    for n in 0..500 {
        d.add_card(
            Parent::Box(d.root),
            CardKind::Reason,
            &format!("Reason {n}"),
        )
        .unwrap();
    }
    let total = d.boxes.len() + d.cards.len();
    let h = harness(app_with_doc(d));
    assert_eq!(tree_items(&h).len(), total);
}

/// The map's tree item for "They scratch" (the outline has a row of the
/// same text).
fn scratch_item(h: &H) -> egui_kittest::Node<'_> {
    h.get_all_by_role(accesskit::Role::TreeItem)
        .find(|n| {
            let label = n.accesskit_node().label();
            label.is_some_and(|l| l.contains("They scratch"))
        })
        .expect("a tree item for the objection")
}
