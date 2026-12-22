//! Making an unsound document sound, for recovery copies.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::ids::{CardId, Item, NodeId, Parent};
use crate::model::{BoxKind, BoxNode, Card, CardKind, Document};
use crate::rules::{BoxRating, can_attach};

impl Document {
    /// A copy that passes [`Document::validate`], with every box, card and
    /// text: an item that may not be where it is, or is nowhere, goes to
    /// the parking area with what is under it (a premise no card lists as
    /// the premise of a new reason card). Cards keep their kind and their
    /// premises. Only what its box cannot carry (a rating, a
    /// note's image) is dropped.
    pub(crate) fn repaired(&self) -> Document {
        let mut doc = self.clone();
        doc.parking.clear();
        for (&id, node) in &mut doc.boxes {
            node.id = id;
            node.children.clear();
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
        // Who holds what: a card's premise list wins over any other place.
        let mut owners: HashMap<Item, Item> = HashMap::new();
        for &b in self.boxes.keys() {
            let owner = Item::Box(b);
            owners.extend(self.child_items(owner).into_iter().map(|i| (i, owner)));
        }
        for &c in self.cards.keys() {
            let owner = Item::Card(c);
            owners.extend(self.child_items(owner).into_iter().map(|i| (i, owner)));
        }
        // Without its root the map is rooted at the claim nothing holds, or
        // else at a new, empty one.
        if doc.boxes.get(&doc.root).map(|n| &n.kind) != Some(&BoxKind::Claim) {
            let free = |id: &NodeId| {
                let item = Item::Box(*id);
                !owners.contains_key(&item) && !self.parking.contains(&item)
            };
            let claim = (self.boxes.iter())
                .find(|(id, n)| n.kind == BoxKind::Claim && free(id))
                .map(|(&id, _)| id);
            doc.root = claim.unwrap_or_else(NodeId::new);
            doc.boxes
                .entry(doc.root)
                .or_insert_with(|| BoxNode::new(doc.root, BoxKind::Claim, ""));
        }
        let listed: HashSet<NodeId> = (self.cards.values())
            .flat_map(|c| c.premises.iter().copied())
            .filter(|&p| p != doc.root)
            .collect();
        for p in &listed {
            // A source keeps its type and leaves the card instead.
            if let Some(node) = doc.boxes.get_mut(p)
                && !matches!(node.kind, BoxKind::Source { .. })
            {
                node.kind = BoxKind::Premise;
            }
        }

        for node in doc.boxes.values_mut() {
            if node.kind.rating() != Some(BoxRating::Acceptance) {
                node.acceptance = None;
            }
            if node.kind.rating() != Some(BoxRating::Source) {
                node.source_rating = None;
            }
            if !node.kind.takes_image() {
                node.image = None;
            }
        }

        let mut placed = HashSet::new();
        self.place_under(Item::Box(doc.root), &mut doc, &mut placed, &listed);
        // Then what is parked, and what is reachable from neither: cards
        // first, so that a premise is never taken out of its card.
        let cards = self.cards.keys().map(|&c| Item::Card(c));
        let boxes = self.boxes.keys().map(|&b| Item::Box(b));
        for item in self.parking.iter().copied().chain(cards).chain(boxes) {
            if !self.exists(item) || placed.contains(&item) {
                continue;
            }
            // Start at the top of the branch, or in the cycle it hangs from.
            let mut top = item;
            let mut seen = HashSet::new();
            while seen.insert(top)
                && let Some(&owner) = owners.get(&top)
                && !placed.contains(&owner)
            {
                top = owner;
            }
            if let (Item::Box(p), Some(&card)) = (top, owners.get(&top))
                && listed.contains(&p)
                && !placed.contains(&card)
            {
                top = card;
            }
            doc.park_repaired(top);
            self.place_under(top, &mut doc, &mut placed, &listed);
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
    /// the rules refuse it. Each item is placed once, and a premise in
    /// `listed` only by a card that lists it.
    fn place_under(
        &self,
        top: Item,
        doc: &mut Document,
        placed: &mut HashSet<Item>,
        listed: &HashSet<NodeId>,
    ) {
        placed.insert(top);
        let mut stack = vec![top];
        while let Some(owner) = stack.pop() {
            for child in self.child_items(owner) {
                let elsewhere = matches!((owner, child),
                    (Item::Box(_), Item::Box(b)) if listed.contains(&b));
                if elsewhere || !self.exists(child) || !placed.insert(child) {
                    continue;
                }
                stack.push(child);
                let fits = |b| {
                    let new = doc.new_item(child);
                    new.is_some_and(|new| can_attach(doc, Parent::Box(b), new))
                };
                match (owner, child) {
                    (Item::Card(c), Item::Box(p)) if doc.is_premise(child) => {
                        doc.cards[&c].premises.push(p)
                    }
                    (Item::Card(c), Item::Card(k)) => doc.cards[&c].children.push(k),
                    (Item::Box(b), _) if fits(b) => {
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
}

#[cfg(test)]
#[path = "repair_tests.rs"]
mod tests;
