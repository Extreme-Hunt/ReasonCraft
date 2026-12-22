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
use reasoncraft_core::{BoxKind, Document, Layout, LayoutParams, Measure, layout};

use crate::fonts::Missing;
use crate::scene::TextRows;
use crate::scene::metrics::font_for;

/// Heights kept before the ones unused for longest go (old texts pile up
/// while typing, and all tabs share the cache).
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
    let mut rows = super::rows::texts(&galley(ctx, text, width, kind));
    for row in &mut rows {
        row.truncate(row.trim_end().len());
    }
    rows
}

/// Measured heights by (width bits, font size bits), then by text, so a
/// lookup borrows the text and only a new one is copied. Lives as long as
/// the app; cleared when the fonts or the display scale change. Above
/// [`CACHE_LIMIT`] heights, the ones no layout asked for in the longest
/// time go, but never one the last layout used, so a map with more texts
/// than that still measures only what changed.
pub struct MeasureCache {
    fonts_stamp: Option<u64>,
    heights: HashMap<(u32, u32), HashMap<String, Height>>,
    /// How many heights [`Self::heights`] holds.
    len: usize,
    /// How many layouts were measured: the age of the heights.
    layouts: u64,
    limit: usize,
    /// Fonts like the context's, for measuring without keeping galleys.
    fonts: Option<Fonts>,
    /// Told about the characters no font has.
    missing: Option<Arc<Missing>>,
}

/// A measured height, and the layout ([`MeasureCache::layouts`]) that last
/// asked for it.
struct Height {
    height: f32,
    used: u64,
}

impl Default for MeasureCache {
    fn default() -> Self {
        Self {
            fonts_stamp: None,
            heights: HashMap::new(),
            len: 0,
            layouts: 0,
            limit: CACHE_LIMIT,
            fonts: None,
            missing: None,
        }
    }
}

impl MeasureCache {
    /// A cache that tells `missing` about the characters no font has: it
    /// measures every text of a map, also the ones out of view.
    pub fn reporting(missing: Arc<Missing>) -> Self {
        Self {
            missing: Some(missing),
            ..Self::default()
        }
    }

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
        if self.fonts_stamp != Some(stamp) {
            self.heights.clear();
            self.len = 0;
        }
        if self.fonts_stamp != Some(stamp) || self.fonts.is_none() {
            let definitions = ctx.fonts(|f| f.definitions().clone());
            let tell = self.missing.iter().map(|m| Arc::clone(m) as _).collect();
            self.fonts = Some(Fonts::new(options, definitions).with_font_providers(tell));
        }
        self.fonts_stamp = Some(stamp);
        if let Some(fonts) = &mut self.fonts {
            fonts.begin_pass(options, ViewportKey::default());
        }
    }

    /// Above the limit, drop the heights unused for longest: enough layouts'
    /// worth to get back to it, but nothing the last layout used.
    fn evict(&mut self) {
        let Some(over) = self.len.checked_sub(self.limit).filter(|&n| n > 0) else {
            return;
        };
        let heights = self.heights.values().flat_map(HashMap::values);
        let mut ages: Vec<u64> = heights.map(|h| h.used).collect();
        let (_, &mut newest_to_go, _) = ages.select_nth_unstable(over - 1);
        for texts in self.heights.values_mut() {
            texts.retain(|_, h| h.used > newest_to_go || h.used == self.layouts);
        }
        self.heights.retain(|_, texts| !texts.is_empty());
        self.len = self.heights.values().map(HashMap::len).sum();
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

    /// Lay out `doc`. The layouts of the app go through here, so the cache
    /// knows which heights are in use.
    pub fn lay_out(&self, doc: &Document, p: &LayoutParams) -> Layout {
        self.cache.borrow_mut().layouts += 1;
        let made = layout(doc, self, p);
        self.cache.borrow_mut().evict();
        made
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
        let mut cache = self.cache.borrow_mut();
        let used = cache.layouts;
        let known = cache.heights.get_mut(&key).and_then(|m| m.get_mut(text));
        if let Some(known) = known {
            known.used = used;
            return known.height;
        }
        let job = LayoutJob::simple(text.to_owned(), font_for(kind), Color32::PLACEHOLDER, width);
        let height = cache.measure(self.ctx.pixels_per_point(), job);
        cache
            .heights
            .entry(key)
            .or_default()
            .insert(text.to_owned(), Height { height, used });
        cache.len += 1;
        height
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
#[path = "measure_tests.rs"]
mod tests;
