//! The fonts exports draw with: those of the window, in the same order
//! (see [`crate::fonts::definitions`]).
//!
//! usvg picks fonts in its own way: when one character of a row is missing
//! from a font, it may draw the whole row in another. So a row that needs
//! more than the text font is cut into [`Run`]s of one font each, measured
//! as egui measures them, and each run names its font.

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use eframe::egui::emath::GuiRounding as _;
use eframe::egui::epaint::text::{Fonts, TextOptions};
use eframe::egui::{Color32, FontData, FontFamily, FontId, text::LayoutJob};
use resvg::usvg::{self, fontdb};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider as _};
use unicode_normalization::char::{canonical_combining_class, is_combining_mark};

use crate::canvas::rows::right_to_left;
use crate::fonts::{SystemFont, definitions};

/// egui's fonts, loaded once.
static BUNDLED: LazyLock<ExportFonts> = LazyLock::new(|| ExportFonts::new(&[]));

/// The vertical metrics of the text font per unit of font size.
pub(super) static TEXT_FACE: LazyLock<TextFace> = LazyLock::new(TextFace::load);

/// The fonts of an export, as they were when it started. Clones share them.
#[derive(Clone)]
pub struct ExportFonts(Arc<Inner>);

struct Inner {
    /// These fonts and nothing else, so an export draws text as the window
    /// does, whatever else is installed.
    db: Arc<fontdb::Database>,
    /// In egui's fallback order, the text font first.
    chain: Vec<Face>,
    /// Lays out runs as the window does at 100 %.
    layouter: Mutex<Fonts>,
}

struct Face {
    data: Arc<FontData>,
    family: String,
}

/// A part of a row in one font.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub text: String,
    /// The value for `font-family`.
    pub family: String,
    /// From the start of the row, in px.
    pub x: f32,
    pub width: f32,
}

impl ExportFonts {
    /// egui's fonts, then `system`.
    pub fn new(system: &[SystemFont]) -> Self {
        let defs = definitions(system);
        let mut db = fontdb::Database::new();
        let chain = defs.families[&FontFamily::Proportional]
            .iter()
            .filter_map(|name| {
                let data = Arc::clone(&defs.font_data[name]);
                let family = load(&mut db, &data)?;
                Some(Face { data, family })
            })
            .collect();
        Self(Arc::new(Inner {
            db: Arc::new(db),
            chain,
            layouter: Mutex::new(Fonts::new(TextOptions::default(), defs)),
        }))
    }

    /// egui's fonts only.
    pub fn bundled() -> Self {
        BUNDLED.clone()
    }

    pub(super) fn db(&self) -> &fontdb::Database {
        &self.0.db
    }

    /// The families of the fonts, in order.
    pub fn families(&self) -> impl Iterator<Item = &str> {
        self.0.chain.iter().map(|f| f.family.as_str())
    }

    /// The `font-family` that selects the window's text font in an SVG
    /// (with a generic fallback for viewers without it).
    pub fn text_family(&self) -> String {
        format!("'{}', sans-serif", self.0.chain[0].family)
    }

    /// What usvg reads an SVG with: these fonts, each only where it is
    /// named.
    pub(super) fn usvg_options<'a>(&self) -> usvg::Options<'a> {
        usvg::Options {
            fontdb: Arc::clone(&self.0.db),
            font_resolver: usvg::FontResolver {
                select_fallback: Box::new(|_, _, _| None),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// `row` at `size` cut where its font changes; `None` when the text
    /// font has it all.
    pub(super) fn runs(&self, row: &str, size: f32) -> Option<Vec<Run>> {
        let mut runs: Vec<(usize, String)> = Vec::new();
        // Whether the last run may go on with another letter.
        let mut open = false;
        for cluster in clusters(row) {
            let first = cluster.chars().next().unwrap_or_default();
            let face = self.face_of(first);
            // usvg gives a letter drawn as several glyphs, as in Devanagari,
            // the width of only the widest, so what follows has to be placed
            // anew. Right-to-left letters have to stay together: they join,
            // and their marks have no width.
            let alone = face != 0 && !right_to_left(first) && cluster.chars().nth(1).is_some();
            match runs.last_mut() {
                Some((last, text)) if *last == face && open && !alone => text.push_str(&cluster),
                _ => runs.push((face, cluster)),
            }
            open = !alone;
        }
        if runs.iter().all(|(face, _)| *face == 0) {
            return None;
        }
        let mut fonts = self
            .0
            .layouter
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        fonts.begin_pass(TextOptions::default(), Default::default());
        let mut x = 0.0;
        let place = |(face, text): (usize, String)| {
            let id = FontId::proportional(size);
            let job = LayoutJob::simple_singleline(text.clone(), id, Color32::PLACEHOLDER);
            let galley = fonts.layout_uncached(1.0, job.into());
            let glyphs = galley.rows.first().map_or(&[][..], |r| &r.row.glyphs);
            let width = glyphs.iter().map(|g| g.advance_width).sum();
            let run = Run {
                text,
                family: match face {
                    0 => self.text_family(),
                    _ => format!("'{}', {}", self.0.chain[face].family, self.text_family()),
                },
                x,
                width,
            };
            x += width;
            run
        };
        Some(runs.into_iter().map(place).collect())
    }

    /// The font egui draws `c` in: the first that has it, else the first of
    /// all.
    fn face_of(&self, c: char) -> usize {
        // The text font has these, or draws nothing for them.
        if c.is_ascii() || joiner(c) || matches!(c, '\u{2009}' | '\u{202F}') {
            return 0;
        }
        let has = |face: &Face| {
            FontRef::from_index(face.data.bytes(), face.data.index)
                .is_ok_and(|f| f.charmap().map(c).is_some_and(|g| g.to_u32() != 0))
        };
        self.0.chain.iter().position(has).unwrap_or(0)
    }
}

/// `row` cut into letters, each with what is drawn as one with it: marks,
/// joiners, and in scripts of India the consonants a virama ties to it.
fn clusters(row: &str) -> Vec<String> {
    /// The combining class of viramas.
    const VIRAMA: u8 = 9;
    let mut out: Vec<String> = Vec::new();
    let mut tied = false;
    for c in row.chars() {
        // Thai and Lao "am" is a mark and a letter in one character.
        let mark = is_combining_mark(c) || joiner(c) || matches!(c, '\u{0E33}' | '\u{0EB3}');
        match out.last_mut() {
            Some(cluster) if mark || (tied && c.is_alphabetic()) => cluster.push(c),
            _ => out.push(c.to_string()),
        }
        tied = canonical_combining_class(c) == VIRAMA || (tied && joiner(c));
    }
    out
}

/// Characters that show nothing and only tell how to join or order others.
fn joiner(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

/// Adds one face to `db`, sharing its bytes. The family it is known by.
fn load(db: &mut fontdb::Database, data: &FontData) -> Option<String> {
    let source = fontdb::Source::Binary(Arc::clone(&data.font));
    let mut family = None;
    // A collection holds more faces than the one in use.
    for id in db.load_font_source(source) {
        let face = db.face(id)?;
        if face.index == data.index {
            family = face.families.first().map(|(name, _)| name.clone());
        } else {
            db.remove_face(id);
        }
    }
    family
}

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
        let text = &TEXT_FACE.metrics;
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
    metrics: FaceMetrics,
    /// Whether egui's fonts have a bold face of the text font.
    pub has_bold: bool,
}

impl TextFace {
    fn load() -> Self {
        let text = &BUNDLED.0.chain[0];
        let metrics = FaceMetrics::of(&text.data).expect("egui's text font");
        let has_bold = BUNDLED.db().faces().any(|f| {
            f.weight.0 >= fontdb::Weight::SEMIBOLD.0
                && f.families.iter().any(|(n, _)| *n == text.family)
        });
        Self { metrics, has_bold }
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
