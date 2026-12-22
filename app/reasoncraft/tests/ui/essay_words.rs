//! The Essay tab names the role and rating of a statement in words.

use crate::essay::{box_with_text, harness_with, rated_doc};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use reasoncraft::i18n::t;
use reasoncraft_core::{Acceptance, BoxKind, CardKind, Parent, SourceRating, SourceType};

/// Role and rating are told in words, on screen and in the row's name, not
/// only by colour, dots and marks.
#[test]
fn a_statement_says_its_role_and_rating() {
    let (mut d, cards) = rated_doc();
    let objection = box_with_text(&d, "Strong objection");
    d.set_acceptance(objection, Some(Acceptance::Accept))
        .unwrap();
    d.set_acceptance(d.root, Some(Acceptance::Unsure)).unwrap();
    let kind = BoxKind::Source {
        source_type: SourceType::Data,
    };
    let source = d.add_box(Parent::Box(objection), kind, "A count").unwrap();
    d.set_source_rating(source, Some(SourceRating::Solid))
        .unwrap();
    d.add_card(Parent::Card(cards[1]), CardKind::Objection, "An answer")
        .unwrap();
    let mut h = harness_with(d);
    h.run();
    let rows = [
        ("Claim, doubted", "Cities should ban cars"),
        ("Objection, strongly opposes, accepted", "Strong objection"),
        ("Source: Data, rated Solid", "A count"),
        ("Rebuttal", "An answer"),
        ("Reason", "Plain reason"),
        ("Reason, weakly supports", "Weak reason"),
        ("Reason, does not support", "Nil reason"),
    ];
    let intro = t("essay.intro");
    for (i, (what, text)) in rows.iter().enumerate() {
        let name = match i {
            0 => format!("{intro}: {what}: {text}"),
            _ => format!("{what}: {text}"),
        };
        h.get_by_role_and_label(Role::ListItem, &name)
            .scroll_to_me();
        h.run();
        let painted = crate::common::painted_texts(&h);
        assert!(painted.iter().any(|(p, _)| p == what), "{what} shows");
    }
    // The marks are off: the words that stand for them are too.
    h.state_mut().settings.show_markers = false;
    h.run();
    h.get_by_role_and_label(
        Role::ListItem,
        "Objection, strongly opposes: Strong objection",
    );
}
