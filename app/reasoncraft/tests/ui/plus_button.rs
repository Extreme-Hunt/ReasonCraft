//! The "+" button of the selected box stands clear of the box, so it never
//! covers its text, however small or large the map is drawn.

use egui_kittest::kittest::Queryable;
use reasoncraft::actions::Action;
use reasoncraft::i18n::t;
use reasoncraft_core::{CardKind, Document, Item, Parent};

use crate::common;
use crate::zoom_view::on_screen;

#[test]
fn the_plus_button_leaves_the_box_free_at_every_zoom() {
    let mut doc = Document::new("A main claim");
    let (_, premise) = doc
        .add_card(
            Parent::Box(doc.root),
            CardKind::Reason,
            "A premise with enough words to fill its last line up to the edge",
        )
        .unwrap();
    let mut h = common::harness_with_doc(doc);
    for item in [Item::Box(h.state().tabs[0].doc.root), Item::Box(premise)] {
        h.state_mut().push(Action::Select(Some(item)));
        for zoom in [0.03, 0.1, 0.25, 0.5, 0.75, 1.0, 2.0, 4.0] {
            let view = h.state().tabs[0].viewport.unwrap();
            let camera = &mut h.state_mut().tabs[0].camera;
            camera.zoom_to(view.center(), zoom);
            // The box's bottom-right corner in the middle of the view.
            let corner = on_screen(&mut h, item).0.right_bottom();
            h.state_mut().tabs[0].camera.offset += view.center() - corner;
            h.run();
            let shown = on_screen(&mut h, item).0;
            let plus = h.get_by_label(&t("plus.open")).rect();
            assert!(plus.width() >= 23.9 && plus.height() >= 23.9, "{plus:?}");
            // The button is round: its centre is a radius away.
            let gap = shown.distance_to_pos(plus.center()) - plus.width() / 2.0;
            assert!(
                (0.0..3.0).contains(&gap),
                "{gap} at {zoom}: {plus:?}, {shown:?}"
            );
        }
    }
}
