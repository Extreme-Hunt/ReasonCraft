//! Making an unsound document sound, for recovery copies.

use std::collections::HashSet;

use uuid::Uuid;

use crate::ids::{CardId, Item, NodeId, Parent};
use crate::model::{BoxKind, BoxNode, Card, CardKind, Document};
use crate::rules::{BoxRating, NewItem, can_attach};

impl Document {
    /// A copy that passes [`Document::validate`], with every box, card and
    /// text: an item that may not be where it is, or is nowhere, goes to
    /// the parking area with what is under it (a premise as the premise of
    /// a new reason card). Only what its box cannot carry (a rating, a
    /// note's image) is dropped.
    pub(crate) fn repaired(&self) -> Document {
        let mut doc = self.clone();
        doc.parking.clear();
        for (&id, node) in &mut doc.boxes {
            node.id = id;
            node.children.clear();
            if node.kind.rating() != Some(BoxRating::Acceptance) {
                node.acceptance = None;
            }
            if node.kind.rating() != Some(BoxRating::Source) {
                node.source_rating = None;
            }
            if !node.kind.takes_image() {
                node.image = None;
            }
            let mut seen = HashSet::new();
            for comment in &mut node.comments {
                while !seen.insert(comment.id) {
                    comment.id = Uuid::new_v4();
                }
            }
        }
        for (&id, card) in &mut doc.cards {
            card.id = id;
            card.premises.clear();
            card.children.clear();
        }
        let mut seen = HashSet::new();
        for snippet in &mut doc.snippets {
            while !seen.insert(snippet.id) {
                snippet.id = Uuid::new_v4();
            }
        }
        // A missing or unfit root gets a new, empty claim.
        if doc.boxes.get(&doc.root).map(|n| &n.kind) != Some(&BoxKind::Claim) {
            doc.root = NodeId::new();
            let claim = BoxNode::new(doc.root, BoxKind::Claim, "");
            doc.boxes.insert(doc.root, claim);
        }

        let mut placed = HashSet::new();
        self.place_under(Item::Box(doc.root), &mut doc, &mut placed);
        // Then what is parked, what nothing holds, and what is left (a cycle).
        let all = || {
            let boxes = self.boxes.keys().map(|&b| Item::Box(b));
            boxes.chain(self.cards.keys().map(|&c| Item::Card(c)))
        };
        let held: HashSet<Item> = all().flat_map(|i| self.child_items(i)).collect();
        let loose = all().filter(|i| !held.contains(i));
        for item in self.parking.iter().copied().chain(loose).chain(all()) {
            if self.exists(item) && !placed.contains(&item) {
                doc.park_repaired(item);
                self.place_under(item, &mut doc, &mut placed);
            }
        }
        let empty: Vec<CardId> = (doc.cards.values())
            .filter(|c| c.premises.is_empty())
            .map(|c| c.id)
            .collect();
        for card in empty {
            let id = NodeId::new();
            doc.boxes.insert(id, BoxNode::new(id, BoxKind::Premise, ""));
            doc.cards[&card].premises.push(id);
        }
        doc
    }

    /// Put everything this document has under `top`, which `doc` holds
    /// already, in the same place in `doc`, or in its parking area where
    /// the rules refuse it. Each item is placed once.
    fn place_under(&self, top: Item, doc: &mut Document, placed: &mut HashSet<Item>) {
        placed.insert(top);
        let mut stack = vec![top];
        while let Some(owner) = stack.pop() {
            for child in self.child_items(owner) {
                if !self.exists(child) || !placed.insert(child) {
                    continue;
                }
                stack.push(child);
                let premise = self.is_premise(child);
                match (owner, child) {
                    (Item::Card(c), Item::Box(p)) if premise => doc.cards[&c].premises.push(p),
                    (Item::Card(c), Item::Card(k)) => doc.cards[&c].children.push(k),
                    (Item::Box(b), _) if can_attach(doc, Parent::Box(b), doc.new_item(child)) => {
                        doc.boxes[&b].children.push(child);
                    }
                    _ => doc.park_repaired(child),
                }
            }
        }
    }

    fn park_repaired(&mut self, item: Item) {
        let item = match item {
            Item::Box(p) if self.is_premise(item) => {
                let id = CardId::new();
                self.cards
                    .insert(id, Card::new(id, CardKind::Reason, vec![p]));
                Item::Card(id)
            }
            _ => item,
        };
        self.parking.push(item);
    }

    /// What `item`, which exists, is for the structure rules (a premise,
    /// like a claim, goes under no box).
    fn new_item(&self, item: Item) -> NewItem {
        match item {
            Item::Card(c) => NewItem::Card(self.cards[&c].kind.clone()),
            Item::Box(b) => match self.boxes[&b].kind {
                BoxKind::Category => NewItem::Category,
                BoxKind::Source { .. } => NewItem::Source,
                BoxKind::Note => NewItem::Note,
                BoxKind::Claim | BoxKind::Premise => NewItem::Claim,
            },
        }
    }
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn every_fault_is_repaired_and_no_text_lost() {
        type Fault = fn(&mut Document, CardId, NodeId);
        let faults: [(&str, Fault); 13] = [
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
            assert!(d.cards.keys().all(|c| fixed.cards.contains_key(c)));
        }
    }
}
