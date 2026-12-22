//! `can_move` says what `move_item` does, over random documents.

use super::{EditError, MAX_DEPTH, NewLoose, RemoveMode};
use crate::ids::{CardId, Item, NodeId, Parent};
use crate::model::{BoxKind, BoxNode, CardKind, Document, SourceType};

/// A small fixed-seed generator (xorshift), so a failure repeats.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Every item of `d`, and a box and a card that are not in it.
fn items(d: &Document) -> Vec<Item> {
    let boxes = d.boxes.keys().map(|&b| Item::Box(b));
    let cards = d.cards.keys().map(|&c| Item::Card(c));
    let missing = [Item::Box(NodeId::new()), Item::Card(CardId::new())];
    boxes.chain(cards).chain(missing).collect()
}

fn as_parent(item: Item) -> Parent {
    match item {
        Item::Box(b) => Parent::Box(b),
        Item::Card(c) => Parent::Card(c),
    }
}

/// The parking area and every item of [`items`] as a parent.
fn parents(d: &Document) -> Vec<Parent> {
    let mut all: Vec<Parent> = items(d).into_iter().map(as_parent).collect();
    all.push(Parent::Parking);
    all
}

/// A document made by `steps` random edits; refused ones change nothing.
fn random_document(r: &mut Random, steps: usize) -> Document {
    let mut d = Document::new("Claim");
    let source = BoxKind::Source {
        source_type: SourceType::Web,
    };
    for _ in 0..steps {
        let to = r.pick(&parents(&d));
        let item = r.pick(&items(&d));
        match r.below(9) {
            0 | 1 => drop(d.add_card(to, CardKind::Reason, "r")),
            2 => drop(d.add_box(to, BoxKind::Category, "c")),
            3 => drop(d.add_box(to, BoxKind::Note, "n")),
            4 => drop(d.add_box(to, source.clone(), "s")),
            5 => {
                if let Item::Card(c) = item {
                    drop(d.add_premise(c, None, "p"));
                }
            }
            6 => {
                d.add_loose(NewLoose::Card(CardKind::Objection), "o");
            }
            7 => drop(d.move_item(item, to, Some(r.below(3)))),
            // A loose claim, as Argdown import makes; seldom a removal.
            _ if r.below(3) > 0 => {
                let claim = NodeId::new();
                let node = BoxNode::new(claim, BoxKind::Claim, "loose");
                d.boxes.insert(claim, node);
                d.parking.push(Item::Box(claim));
            }
            _ => drop(d.remove_item(item, RemoveMode::KeepChildren)),
        }
    }
    d
}

/// Compare the two for one move; returns what `move_item` said.
fn check(d: &Document, item: Item, to: Parent, index: Option<usize>) -> Result<(), EditError> {
    let mut moved = d.clone();
    let said = moved.move_item(item, to, index);
    assert_eq!(
        d.can_move(item, to),
        said.is_ok(),
        "{item:?} to {to:?} at {index:?}: {said:?}"
    );
    if said.is_err() {
        assert!(moved == *d, "a refused move changed the document");
    }
    said
}

#[test]
fn can_move_agrees_with_move_item() {
    let mut r = Random(0x5eed);
    let (mut moved, mut refused, mut cycles) = (0, 0, 0);
    for _ in 0..40 {
        let d = random_document(&mut r, 30);
        for item in items(&d) {
            for to in parents(&d) {
                let index = r.pick(&[None, Some(0), Some(1), Some(99)]);
                match check(&d, item, to, index) {
                    Ok(()) => moved += 1,
                    Err(EditError::Cycle) => cycles += 1,
                    Err(_) => refused += 1,
                }
            }
        }
    }
    // The documents were varied enough to mean something.
    assert!(
        moved > 500 && refused > 500 && cycles > 50,
        "{moved} moved, {refused} refused, {cycles} cycles"
    );
}

/// At the depth limit, for boxes, cards and premises.
#[test]
fn can_move_knows_the_depth_limit() {
    let mut d = Document::new("Claim");
    let mut at = d.root;
    let mut chain = Vec::new();
    for _ in 0..MAX_DEPTH {
        let (c, p) = d.add_card(Parent::Box(at), CardKind::Reason, "r").unwrap();
        chain.push((c, p));
        at = p;
    }
    let Item::Card(loose) = d.add_loose(NewLoose::Card(CardKind::Reason), "l") else {
        unreachable!()
    };
    let extra = d.add_premise(loose, None, "extra").unwrap();
    d.add_card(Parent::Box(extra), CardKind::Reason, "under")
        .unwrap();
    let mut too_deep = 0;
    for &(card, premise) in &chain[MAX_DEPTH - 4..] {
        for to in [Parent::Box(premise), Parent::Card(card)] {
            for item in [Item::Card(loose), Item::Box(extra)] {
                let said = check(&d, item, to, None);
                too_deep += usize::from(said == Err(EditError::TooDeep));
            }
        }
    }
    assert!(too_deep >= 4, "{too_deep}");
}
