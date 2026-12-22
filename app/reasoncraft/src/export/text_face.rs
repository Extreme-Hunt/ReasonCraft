//! How high fonts stand: the text font's row and baseline, and how to put
//! other fonts on the same line.

use std::sync::LazyLock;

use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{FontData, FontDefinitions, FontFamily};
use resvg::usvg::fontdb;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider as _};

use super::ExportFonts;

/// The vertical metrics of the text font. By itself, as the other fonts are
/// set on its line when they are loaded.
static TEXT_METRICS: LazyLock<FaceMetrics> = LazyLock::new(|| {
    let defs = FontDefinitions::default();
    let text = &defs.families[&FontFamily::Proportional][0];
    FaceMetrics::of(&defs.font_data[text]).expect("egui's text font")
});

/// The size and line of a row in the text font.
pub(super) static TEXT_FACE: LazyLock<TextFace> = LazyLock::new(TextFace::load);

/// The vertical metrics of a font per unit of font size, as egui reads them
/// (unscaled, default location).
pub(crate) struct FaceMetrics {
    ascent: f32,
    /// Negative.
    descent: f32,
    /// The line gap.
    gap: f32,
}

impl FaceMetrics {
    pub fn of(data: &FontData) -> Option<Self> {
        let font = FontRef::from_index(data.bytes(), data.index).ok()?;
        let m = font.metrics(Size::unscaled(), LocationRef::default());
        let em = f32::from(m.units_per_em);
        Some(Self {
            ascent: m.ascent / em,
            descent: m.descent / em,
            gap: m.leading / em,
        })
    }

    /// How far to lower the font's letters, per unit of font size, to stand
    /// on the line of the text font. egui centres the height of a fallback
    /// font on that of the text font, which puts letters of fonts with other
    /// proportions above or below it.
    pub fn lowering(&self) -> f32 {
        let text = &*TEXT_METRICS;
        let height = |m: &Self| m.ascent - m.descent + m.gap;
        let line = self.ascent + 0.5 * (height(text) - height(self));
        let lower = text.ascent - line;
        // A damaged font may say anything.
        if lower.is_finite() {
            lower.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

/// The text font's vertical metrics.
pub(super) struct TextFace {
    metrics: &'static FaceMetrics,
    /// Whether egui's fonts have a bold face of the text font.
    pub has_bold: bool,
}

impl TextFace {
    fn load() -> Self {
        let bundled = ExportFonts::bundled();
        let text = bundled.families().next();
        let has_bold = bundled.db().faces().any(|f| {
            f.weight.0 >= fontdb::Weight::SEMIBOLD.0
                && f.families.iter().any(|(n, _)| Some(n.as_str()) == text)
        });
        Self {
            metrics: &TEXT_METRICS,
            has_bold,
        }
    }

    /// The unrounded height of one row at `size`, as egui computes it.
    fn font_height(&self, size: f32) -> f32 {
        (self.metrics.ascent * size).round_ui() - (self.metrics.descent * size).round_ui()
            + (self.metrics.gap * size).round_ui()
    }

    /// The height of a laid-out row at `size`: whole pixels at 1 px per
    /// point, as exports are drawn.
    pub fn row_height(&self, size: f32) -> f32 {
        self.font_height(size).round()
    }

    /// The distance from a row's top to its baseline at `size`, placed as
    /// egui places it: glyphs sit at the bottom of the rounded row, then
    /// snap to a whole pixel.
    pub fn baseline(&self, size: f32) -> f32 {
        let ascent = (self.metrics.ascent * size).round_ui();
        (ascent + self.row_height(size) - self.font_height(size)).round()
    }
}
