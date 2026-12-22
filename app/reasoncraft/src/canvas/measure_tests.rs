use super::*;
use crate::scene::TextRows;
use crate::scene::metrics::font_for;
use eframe::egui;
use reasoncraft_core::{BoxKind, Measure};

/// Run `f` inside a frame, where fonts are available.
fn with_ctx(f: impl Fn(&egui::Context)) {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| f(ui.ctx()));
    out.textures_delta.clear();
}

#[test]
fn egui_measure_breaks_long_words() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache::default();
        let m = EguiMeasure::new(ctx, &mut cache);
        let one_line = m.text_height("word", 156.0, &BoxKind::Premise);
        let long = "x".repeat(80);
        let h = m.text_height(&long, 156.0, &BoxKind::Premise);
        assert!(one_line > 10.0);
        assert!(
            h > one_line * 1.5,
            "80-char word: {h} vs one line {one_line}"
        );
    });
}

#[test]
fn measure_matches_painted_rows_and_caches() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache::default();
        let text = "A study of 2,000 households found fewer break-ins in monitored homes";
        let h = EguiMeasure::new(ctx, &mut cache).text_height(text, 144.0, &BoxKind::Premise);
        assert_eq!(cache.len(), 1);
        let rows = wrapped_rows(ctx, text, 144.0, &BoxKind::Premise);
        assert!(rows.len() >= 2);
        assert_eq!(rows.concat().replace(' ', ""), text.replace(' ', ""));
        let row_h = ctx.fonts_mut(|f| f.row_height(&font_for(&BoxKind::Premise)));
        assert!((h - rows.len() as f32 * row_h).abs() < 0.5);
        // Cached: a second lookup adds nothing.
        EguiMeasure::new(ctx, &mut cache).text_height(text, 144.0, &BoxKind::Premise);
        assert_eq!(cache.len(), 1);
    });
}

/// Measuring keeps no galley in egui's cache (a map of long texts
/// would hold them all until the next frame), and gives the height
/// painting lays out, also for paragraphs and long words.
#[test]
fn measuring_keeps_no_galleys_and_matches_painting() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache::default();
        let m = EguiMeasure::new(ctx, &mut cache);
        let before = ctx.fonts(|f| f.num_galleys_in_cache());
        let texts = [
            "A study of 2,000 households found fewer break-ins".to_owned(),
            "First paragraph

Second one, a little longer than a row"
                .to_owned(),
            "x".repeat(300),
            "word ".repeat(2_000),
        ];
        let mut heights = Vec::new();
        for text in &texts {
            heights.push(m.text_height(text, 144.0, &BoxKind::Premise));
        }
        let after = ctx.fonts(|f| f.num_galleys_in_cache());
        assert_eq!(after, before, "no galley kept");
        for (text, h) in texts.iter().zip(heights) {
            let painted = galley(ctx, text, 144.0, &BoxKind::Premise).size().y;
            assert_eq!(h, painted, "{:?}", &text[..20.min(text.len())]);
        }
    });
}

/// A claim with `n` reasons whose texts start with `name`.
fn map(name: &str, n: usize) -> Document {
    let mut doc = Document::new(name);
    for i in 0..n {
        let under = reasoncraft_core::Parent::Box(doc.root);
        let text = format!("{name} {i}");
        doc.add_card(under, reasoncraft_core::CardKind::Reason, &text)
            .unwrap();
    }
    doc
}

/// Whether the cache holds the height of `text`.
fn holds(cache: &MeasureCache, text: &str) -> bool {
    cache.heights.values().any(|m| m.contains_key(text))
}

#[test]
fn a_full_cache_drops_the_texts_unused_for_longest() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache {
            limit: 25,
            ..Default::default()
        };
        let p = LayoutParams::default();
        let lay_out = |cache: &mut MeasureCache, doc: &Document| {
            EguiMeasure::new(ctx, cache).lay_out(doc, &p);
            EguiMeasure::new(ctx, cache); // the next frame
        };
        // Two maps that fit together: both stay.
        let (a, b) = (map("a", 10), map("b", 10));
        lay_out(&mut cache, &a);
        lay_out(&mut cache, &b);
        assert_eq!(cache.len(), 22);
        // A third: the one laid out longest ago goes.
        lay_out(&mut cache, &a);
        lay_out(&mut cache, &map("c", 10));
        assert!(holds(&cache, "a 3") && holds(&cache, "c 3"));
        assert!(!holds(&cache, "b 3"), "{}", cache.len());
        assert_eq!(cache.len(), 22);
    });
}

/// A map with more texts than the limit keeps them all, so an edit
/// measures only the text that changed.
#[test]
fn a_map_over_the_limit_is_not_measured_again() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache {
            limit: 25,
            ..Default::default()
        };
        let p = LayoutParams::default();
        let mut doc = map("a", 60);
        EguiMeasure::new(ctx, &mut cache).lay_out(&doc, &p);
        // Kept heights show by being wrong.
        for h in cache.heights.values_mut().flat_map(HashMap::values_mut) {
            h.height = 500.0;
        }
        for typed in ["b", "bc", "bcd"] {
            doc.set_text(doc.root, typed).unwrap();
            let l = EguiMeasure::new(ctx, &mut cache).lay_out(&doc, &p);
            let measured = l.boxes.values().filter(|r| r.height() < 500.0);
            assert_eq!(measured.count(), 1, "only the edited text");
            assert_eq!(cache.len(), 61, "and its old text went");
        }
    });
}

#[test]
fn text_rows_step_like_the_galley() {
    with_ctx(|ctx| {
        let mut cache = MeasureCache::default();
        let m = EguiMeasure::new(ctx, &mut cache);
        let text = "Studies show footfall rises after pedestrianisation";
        let kind = BoxKind::Premise;
        let g = galley(ctx, text, 144.0, &kind);
        assert!(g.rows.len() >= 3);
        let step = m.line_height(font_for(&kind).size);
        for (i, row) in g.rows.iter().enumerate() {
            assert_eq!(row.pos.y, i as f32 * step, "row {i}");
        }
        assert_eq!(m.rows(text, 144.0, &kind).len(), g.rows.len());
        let w = m.text_width("supports", 10.5);
        assert!(w > 20.0 && w < 80.0, "{w}");
    });
}
