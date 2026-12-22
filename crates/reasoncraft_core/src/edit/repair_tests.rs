use super::*;
use crate::model::{Acceptance, ImageRef};

/// root ← card [p, q]; p ← note; q ← a card [r]; a parked category.
fn sample() -> (Document, CardId, NodeId) {
    let mut d = Document::new("root");
    let (card, p) = d
        .add_card(Parent::Box(d.root), CardKind::Reason, "p")
        .unwrap();
    d.add_box(Parent::Box(p), BoxKind::Note, "note").unwrap();
    let q = d.add_premise(card, None, "q").unwrap();
    d.add_card(Parent::Box(q), CardKind::Objection, "r")
        .unwrap();
    d.add_loose(crate::NewLoose::Category, "group");
    (d, card, p)
}

#[test]
fn a_sound_map_stays_as_it_is() {
    let (d, ..) = sample();
    assert_eq!(d.repaired(), d);
}

/// Every card keeps its kind and exactly the premises it lists: none in
/// another card, no blank one unless it had none.
fn check_cards(name: &str, d: &Document, fixed: &Document) {
    for (id, card) in &d.cards {
        let after = &fixed.cards[id];
        assert_eq!(after.kind, card.kind, "{name}");
        if card.premises.is_empty() {
            assert_eq!(after.premises.len(), 1, "{name}");
        } else {
            assert_eq!(after.premises, card.premises, "{name}");
        }
    }
}

#[test]
fn every_fault_is_repaired_and_no_text_lost() {
    type Fault = fn(&mut Document, CardId, NodeId);
    let faults: [(&str, Fault); 15] = [
        ("claim under a premise", |d, _, p| {
            let Item::Box(n) = d.boxes[&p].children[0] else {
                panic!("the note")
            };
            d.boxes[&n].kind = BoxKind::Claim;
        }),
        ("missing child", |d, _, p| {
            d.boxes[&p].children.push(Item::Card(CardId::new()));
        }),
        ("owned twice", |d, card, _| {
            d.parking.push(Item::Card(card));
        }),
        ("owned by nothing", |d, _, _| {
            let root = d.root;
            d.boxes[&root].children.clear();
        }),
        ("a cycle", |d, card, p| {
            let root = d.root;
            d.boxes[&root].children.clear();
            d.boxes[&p].children.push(Item::Card(card));
        }),
        ("a cycle through an objection", |d, card, p| {
            let root = d.root;
            d.boxes[&root].children.clear();
            d.cards[&card].kind = CardKind::Objection;
            d.boxes[&p].children.push(Item::Card(card));
        }),
        ("a premise that is a box's child too", |d, _, p| {
            let root = d.root;
            d.boxes[&root].children.insert(0, Item::Box(p));
        }),
        ("no premises", |d, card, _| {
            d.cards[&card].premises.clear();
        }),
        ("premise parked", |d, card, p| {
            d.cards[&card].premises.retain(|x| *x != p);
            d.parking.push(Item::Box(p));
        }),
        ("a premise that is a note", |d, _, p| {
            d.boxes[&p].kind = BoxKind::Note;
            d.boxes[&p].acceptance = Some(Acceptance::Accept);
            d.boxes[&p].image = Some(ImageRef::new("a.png".into(), 1.0));
        }),
        ("cards beside categories", |d, _, _| {
            let (root, group) = (d.root, d.parking.remove(0));
            d.boxes[&root].children.push(group);
        }),
        ("no root", |d, _, _| d.root = NodeId::new()),
        ("the root under a premise", |d, _, p| {
            let root = d.root;
            d.boxes[&p].children.push(Item::Box(root));
        }),
        ("wrong keys", |d, card, p| {
            d.boxes[&p].id = NodeId::new();
            d.cards[&card].id = CardId::new();
        }),
        ("comments with one id", |d, _, p| {
            d.add_comment(p, "a", "one", None).unwrap();
            let again = d.boxes[&p].comments[0].clone();
            d.boxes[&p].comments.push(again);
        }),
    ];
    for (name, fault) in faults {
        let (mut d, card, p) = sample();
        fault(&mut d, card, p);
        assert!(d.validate().is_err(), "{name}: a fault");
        let fixed = d.repaired();
        assert_eq!(fixed.validate(), Ok(()), "{name}");
        for (id, node) in &d.boxes {
            assert_eq!(fixed.boxes[id].text, node.text, "{name}");
            assert_eq!(fixed.boxes[id].comments.len(), node.comments.len());
        }
        check_cards(name, &d, &fixed);
    }
}

/// What hangs under a detached cycle keeps its place there, whichever of
/// them comes first in the file.
#[test]
fn a_branch_under_a_cycle_stays_in_it() {
    let (mut d, card, p) = sample();
    let (extra, _) = d
        .add_card(Parent::Box(p), CardKind::Objection, "x")
        .unwrap();
    d.cards.move_index(d.cards.get_index_of(&extra).unwrap(), 0);
    let root = d.root;
    d.boxes[&root].children.clear();
    d.boxes[&p].children.push(Item::Card(card));
    let fixed = d.repaired();
    assert_eq!(fixed.validate(), Ok(()));
    check_cards("a branch under a cycle", &d, &fixed);
    assert!(fixed.boxes[&p].children.contains(&Item::Card(extra)));
}

/// With the root's id lost, the claim nothing holds is the root, not one
/// in the parking area; the map stays whole.
#[test]
fn an_unowned_claim_becomes_the_missing_root() {
    let (mut d, ..) = sample();
    let loose = NodeId::new();
    let claim = BoxNode::new(loose, BoxKind::Claim, "loose");
    d.boxes.shift_insert(0, loose, claim);
    d.parking.push(Item::Box(loose));
    d.validate().unwrap();
    let mut broken = d.clone();
    broken.root = NodeId::new();
    assert_eq!(broken.repaired(), d);
}
