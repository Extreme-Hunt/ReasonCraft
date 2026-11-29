//! Deleting a branch takes time in proportion to its size. Each removed
//! item used to leave the document maps with a `shift_remove`, which moves
//! every later entry: quadratic, minutes for a 100,000-level branch.

use std::time::{Duration, Instant};

use reasoncraft_core::RemoveMode;
use reasoncraft_core::fixtures::deep_chain;

#[test]
#[ignore = "timing: run in release"]
fn deleting_a_huge_branch_is_linear() {
    let (mut doc, _) = deep_chain(100_000);
    let first = doc.boxes[&doc.root].children[0];
    let start = Instant::now();
    doc.remove_item(first, RemoveMode::Branch).unwrap();
    let took = start.elapsed();
    assert_eq!(doc.boxes.len(), 1);
    assert!(doc.cards.is_empty());
    assert!(
        took < Duration::from_secs(1),
        "deleting the branch took {took:?}"
    );
}
