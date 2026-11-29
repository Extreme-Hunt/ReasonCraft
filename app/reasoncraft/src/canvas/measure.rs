//! Text measurement with egui's fonts, shared by layout and painting.
//!
//! The layout asks for the height of box text wrapped at the box's text
//! width (box width minus `2 * BOX_TEXT_PAD`). The painter wraps the same
//! text at the same width with the same font, via [`wrapped_rows`], so the
//! painted rows always fit the measured box.
//!
//! Heights are measured with fonts of the cache's own, without egui's
//! galley cache: a measured galley is dropped at once. egui's cache keeps
//! every galley laid out in a frame until the next one, and the layout
//! measures every box of a map at once, so a map full of long texts would
//! hold gigabytes of galleys. Only the boxes on screen are laid
//! out for painting.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use eframe::egui::epaint::text::{Fonts, ViewportKey};
use eframe::egui::{self, Color32, FontId, Galley, text::LayoutJob};
use reasoncraft_core::{BoxKind, Measure};

use crate::scene::TextRows;
use crate::scene::metrics::font_for;

/// Entries kept before the cache starts over (old texts pile up while typing).
const CACHE_LIMIT: usize = 20_000;

/// `text` wrapped at `width` in the font for `kind`, at 100% zoom.
///
/// egui prefers word boundaries and, when a single word is wider than the
/// row, breaks it between characters, so long URLs and compounds wrap
/// instead of overflowing. (`break_anywhere: true` would break every row
/// mid-word.)
pub fn galley(ctx: &egui::Context, text: &str, width: f32, kind: &BoxKind) -> Arc<Galley> {
    let job = LayoutJob::simple(text.to_owned(), font_for(kind), Color32::PLACEHOLDER, width);
    ctx.fonts_mut(|f| f.layout_job(job))
}

/// The rows `text` wraps into at `width` (see [`galley`]), without the
/// spaces where the rows were broken.
pub fn wrapped_rows(ctx: &egui::Context, text: &str, width: f32, kind: &BoxKind) -> Vec<String> {
    galley(ctx, text, width, kind)
        .rows
        .iter()
        .map(|r| r.text().trim_end().to_owned())
        .collect()
}

/// Measured heights by (width bits, font size bits), then by text, so a
/// lookup borrows the text and only a new one is copied. Lives as long as
/// the app; cleared when the fonts or the display scale change.
#[derive(Default)]
pub struct MeasureCache {
    fonts_stamp: Option<u64>,
    heights: HashMap<(u32, u32), HashMap<String, f32>>,
    /// How many heights [`Self::heights`] holds.
    len: usize,
    /// Fonts like the context's, for measuring without keeping galleys.
    fonts: Option<Fonts>,
}

impl MeasureCache {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Forget everything if the fonts changed since the last frame, and
    /// start a pass of the measuring fonts (which tidies their glyph
    /// atlas when it fills up).
    fn sync(&mut self, ctx: &egui::Context) {
        let stamp = fonts_stamp(ctx);
        let options = text_options(ctx);
        if self.fonts_stamp != Some(stamp) || self.len > CACHE_LIMIT {
            self.heights.clear();
            self.len = 0;
        }
        if self.fonts_stamp != Some(stamp) || self.fonts.is_none() {
            let definitions = ctx.fonts(|f| f.definitions().clone());
            self.fonts = Some(Fonts::new(options, definitions));
        }
        self.fonts_stamp = Some(stamp);
        if let Some(fonts) = &mut self.fonts {
            fonts.begin_pass(options, ViewportKey::default());
        }
    }

    /// The height of `job` laid out at `pixels_per_point`, with the
    /// galley dropped at once.
    fn measure(&mut self, pixels_per_point: f32, job: LayoutJob) -> f32 {
        let fonts = self.fonts.as_mut().expect("synced before measuring");
        fonts
            .layout_uncached(pixels_per_point, Arc::new(job))
            .size()
            .y
    }
}

/// The text options egui lays text out with in `ctx` (as egui sets them
/// up for each pass).
fn text_options(ctx: &egui::Context) -> egui::epaint::text::TextOptions {
    let mut options = ctx.global_style().visuals.text_options;
    options.max_texture_side = ctx.input(|i| i.max_texture_side);
    options
}

/// A cheap fingerprint of the font setup: font names, families and scale.
fn fonts_stamp(ctx: &egui::Context) -> u64 {
    let mut h = DefaultHasher::new();
    ctx.pixels_per_point().to_bits().hash(&mut h);
    ctx.fonts(|f| {
        let defs = f.definitions();
        for (name, data) in &defs.font_data {
            name.hash(&mut h);
            Arc::as_ptr(data).hash(&mut h);
        }
        for (family, names) in &defs.families {
            family.hash(&mut h);
            names.hash(&mut h);
        }
    });
    h.finish()
}

/// [`Measure`] backed by egui's fonts.
pub struct EguiMeasure<'a> {
    pub ctx: &'a egui::Context,
    cache: RefCell<&'a mut MeasureCache>,
}

impl<'a> EguiMeasure<'a> {
    pub fn new(ctx: &'a egui::Context, cache: &'a mut MeasureCache) -> Self {
        cache.sync(ctx);
        Self {
            ctx,
            cache: RefCell::new(cache),
        }
    }

    /// The fingerprint of the fonts and display scale this measure was
    /// synced to: it differs whenever heights measured earlier may not hold.
    pub fn fonts_stamp(&self) -> u64 {
        self.cache.borrow().fonts_stamp.unwrap_or_default()
    }
}

impl Measure for EguiMeasure<'_> {
    fn text_height(&self, text: &str, width: f32, kind: &BoxKind) -> f32 {
        let size = font_for(kind).size;
        let key = (width.to_bits(), size.to_bits());
        let known = self
            .cache
            .borrow()
            .heights
            .get(&key)
            .and_then(|m| m.get(text).copied());
        if let Some(h) = known {
            return h;
        }
        let job = LayoutJob::simple(text.to_owned(), font_for(kind), Color32::PLACEHOLDER, width);
        let mut cache = self.cache.borrow_mut();
        let h = cache.measure(self.ctx.pixels_per_point(), job);
        cache
            .heights
            .entry(key)
            .or_default()
            .insert(text.to_owned(), h);
        cache.len += 1;
        h
    }
}

impl TextRows for EguiMeasure<'_> {
    fn rows(&self, text: &str, width: f32, kind: &BoxKind) -> Vec<String> {
        wrapped_rows(self.ctx, text, width, kind)
    }

    /// The height of a laid-out row, which egui rounds to whole points:
    /// the step between the rows of [`wrapped_rows`].
    fn line_height(&self, size: f32) -> f32 {
        let font = FontId::proportional(size);
        self.ctx
            .fonts_mut(|f| f.layout_no_wrap("M".to_owned(), font, Color32::PLACEHOLDER))
            .size()
            .y
    }

    fn text_width(&self, text: &str, size: f32) -> f32 {
        let font = FontId::proportional(size);
        self.ctx
            .fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER))
            .size()
            .x
    }
}

#[cfg(test)]
mod tests {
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
}
