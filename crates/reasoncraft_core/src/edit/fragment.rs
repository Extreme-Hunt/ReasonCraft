//! Copying a part of a map and pasting it elsewhere, in the same document
//! or another: an item with everything under it, given fresh ids when it
//! is pasted.

use std::collections::HashMap;

use indexmap::IndexMap;
use uuid::Uuid;

use super::EditError;
use crate::caps::MAX_INDENT;
use crate::ids::{CardId, Item, NodeId, Parent};
use crate::model::{BoxKind, BoxNode, Card, CardKind, Document};
use crate::rules::{NewItem, can_attach, kind_accepts};

/// A copied item and everything under it, with the ids it had where it
/// was copied. Pasting gives every box, card and comment a new id, so one
/// fragment can be pasted any number of times.
#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    /// The copied item: a card, or a box other than the root claim (a
    /// parked claim included).
    pub top: Item,
    /// For a copied premise, the kind of the card it was in: pasted, it
    /// becomes the only premise of a new card of that kind.
    pub premise_of: Option<CardKind>,
    pub boxes: IndexMap<NodeId, BoxNode>,
    pub cards: IndexMap<CardId, Card>,
}

impl Fragment {
    /// What `item` is for the structure rules, as it was copied. Nothing
    /// takes a claim, nor an item missing from the fragment.
    fn kind_of(&self, item: Item) -> NewItem {
        let kind = match item {
            Item::Card(c) => self.cards.get(&c).map(|c| NewItem::Card(c.kind.clone())),
            Item::Box(b) => self.boxes.get(&b).and_then(|n| match n.kind {
                BoxKind::Category => Some(NewItem::Category),
                BoxKind::Source { .. } => Some(NewItem::Source),
                BoxKind::Note => Some(NewItem::Note),
                // A copied premise is a card (see `premise_of`).
                BoxKind::Claim | BoxKind::Premise => None,
            }),
        };
        kind.unwrap_or(NewItem::Claim)
    }

    /// The copied top box, when it is a (parked) claim.
    fn claim(&self) -> Option<&BoxNode> {
        match self.top {
            Item::Box(b) => self.boxes.get(&b).filter(|n| n.kind == BoxKind::Claim),
            Item::Card(_) => None,
        }
    }

    /// What the top item becomes when it is pasted under `parent` in `doc`;
    /// [`can_attach`] says whether that may go there. A copied premise is a
    /// card again. A claim stays one only in the parking area: under a
    /// claim, premise or card it becomes a reason, under a category another
    /// category if everything under it may stay there.
    fn new_item(&self, doc: &Document, parent: Parent) -> NewItem {
        if let Some(kind) = &self.premise_of {
            return NewItem::Card(kind.clone());
        }
        let Some(claim) = self.claim() else {
            return self.kind_of(self.top);
        };
        let reason = NewItem::Card(CardKind::Reason);
        let onto = match parent {
            Parent::Parking => return NewItem::Claim,
            Parent::Card(_) => return reason,
            Parent::Box(b) => doc.boxes.get(&b).map(|n| &n.kind),
        };
        let fits = |i: &Item| kind_accepts(&BoxKind::Category, &self.kind_of(*i));
        match onto {
            Some(BoxKind::Claim | BoxKind::Premise) => reason,
            Some(BoxKind::Category) if claim.children.iter().all(fits) => NewItem::Category,
            _ => NewItem::Claim,
        }
    }

    /// The fragment with its claim turned into `new` (a card's premise or a
    /// category), and the items under it that may not stay there, still in
    /// the fragment but under nothing: a premise holds no categories.
    fn with_claim_as(&self, new: NewItem) -> (Fragment, Vec<Item>) {
        let mut fragment = self.clone();
        let Item::Box(top) = self.top else {
            return (fragment, Vec::new());
        };
        let node = &mut fragment.boxes[&top];
        match new {
            NewItem::Card(kind) => {
                node.kind = BoxKind::Premise;
                fragment.premise_of = Some(kind);
            }
            NewItem::Category => {
                node.kind = BoxKind::Category;
                node.acceptance = None;
            }
            NewItem::Claim | NewItem::Source | NewItem::Note => return (fragment, Vec::new()),
        }
        let (kept, loose) = std::mem::take(&mut node.children)
            .into_iter()
            .partition(|&i| kind_accepts(&node.kind, &self.kind_of(i)));
        node.children = kept;
        (fragment, loose)
    }

    /// The image assets the fragment's boxes show.
    pub fn assets(&self) -> impl Iterator<Item = &str> {
        self.boxes
            .values()
            .filter_map(|b| b.image.as_ref())
            .map(|i| i.asset.as_str())
    }

    /// The fragment's text, one box per line, indented two spaces a level
    /// (cards add no level) up to [`MAX_INDENT`] levels, in the order the
    /// map shows them: what goes on the system clipboard for other
    /// programs. It walks with its own stack, so any depth fits.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        let mut stack = vec![(self.top, 0)];
        // Bounded by the item count, so even a damaged cycle ends.
        let mut budget = self.boxes.len() + self.cards.len();
        while let Some((item, depth)) = stack.pop() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            // Pushed last to first, so they come off in order.
            match item {
                Item::Card(c) => {
                    let Some(card) = self.cards.get(&c) else {
                        continue;
                    };
                    let kids = card.children.iter().map(|&k| (Item::Card(k), depth + 1));
                    let premises = card.premises.iter().map(|&p| (Item::Box(p), depth));
                    let order: Vec<_> = premises.chain(kids).collect();
                    stack.extend(order.into_iter().rev());
                }
                Item::Box(b) => {
                    let Some(node) = self.boxes.get(&b) else {
                        continue;
                    };
                    let indent = "  ".repeat(depth.min(MAX_INDENT));
                    for line in node.text.lines() {
                        out.push_str(&indent);
                        out.push_str(line);
                        out.push('\n');
                    }
                    let first = node.children.iter().filter(|i| self.is_attachment(**i));
                    let rest = node.children.iter().filter(|i| !self.is_attachment(**i));
                    let order: Vec<_> = first.chain(rest).map(|&i| (i, depth + 1)).collect();
                    stack.extend(order.into_iter().rev());
                }
            }
        }
        out
    }

    fn is_attachment(&self, item: Item) -> bool {
        matches!(item, Item::Box(b) if self.boxes.get(&b).is_some_and(|n| n.kind.is_attachment()))
    }
}

impl Document {
    /// A copy of `item` and everything under it; `None` for the root claim
    /// (the whole map) and for an item that does not exist.
    pub fn copy_fragment(&self, item: Item) -> Option<Fragment> {
        if item == Item::Box(self.root) {
            return None;
        }
        let premise_of = match item {
            Item::Box(b) if self.boxes.get(&b)?.kind == BoxKind::Premise => {
                let Some(Parent::Card(c)) = self.owner_of(item) else {
                    return None;
                };
                Some(self.cards.get(&c)?.kind.clone())
            }
            Item::Box(b) => {
                self.boxes.get(&b)?;
                None
            }
            Item::Card(c) => {
                self.cards.get(&c)?;
                None
            }
        };
        let mut fragment = Fragment {
            top: item,
            premise_of,
            boxes: IndexMap::new(),
            cards: IndexMap::new(),
        };
        let mut stack = vec![item];
        // Bounded by the item count, so even a damaged cycle ends.
        let mut budget = self.boxes.len() + self.cards.len();
        while let Some(next) = stack.pop() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            match next {
                Item::Box(b) => {
                    let Some(node) = self.boxes.get(&b) else {
                        continue;
                    };
                    if fragment.boxes.insert(b, node.clone()).is_none() {
                        stack.extend(node.children.iter().copied());
                    }
                }
                Item::Card(c) => {
                    let Some(card) = self.cards.get(&c) else {
                        continue;
                    };
                    if fragment.cards.insert(c, card.clone()).is_none() {
                        stack.extend(card.premises.iter().map(|&p| Item::Box(p)));
                        stack.extend(card.children.iter().map(|&k| Item::Card(k)));
                    }
                }
            }
        }
        Some(fragment)
    }

    /// Whether the structure rules let `fragment` be pasted under `parent`.
    /// Depth is left to [`Self::paste_fragment`], which measures the
    /// fragment.
    pub fn can_paste(&self, fragment: &Fragment, parent: Parent) -> bool {
        can_attach(self, parent, fragment.new_item(self, parent))
    }

    /// Paste a fresh copy of `fragment` at the end of `parent`'s children
    /// and return its new top item (for a copied premise, the new card
    /// holding it). A copied claim becomes the premise of a new reason card
    /// or a category, whichever fits `parent`; what may not stay under it
    /// then goes to the parking area. Refused with
    /// [`EditError::NotAllowed`] where [`Self::can_paste`] says no, and with
    /// [`EditError::TooDeep`] where it would reach past
    /// [`super::MAX_DEPTH`] levels.
    pub fn paste_fragment(
        &mut self,
        fragment: &Fragment,
        parent: Parent,
    ) -> Result<Item, EditError> {
        self.check_parent(parent)?;
        if !self.can_paste(fragment, parent) {
            return Err(EditError::NotAllowed);
        }
        let reshaped = fragment
            .claim()
            .map(|_| fragment.with_claim_as(fragment.new_item(self, parent)));
        let (fragment, loose) = match &reshaped {
            Some((fragment, loose)) => (fragment, loose.as_slice()),
            None => (fragment, &[][..]),
        };
        // A copied premise goes in a new card: it sits at that card's level.
        let placed = match (&fragment.premise_of, fragment.top) {
            (Some(_), Item::Box(_)) => Item::Card(CardId::new()),
            (_, top) => top,
        };
        self.check_depth(parent, placed, fragment.height())?;
        let nodes: HashMap<NodeId, NodeId> =
            fragment.boxes.keys().map(|&b| (b, NodeId::new())).collect();
        let cards: HashMap<CardId, CardId> =
            fragment.cards.keys().map(|&c| (c, CardId::new())).collect();
        let map_item = |item: Item| match item {
            Item::Box(b) => nodes.get(&b).map(|&n| Item::Box(n)),
            Item::Card(c) => cards.get(&c).map(|&n| Item::Card(n)),
        };
        for (old, node) in &fragment.boxes {
            let mut node = node.clone();
            node.id = nodes[old];
            node.children = node.children.iter().filter_map(|&i| map_item(i)).collect();
            for comment in &mut node.comments {
                comment.id = Uuid::new_v4();
            }
            self.boxes.insert(node.id, node);
        }
        for (old, card) in &fragment.cards {
            let mut card = card.clone();
            card.id = cards[old];
            card.premises = card
                .premises
                .iter()
                .filter_map(|p| nodes.get(p).copied())
                .collect();
            card.children = card
                .children
                .iter()
                .filter_map(|k| cards.get(k).copied())
                .collect();
            self.cards.insert(card.id, card);
        }
        let top = map_item(fragment.top).ok_or(EditError::NotFound)?;
        let top = match (&fragment.premise_of, top) {
            (Some(kind), Item::Box(p)) => {
                let card = CardId::new();
                self.cards
                    .insert(card, Card::new(card, kind.clone(), vec![p]));
                Item::Card(card)
            }
            _ => top,
        };
        self.insert_into(parent, top, None)?;
        self.parking
            .extend(loose.iter().filter_map(|&i| map_item(i)));
        self.finish_edit();
        Ok(top)
    }
}

#[cfg(test)]
mod claim_tests;
#[cfg(test)]
mod tests;
