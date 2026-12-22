//! The levels of elbow runs compared with a pairwise reference, on the
//! layouts of random maps, and their speed.

use std::time::{Duration, Instant};

use emath::{Pos2, Vec2, pos2, vec2};

use super::{Run, elbow_turns, levels};
use crate::connector::STUB_PX;
use crate::fixtures::{FixedMeasure, sample_iot_like};
use crate::{
    BoxKind, CardKind, Document, Layout, LayoutDirection, LayoutParams, NewLoose, Parent,
    SourceType, layout,
};

/// The rule behind the order, one pair at a time.
impl Run {
    /// Whether cross coordinate `v` lies strictly inside the run.
    fn covers(&self, v: f32) -> bool {
        const EPS: f32 = 1e-3;
        v > self.child.min(self.port) + EPS && v < self.child.max(self.port) - EPS
    }

    /// Whether this run must turn nearer the parent than `other`: else
    /// `other`'s child leg or this run's port leg would cross a run.
    fn above(&self, other: &Run) -> bool {
        self.covers(other.child) || other.covers(self.port)
    }
}

/// The reference: the level of each run (0 nearest the parent) is one past
/// the deepest run that must be above it. Pairs that must each be above the
/// other cannot avoid a crossing and only need different levels.
fn pairwise_levels(runs: &[Run]) -> Vec<usize> {
    let n = runs.len();
    // `before[a]`: the runs `a` must be above (a clash goes by index).
    let before: Vec<Vec<usize>> = (0..n)
        .map(|a| {
            (0..n)
                .filter(|&b| {
                    let (ab, ba) = (runs[a].above(&runs[b]), runs[b].above(&runs[a]));
                    (ab && !ba) || (ab && ba && a < b)
                })
                .collect()
        })
        .collect();
    let mut waiting = vec![0usize; n];
    for b in before.iter().flatten() {
        waiting[*b] += 1;
    }
    // Longest paths in topological order. A cycle (three or more runs
    // that cannot all avoid crossing) is broken at its lowest index.
    let mut level = vec![0usize; n];
    let mut done = vec![false; n];
    for _ in 0..n {
        let next = (0..n)
            .find(|&i| !done[i] && waiting[i] == 0)
            .or_else(|| (0..n).find(|&i| !done[i]));
        let Some(a) = next else { break };
        done[a] = true;
        for &b in &before[a] {
            waiting[b] = waiting[b].saturating_sub(1);
            if !done[b] {
                level[b] = level[b].max(level[a] + 1);
            }
        }
    }
    level
}

/// A small repeatable random number generator (xorshift).
struct Rng(u64);

impl Rng {
    /// A number below `n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A map of about `steps` items of every kind at random places, with boxes
/// of random heights and some of their own width; every other map is wide
/// (many children under few parents).
fn random_map(seed: u64, steps: usize) -> Document {
    let mut r = Rng(seed * 7919);
    let wide = seed.is_multiple_of(2);
    let mut d = Document::new("Claim");
    for i in 0..steps {
        let mut pick = |n: usize| r.below(if wide { n.min(6) } else { n });
        let under = Parent::Box(*d.boxes.get_index(pick(d.boxes.len())).unwrap().0);
        let card =
            (!d.cards.is_empty()).then(|| *d.cards.get_index(pick(d.cards.len())).unwrap().0);
        let text = "word ".repeat(1 + r.below(20));
        let kind = [CardKind::Reason, CardKind::Objection][r.below(2)].clone();
        let source = BoxKind::Source {
            source_type: SourceType::Web,
        };
        // Some places refuse some kinds: those steps add nothing.
        match (r.below(8), card) {
            (0..=2, _) => drop(d.add_card(under, kind, &text)),
            (3, Some(c)) => drop(d.add_card(Parent::Card(c), kind, &text)),
            (4, Some(c)) if d.cards[&c].premises.len() < 5 => drop(d.add_premise(c, None, &text)),
            (5, _) => drop(d.add_box(under, source, &text)),
            (6, _) => drop(d.add_box(under, BoxKind::Note, &text)),
            _ if i % 10 == 0 => drop(d.add_loose(NewLoose::Card(kind), &text)),
            _ => {}
        }
    }
    for node in d.boxes.values_mut() {
        if r.below(8) == 0 {
            node.width = Some(60.0 + r.below(300) as f32);
        }
    }
    d
}

/// The connectors of `l` as the scene gives them to [`elbow_turns`] at
/// `zoom`: up to their stubs, which are at most half the way.
fn ends_of(l: &Layout, zoom: f32) -> Vec<(Pos2, Pos2, f32)> {
    let toward = l.dir.toward_parent();
    let end = |c: &crate::Connector| {
        let drop = (c.to - c.from).dot(toward);
        let stub = (STUB_PX / zoom).min(drop / 2.0).max(0.0);
        (c.from, c.to - c.approach * stub, 0.0)
    };
    l.connectors.iter().map(end).collect()
}

/// The runs of `ends`, band by band (see [`elbow_turns`]).
fn bands(ends: &[(Pos2, Pos2, f32)], dir: LayoutDirection) -> Vec<Vec<Run>> {
    let along = dir.toward_parent().abs();
    let across = dir.toward_parent().rot90().abs();
    let mut bands = std::collections::BTreeMap::<_, Vec<Run>>::new();
    for (index, (from, to, _)) in ends.iter().enumerate() {
        let key = |p: &Pos2| (p.to_vec2().dot(along) * 2.0).round() as i64;
        let cross = |p: &Pos2| p.to_vec2().dot(across);
        let run = Run {
            index,
            child: cross(from),
            port: cross(to),
        };
        if (run.port - run.child).abs() >= super::NO_RUN {
            bands.entry((key(from), key(to))).or_default().push(run);
        }
    }
    bands.into_values().collect()
}

#[test]
fn levels_match_the_pairwise_reference_on_random_maps() {
    let mut staggered = 0;
    for seed in 1..=40 {
        let mut doc = random_map(seed, 20 + 3 * seed as usize);
        for dir in LayoutDirection::ALL {
            doc.layout_direction = dir;
            let l = layout(&doc, &FixedMeasure, &LayoutParams::default());
            for zoom in [0.3, 1.0, 2.0] {
                for runs in bands(&ends_of(&l, zoom), dir) {
                    let got = levels(&runs);
                    assert_eq!(got, pairwise_levels(&runs), "map {seed} {dir:?} {zoom}");
                    staggered += got.iter().filter(|&&k| k > 1).count();
                }
            }
        }
    }
    assert!(staggered > 1_000, "enough overlapping runs: {staggered}");
}

/// `n` siblings under one claim.
fn siblings(n: usize) -> Document {
    let mut doc = Document::new("Claim");
    for _ in 0..n {
        doc.add_card(Parent::Box(doc.root), CardKind::Reason, "Reason")
            .unwrap();
    }
    doc
}

#[test]
fn levels_match_the_pairwise_reference_on_large_maps() {
    for doc in [sample_iot_like(800), siblings(400)] {
        let l = layout(&doc, &FixedMeasure, &LayoutParams::default());
        for runs in bands(&ends_of(&l, 1.0), l.dir) {
            assert_eq!(levels(&runs), pairwise_levels(&runs));
        }
    }
}

/// Runs in an order no layout makes: those that overlap still never share
/// a level.
#[test]
fn overlapping_runs_in_any_order_get_levels_of_their_own() {
    let mut r = Rng(42);
    for _ in 0..200 {
        let runs: Vec<Run> = (0..30)
            .map(|index| Run {
                index,
                child: r.below(1_000) as f32,
                port: r.below(1_000) as f32,
            })
            .collect();
        let level = levels(&runs);
        for (a, ka) in runs.iter().zip(&level) {
            for (b, kb) in runs.iter().zip(&level).skip(a.index + 1) {
                let overlap = a.hi().min(b.hi()) - a.lo().max(b.lo());
                assert!(ka != kb || overlap <= super::TOUCH);
            }
        }
    }
}

/// Eight times the siblings take about eight times as long, where looking
/// at every pair takes 64 times.
#[test]
#[ignore = "timing: run in release"]
fn turns_of_many_siblings_are_near_linear() {
    let time = |n: usize| {
        let ends: Vec<_> = (0..n)
            .map(|i| {
                let k = i as f32 - n as f32 / 2.0;
                let child: Vec2 = vec2(k * 120.0 + 10.0, 150.0);
                (child.to_pos2(), pos2(k * 16.0, 0.0), STUB_PX)
            })
            .collect();
        let run = || {
            let start = Instant::now();
            std::hint::black_box(elbow_turns(&ends, LayoutDirection::TopDown));
            start.elapsed()
        };
        (0..5).map(|_| run()).min().unwrap_or(Duration::MAX)
    };
    let (few, many) = (time(1_000), time(8_000));
    let ratio = many.as_secs_f64() / few.as_secs_f64();
    assert!(ratio < 24.0, "{few:?} for 1,000, {many:?} for 8,000");
}
