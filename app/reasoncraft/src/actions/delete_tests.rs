//! Deleting boxes and branches: selection afterwards, and undo.

use reasoncraft_core::Item;

use super::*;

#[test]
fn undo_restores_deleted_branch() {
    let mut a = app();
    apply(&mut a, Action::AddReason);
    for _ in 0..30 {
        apply(&mut a, Action::AddReason);
        apply(&mut a, Action::AddObjection);
    }
    let card = *tab(&a).doc.cards.keys().next().unwrap();
    apply(&mut a, Action::Select(Some(Item::Card(card))));
    let before = tab(&a).doc.clone();
    apply(&mut a, Action::DeleteBranch);
    assert!(tab(&a).doc.cards.len() < before.cards.len());
    apply(&mut a, Action::Undo);
    assert!(tab(&a).doc == before);
}

#[test]
fn delete_selects_owner() {
    let mut a = app();
    apply(&mut a, Action::AddReason);
    apply(&mut a, Action::Delete);
    let t = tab(&a);
    assert!(t.doc.cards.is_empty());
    assert_eq!(t.selection, Some(Item::Box(t.doc.root)));
}
