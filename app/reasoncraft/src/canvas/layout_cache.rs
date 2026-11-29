//! The canvas's layout of a tab's document, kept until something it
//! depends on changes: the document, the layout settings or the fonts.
//! Zoom, theme and language are not inputs (the layout is in world units
//! and draws no words), so panning and zooming never lay out again.

use std::sync::Arc;

use reasoncraft_core::{Document, Layout, LayoutDirection, LayoutParams, layout};

use super::measure::EguiMeasure;
use crate::memo::Memo;

/// What the layout was made for: the document's revision and layout
/// direction (a cheap guard for a change that bypasses the revision), the
/// layout settings and the fonts and display scale.
type Key = (u64, LayoutDirection, LayoutParams, u64);

/// A tab's layout, with how often it was made.
#[derive(Clone, Debug, Default)]
pub struct LayoutCache {
    memo: Memo<Key, Arc<Layout>>,
    runs: u64,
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
            Arc::new(layout(doc, m, p))
        }))
    }

    /// The layout last made, whatever it was made for.
    pub fn last(&self) -> Option<&Arc<Layout>> {
        self.memo.last()
    }

    /// How many layouts were made.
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
}
