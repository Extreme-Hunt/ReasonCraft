//! Hostile input just under the size limit imports in well under a second
//! (release builds: `cargo test --release -- --ignored`).

use std::time::{Duration, Instant};

use super::{MAX_ARGDOWN_BYTES, from_argdown, to_argdown};
use crate::{CardKind, Document, Parent};

/// `head` followed by `unit` repeated to just under the size limit.
fn fill(head: &str, unit: &str) -> String {
    let n = (MAX_ARGDOWN_BYTES - head.len() - 1) / unit.len();
    format!("{head}{}", unit.repeat(n))
}

/// The shortest of five runs of `work`: the least disturbed by whatever
/// else the machine does.
fn best(work: impl Fn()) -> Duration {
    let run = || {
        let start = Instant::now();
        work();
        start.elapsed()
    };
    (0..5).map(|_| run()).min().unwrap_or_default()
}

fn quick(name: &str, src: &str) {
    assert!(src.len() <= MAX_ARGDOWN_BYTES);
    let start = Instant::now();
    let _ = from_argdown(src);
    let took = start.elapsed();
    assert!(took < Duration::from_secs(1), "{name}: {took:?}");
}

#[test]
#[ignore = "timing: run in release"]
fn unclosed_brackets_are_linear() {
    quick("@[", &fill("[A]: ", "@["));
    quick("@<", &fill("[A]: ", "@<"));
    quick("[", &fill("[A]: ", "["));
    quick("[x](", &fill("[A]: ", "[x]("));
    quick("#(", &fill("[A]: ", "#( "));
}

#[test]
#[ignore = "timing: run in release"]
fn markup_is_linear() {
    quick("*x", &fill("[A]: ", "*x "));
    quick("_x", &fill("[A]: ", "_x "));
    quick("tags", &fill("", "[T]: a #tag\n"));
    quick("comments", &fill("[A]: ", "/* "));
}

#[test]
#[ignore = "timing: run in release"]
fn continuation_lines_are_linear() {
    quick("continuation", &fill("[A]: a\n", "word\n"));
}

#[test]
#[ignore = "timing: run in release"]
fn relations_into_one_target_are_linear() {
    quick("same source", &fill("[A]: a\n", "    <+ [B]\n"));
    quick("many sources", &{
        let mut s = String::from("[A]: a\n");
        let mut k = 0;
        while s.len() < MAX_ARGDOWN_BYTES - 40 {
            s.push_str(&format!("    <- [B{k}]\n"));
            k += 1;
        }
        s
    });
}

#[test]
#[ignore = "timing: run in release"]
fn data_keys_are_linear() {
    let mut keys = String::from("[A]: a {");
    let mut k = 0;
    while keys.len() < MAX_ARGDOWN_BYTES / 2 {
        keys.push_str(&format!("k{k}: v, "));
        k += 1;
    }
    keys.push_str("}\n");
    let refs = fill(&keys, "[A] {x: 1}\n");
    quick("data keys", &refs);
    quick("notes", &fill("[A]: a {notes: [", "\"n\", "));
}

#[test]
#[ignore = "timing: run in release"]
fn refused_relations_at_depth_are_linear() {
    /// `levels` nested statements, the deepest a source refusing the
    /// relations that fill the text up to the size limit.
    fn nested(levels: usize) -> String {
        let mut s = String::new();
        for k in 0..levels {
            s.push_str(&format!("[L{k}]: level\n    <- [L{}]\n\n", k + 1));
        }
        s.push_str(&format!("[L{levels}]: a source {{source: web}}\n"));
        let mut k = 0;
        while s.len() < MAX_ARGDOWN_BYTES - 40 {
            s.push_str(&format!("    <+ [X{k}]: x\n"));
            k += 1;
        }
        s
    }
    // The same length of text, 48 times as deep (just within the import's
    // box limit): about as fast, unless every refused relation walks up the
    // levels above it.
    let time = |levels| {
        let src = nested(levels);
        best(|| drop(from_argdown(&src)))
    };
    let (shallow, deep) = (time(100), time(4_800));
    let ratio = deep.as_secs_f64() / shallow.as_secs_f64();
    assert!(ratio < 2.0, "{shallow:?} at 100 levels, {deep:?} at 4,800");
}

/// Eight times the boxes with one text take about eight times as long to
/// write, where trying every number for each title takes 64 times.
#[test]
#[ignore = "timing: run in release"]
fn titles_of_the_same_text_are_linear() {
    let time = |n: usize| {
        let mut doc = Document::new("Claim");
        for _ in 0..n {
            doc.add_card(Parent::Box(doc.root), CardKind::Reason, "Same")
                .unwrap();
        }
        best(|| drop(to_argdown(&doc)))
    };
    let (few, many) = (time(500), time(4_000));
    let ratio = many.as_secs_f64() / few.as_secs_f64();
    assert!(ratio < 24.0, "{few:?} for 500, {many:?} for 4,000");
}
