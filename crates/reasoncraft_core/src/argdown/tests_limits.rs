//! What the import refuses, and that an export within it reads back.

use super::{ArgdownError, MAX_IMPORT_BOXES, MAX_NESTING, from_argdown, reads_back, to_argdown};
use crate::fixtures::deep_chain;
use crate::model::{BoxKind, BoxNode, Document};
use crate::{EditError, Item, MAX_DEPTH, NodeId, Parent};

/// `text`, exported from `doc`, read and exported again.
fn round_trip(doc: &Document, text: &str) -> String {
    assert!(reads_back(doc, text.len()));
    let (back, report) = from_argdown(text).unwrap();
    back.validate().unwrap();
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    assert_eq!(back.boxes.len(), doc.boxes.len());
    to_argdown(&back)
}

/// Categories nested as deep as a map goes: each level is one more level
/// of relation lines.
#[test]
fn the_deepest_grouping_map_reads_back() {
    let mut doc = Document::new("Topic");
    let mut at = doc.root;
    let mut levels = 0;
    let refused = loop {
        match doc.add_box(
            Parent::Box(at),
            BoxKind::Category,
            &format!("Level {levels}"),
        ) {
            Ok(id) => at = id,
            Err(e) => break e,
        }
        levels += 1;
    };
    assert!(matches!(refused, EditError::TooDeep));
    assert_eq!(levels, MAX_DEPTH);
    let text = to_argdown(&doc);
    assert_eq!(round_trip(&doc, &text), text);
}

#[test]
fn the_deepest_chain_of_reasons_reads_back() {
    let (doc, _) = deep_chain(MAX_DEPTH);
    let text = to_argdown(&doc);
    assert_eq!(round_trip(&doc, &text), text);
}

/// Relations written by hand nest as deep as a map; one more is refused.
/// Both on the small stack of a worker thread.
#[test]
fn relations_nest_as_deep_as_a_map_and_no_deeper() {
    let nested = |levels: usize| {
        let mut src = String::from("[A]: a\n");
        for d in 1..=levels {
            src.push_str(&format!("{}<+ [B{d}]: b{d}\n", " ".repeat(d)));
        }
        src
    };
    let work = move || {
        let (doc, report) = from_argdown(&nested(MAX_NESTING)).unwrap();
        assert!(report.notes.is_empty(), "{:?}", report.notes);
        assert!(doc.parking.is_empty());
        let deepest = (doc.boxes.keys()).filter_map(|b| doc.depth_of(Item::Box(*b)));
        assert_eq!(deepest.max(), Some(MAX_DEPTH));
        let line = MAX_NESTING + 2;
        for levels in [MAX_NESTING + 1, 3 * MAX_NESTING] {
            assert!(matches!(
                from_argdown(&nested(levels)),
                Err(ArgdownError::TooDeep { line: l }) if l == line
            ));
        }
    };
    let worker = std::thread::Builder::new().stack_size(1024 * 1024);
    worker.spawn(work).unwrap().join().unwrap();
}

/// [`reads_back`] says for an export what the import then does.
#[test]
fn an_export_past_the_limits_is_known_not_to_read_back() {
    let grouping = |boxes: usize, words: &str| {
        let mut doc = Document::new("Topic");
        let root = doc.root;
        // Built directly: thousands of edits would check the map each time.
        for i in 1..boxes {
            let id = NodeId::new();
            let node = BoxNode::new(id, BoxKind::Category, &format!("{i} {words}"));
            doc.boxes.insert(id, node);
            doc.boxes[&root].children.push(Item::Box(id));
        }
        doc
    };
    let full = grouping(MAX_IMPORT_BOXES, "");
    let text = to_argdown(&full);
    assert!(reads_back(&full, text.len()) && from_argdown(&text).is_ok());

    let over = grouping(MAX_IMPORT_BOXES + 1, "");
    let text = to_argdown(&over);
    assert!(!reads_back(&over, text.len()));
    assert!(matches!(
        from_argdown(&text),
        Err(ArgdownError::TooManyBoxes)
    ));

    let large = grouping(60, &"long text ".repeat(4000));
    let text = to_argdown(&large);
    assert!(!reads_back(&large, text.len()));
    assert!(matches!(from_argdown(&text), Err(ArgdownError::TooLarge)));
}
