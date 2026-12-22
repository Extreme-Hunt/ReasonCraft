//! The canvas's layout of a tab's document, kept until something it
//! depends on changes: the document, the layout settings or the fonts.
//! Zoom, theme and language are not inputs (the layout is in world units
//! and draws no words), so panning and zooming never lay out again. The
//! turns of elbow connectors are kept with it, for one zoom.

use std::sync::Arc;

use reasoncraft_core::{Document, Layout, LayoutDirection, LayoutParams};

use super::measure::EguiMeasure;
use crate::memo::Memo;
use crate::scene;

/// What the layout was made for: the document's revision and layout
/// direction (a cheap guard for a change that bypasses the revision), the
/// layout settings and the fonts and display scale.
type Key = (u64, LayoutDirection, LayoutParams, u64);

/// A tab's layout, with how often it was made.
#[derive(Clone, Debug, Default)]
pub struct LayoutCache {
    memo: Memo<Key, Arc<Layout>>,
    runs: u64,
    /// The turns of the elbow connectors, with the layout (by its number in
    /// `runs`) and the zoom they were worked out for.
    turns: Memo<(u64, f32), Arc<[f32]>>,
}

impl LayoutCache {
    /// The layout of `doc`, which is at `revision`: the kept one when it
    /// was made for the same revision, direction, `p` and fonts, else a
    /// new one.
    pub fn get(
        &mut self,
        doc: &Document,
        revision: u64,
        m: &EguiMeasure,
        p: &LayoutParams,
    ) -> Arc<Layout> {
        let key = (revision, doc.layout_direction, p.clone(), m.fonts_stamp());
        let runs = &mut self.runs;
        Arc::clone(self.memo.get(key, || {
            *runs += 1;
            Arc::new(m.lay_out(doc, p))
        }))
    }

    /// The layout last made, whatever it was made for.
    pub fn last(&self) -> Option<&Arc<Layout>> {
        self.memo.last()
    }

    /// Where the connectors of the layout last made turn when drawn as
    /// elbows at `zoom` (see [`scene::elbow_turns`]); none without a layout.
    pub fn elbow_turns(&mut self, zoom: f32) -> Arc<[f32]> {
        let Some(layout) = self.memo.last() else {
            return Arc::default();
        };
        let make = || scene::elbow_turns(layout, zoom).into();
        Arc::clone(self.turns.get((self.runs, zoom), make))
    }

    /// How many layouts were made. A layout of the tab is known by this
    /// number: it changes whenever the layout may have.
    pub fn runs(&self) -> u64 {
        self.runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::measure::MeasureCache;
    use eframe::egui;
    use reasoncraft_core::fixtures::sample_iot_like;

    /// One `get` in a frame of `ctx`.
    fn get(
        cache: &mut LayoutCache,
        ctx: &egui::Context,
        measures: &mut MeasureCache,
        doc: &Document,
        revision: u64,
        p: &LayoutParams,
    ) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let m = EguiMeasure::new(ui.ctx(), measures);
            cache.get(doc, revision, &m, p);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn makes_a_layout_once_per_key() {
        let mut doc = sample_iot_like(20);
        let ctx = egui::Context::default();
        let mut measures = MeasureCache::default();
        let mut cache = LayoutCache::default();
        let mut p = LayoutParams::default();

        get(&mut cache, &ctx, &mut measures, &doc, 1, &p);
        get(&mut cache, &ctx, &mut measures, &doc, 1, &p);
        assert_eq!(cache.runs(), 1);

        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        assert_eq!(cache.runs(), 2, "revision");

        p.indicators.numbers = !p.indicators.numbers;
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        assert_eq!(cache.runs(), 3, "params");

        doc.layout_direction = LayoutDirection::LeftRight;
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        assert_eq!(cache.runs(), 4, "direction");

        ctx.set_pixels_per_point(2.0);
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        assert_eq!(cache.runs(), 5, "font stamp");
    }

    /// The elbow turns are worked out once per layout and zoom, and are
    /// always those of the layout as it is.
    #[test]
    fn elbow_turns_follow_the_layout_and_the_zoom() {
        let mut doc = sample_iot_like(60);
        let ctx = egui::Context::default();
        let mut measures = MeasureCache::default();
        let mut cache = LayoutCache::default();
        let mut p = LayoutParams::default();
        assert!(cache.elbow_turns(1.0).is_empty(), "no layout yet");

        get(&mut cache, &ctx, &mut measures, &doc, 1, &p);
        let first = cache.elbow_turns(1.0);
        get(&mut cache, &ctx, &mut measures, &doc, 1, &p);
        assert!(Arc::ptr_eq(&first, &cache.elbow_turns(1.0)), "kept");

        let mut old = first;
        let mut changed = |cache: &mut LayoutCache, zoom, what| {
            let new = cache.elbow_turns(zoom);
            let fresh = scene::elbow_turns(cache.last().unwrap(), zoom);
            assert_eq!(*new, *fresh, "{what}");
            assert_ne!(new, old, "{what}");
            old = new;
        };
        changed(&mut cache, 0.5, "zoom");

        let root = doc.root;
        let wide = "A much longer claim, which takes a good many more rows. ";
        doc.set_text(root, &wide.repeat(5)).unwrap();
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        changed(&mut cache, 0.5, "revision");

        p.indicators.numbers = true;
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        changed(&mut cache, 0.5, "params");

        doc.layout_direction = LayoutDirection::LeftRight;
        get(&mut cache, &ctx, &mut measures, &doc, 2, &p);
        changed(&mut cache, 0.5, "direction");
    }
}
