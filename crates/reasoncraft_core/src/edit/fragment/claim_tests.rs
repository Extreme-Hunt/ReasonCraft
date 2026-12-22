//! Pasting a copied parked claim. Argdown import makes one for every
//! top-level statement after the first.

use super::*;
use crate::file::{open, save};
use crate::model::{Acceptance, SourceType};

/// A map with a parked claim of each shape: bare, with a card, a source
/// and a note under it, with only a note, and with a category.
struct Claims {
    doc: Document,
    bare: Item,
    argued: Item,
    noted: Item,
    grouped: Item,
}

fn parked_claim(d: &mut Document, text: &str) -> NodeId {
    let id = NodeId::new();
    d.boxes.insert(id, BoxNode::new(id, BoxKind::Claim, text));
    d.parking.push(Item::Box(id));
    id
}

fn source() -> BoxKind {
    BoxKind::Source {
        source_type: SourceType::Web,
    }
}

fn claims() -> Claims {
    let mut doc = Document::new("Root");
    let bare = parked_claim(&mut doc, "bare");
    let argued = parked_claim(&mut doc, "argued");
    doc.boxes[&argued].acceptance = Some(Acceptance::Accept);
    let under = Parent::Box(argued);
    let (_, p) = doc.add_card(under, CardKind::Objection, "but").unwrap();
    doc.add_card(Parent::Box(p), CardKind::Reason, "deep")
        .unwrap();
    doc.add_box(under, source(), "src").unwrap();
    doc.add_box(under, BoxKind::Note, "note").unwrap();
    let noted = parked_claim(&mut doc, "noted");
    doc.boxes[&noted].acceptance = Some(Acceptance::Reject);
    doc.add_box(Parent::Box(noted), BoxKind::Note, "memo")
        .unwrap();
    let grouped = parked_claim(&mut doc, "grouped");
    let under = Parent::Box(grouped);
    let c = doc.add_box(under, BoxKind::Category, "group").unwrap();
    doc.add_box(Parent::Box(c), BoxKind::Category, "sub")
        .unwrap();
    doc.add_box(under, BoxKind::Note, "aside").unwrap();
    doc.validate().unwrap();
    Claims {
        doc,
        bare: Item::Box(bare),
        argued: Item::Box(argued),
        noted: Item::Box(noted),
        grouped: Item::Box(grouped),
    }
}

/// `d` is sound, and saving and opening it gives the same map.
fn check_file(d: &Document) {
    assert_eq!(d.validate(), Ok(()));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.rcraft");
    save(d, &path).unwrap();
    assert_eq!(&open(&path).unwrap(), d);
}

/// The texts of `item` and everything under it, sorted.
fn texts(d: &Document, item: Item) -> Vec<String> {
    let mut all = d.descendants(item);
    all.push(item);
    let mut out: Vec<_> = all
        .iter()
        .filter_map(|i| match i {
            Item::Box(b) => Some(d.boxes[b].text.clone()),
            Item::Card(_) => None,
        })
        .collect();
    out.sort();
    out
}

fn premise(d: &Document, item: Item) -> &BoxNode {
    let Item::Card(c) = item else {
        panic!("a card, not {item:?}")
    };
    assert_eq!(d.cards[&c].kind, CardKind::Reason);
    assert_eq!(d.cards[&c].premises.len(), 1);
    &d.boxes[&d.cards[&c].premises[0]]
}

#[test]
fn a_claim_pasted_on_a_claim_premise_or_card_becomes_a_reason() {
    let Claims {
        mut doc,
        bare,
        argued,
        ..
    } = claims();
    let root = Parent::Box(doc.root);
    let (card, p) = doc.add_card(root, CardKind::Reason, "p").unwrap();
    let Item::Box(other_claim) = bare else {
        panic!("a box")
    };
    let targets = [
        root,
        Parent::Box(p),
        Parent::Card(card),
        Parent::Box(other_claim),
    ];
    for to in targets {
        for claim in [bare, argued] {
            let copied = doc.copy_fragment(claim).unwrap();
            assert!(doc.can_paste(&copied, to));
            let new = doc.paste_fragment(&copied, to).unwrap();
            assert_eq!(doc.owner_of(new), Some(to));
            let top = premise(&doc, new);
            assert_eq!(top.kind, BoxKind::Premise);
            let Item::Box(old) = claim else {
                panic!("a box")
            };
            assert_eq!(top.acceptance, copied.boxes[&old].acceptance);
            assert_eq!(top.children.len(), copied.boxes[&old].children.len());
            let copied_texts = copied.boxes.values().map(|b| b.text.clone());
            let mut copied_texts: Vec<_> = copied_texts.collect();
            copied_texts.sort();
            assert_eq!(texts(&doc, new), copied_texts, "everything under it");
            check_file(&doc);
        }
    }
}

/// A premise holds no categories: they go to the parking area, whole.
#[test]
fn categories_of_a_claim_pasted_as_a_reason_are_parked() {
    let Claims {
        mut doc, grouped, ..
    } = claims();
    let copied = doc.copy_fragment(grouped).unwrap();
    doc.remove_item(grouped, crate::RemoveMode::Branch).unwrap();
    let before = doc.parking.len();
    let new = doc.paste_fragment(&copied, Parent::Box(doc.root)).unwrap();
    assert_eq!(texts(&doc, new), ["aside", "grouped"]);
    assert_eq!(doc.parking.len(), before + 1);
    assert_eq!(texts(&doc, *doc.parking.last().unwrap()), ["group", "sub"]);
    check_file(&doc);
}

#[test]
fn a_claim_pasted_on_a_category_becomes_one_if_its_children_may_stay() {
    let Claims {
        mut doc,
        bare,
        argued,
        noted,
        grouped,
    } = claims();
    let c = doc
        .add_box(Parent::Box(doc.root), BoxKind::Category, "C")
        .unwrap();
    let to = Parent::Box(c);
    for claim in [bare, noted, grouped] {
        let copied = doc.copy_fragment(claim).unwrap();
        assert!(doc.can_paste(&copied, to));
        let new = doc.paste_fragment(&copied, to).unwrap();
        let Item::Box(b) = new else { panic!("a box") };
        assert_eq!(doc.boxes[&b].kind, BoxKind::Category);
        assert_eq!(doc.boxes[&b].acceptance, None, "categories take no rating");
        assert_eq!(texts(&doc, new), texts(&doc, claim));
        check_file(&doc);
    }
    let copied = doc.copy_fragment(argued).unwrap();
    let before = doc.clone();
    assert!(!doc.can_paste(&copied, to));
    assert_eq!(
        doc.paste_fragment(&copied, to),
        Err(EditError::NotAllowed),
        "a category holds no cards or sources"
    );
    assert_eq!(doc, before);
}

#[test]
fn a_claim_pasted_with_nothing_selected_stays_a_parked_claim() {
    let Claims { mut doc, .. } = claims();
    for claim in doc.parking.clone() {
        let copied = doc.copy_fragment(claim).unwrap();
        doc.remove_item(claim, crate::RemoveMode::Branch).unwrap();
        let new = doc.paste_fragment(&copied, Parent::Parking).unwrap();
        let again = doc.copy_fragment(new).unwrap();
        assert_eq!(again.plain_text(), copied.plain_text());
        let Item::Box(b) = new else { panic!("a box") };
        assert_eq!(doc.boxes[&b].kind, BoxKind::Claim);
        assert_eq!(doc.boxes.len(), claims().doc.boxes.len());
        check_file(&doc);
    }
}

#[test]
fn a_claim_is_refused_where_nothing_like_it_fits() {
    let Claims { mut doc, bare, .. } = claims();
    let root = Parent::Box(doc.root);
    let note = doc.add_box(root, BoxKind::Note, "n").unwrap();
    let src = doc.add_box(root, source(), "s").unwrap();
    doc.add_box(root, BoxKind::Category, "c").unwrap();
    let copied = doc.copy_fragment(bare).unwrap();
    // The root holds categories, so it takes no cards.
    for to in [Parent::Box(note), Parent::Box(src), root] {
        let before = doc.clone();
        assert!(!doc.can_paste(&copied, to));
        assert_eq!(doc.paste_fragment(&copied, to), Err(EditError::NotAllowed));
        assert_eq!(doc, before);
    }
}
