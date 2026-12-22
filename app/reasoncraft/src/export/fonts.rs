//! The fonts exports draw with: those of the window, in the same order
//! (see [`crate::fonts::definitions`]).
//!
//! usvg picks fonts in its own way: when one character of a row is missing
//! from a font, it may draw the whole row in another. So a row that needs
//! more than the text font is cut into [`Run`]s of one font each, measured
//! as egui measures them, and each run names its font.

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use eframe::egui::epaint::text::{Fonts, TextOptions};
use eframe::egui::{Color32, FontData, FontFamily, FontId, text::LayoutJob};
use resvg::usvg::{self, fontdb};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider as _;
use skrifa::{FontRef, MetadataProvider as _, Tag};
use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::{canonical_combining_class, is_combining_mark};

use crate::canvas::rows::right_to_left;
use crate::fonts::{SystemFont, definitions};

/// egui's fonts, loaded once.
static BUNDLED: LazyLock<ExportFonts> = LazyLock::new(|| ExportFonts::new(&[]));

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
        let mut runs: Vec<Piece> = Vec::new();
        let mut as_typed = true;
        // Whether the last run may go on with another letter.
        let mut open = false;
        for cluster in clusters(row) {
            let piece = self.piece(&cluster);
            as_typed &= piece.text == cluster;
            // usvg gives a letter drawn as several glyphs, as in Devanagari,
            // the width of only the widest, so what follows has to be placed
            // anew. Right-to-left letters have to stay together: they join,
            // and their marks have no width.
            let several = piece.text.chars().nth(1).is_some();
            let rtl = piece.text.starts_with(right_to_left);
            let alone = piece.face != 0 && several && (piece.borrowed || !rtl);
            match runs.last_mut() {
                Some(last) if last.face == piece.face && open && !alone => {
                    last.text.push_str(&piece.text);
                }
                _ => runs.push(piece),
            }
            open = !alone;
        }
        if as_typed && runs.iter().all(|run| run.face == 0) {
            return None;
        }
        let mut fonts = self
            .0
            .layouter
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        fonts.begin_pass(TextOptions::default(), Default::default());
        let mut x = 0.0;
        let place = |Piece {
                         face,
                         text,
                         borrowed,
                     }: Piece| {
            let id = FontId::proportional(size);
            let job = LayoutJob::simple_singleline(text.clone(), id, Color32::PLACEHOLDER);
            let galley = fonts.layout_uncached(1.0, job.into());
            let glyphs = galley.rows.first().map_or(&[][..], |r| &r.row.glyphs);
            let width = match borrowed {
                // egui has it in another font.
                true => self.0.chain[face].advance(text.chars().next().unwrap_or_default()) * size,
                false => glyphs.iter().map(|g| g.advance_width).sum(),
            };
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
        self.0.chain.iter().position(|f| f.has(c)).unwrap_or(0)
    }

    /// The letter `cluster` with its marks in a font that has them all: the
    /// one egui draws the letter in, else the first. Marks that no font has
    /// together with the letter are left out, as egui does; usvg would draw
    /// an empty box for each.
    fn piece(&self, cluster: &str) -> Piece {
        let first = cluster.chars().next().unwrap_or_default();
        let face = self.face_of(first);
        let piece = |face, text: &str, borrowed| Piece {
            face,
            text: text.to_owned(),
            borrowed,
        };
        if cluster.chars().nth(1).is_none() {
            return piece(face, cluster, false);
        }
        // A font may have the letter and a mark as one character.
        let composed: String = cluster.nfc().collect();
        let own = &self.0.chain[face];
        if own.has_all(cluster) || own.has_all(&composed) {
            return piece(face, cluster, false);
        }
        if let Some(other) = self
            .0
            .chain
            .iter()
            .position(|f| f.has_all(cluster) && f.attaches(cluster))
        {
            return piece(other, cluster, true);
        }
        let from = match composed.chars().next().is_some_and(|c| own.has(c)) {
            true => &composed,
            false => cluster,
        };
        let keep = |&(at, c): &(usize, char)| at == 0 || joiner(c) || own.has(c);
        let text: String = (from.chars().enumerate().filter(keep))
            .map(|(_, c)| c)
            .collect();
        piece(face, &text, false)
    }
}

impl Face {
    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(self.data.bytes(), self.data.index).ok()
    }

    fn has(&self, c: char) -> bool {
        self.font()
            .is_some_and(|f| f.charmap().map(c).is_some_and(|g| g.to_u32() != 0))
    }

    /// Whether it has every character of `text` that shows something.
    fn has_all(&self, text: &str) -> bool {
        text.chars().all(|c| joiner(c) || self.has(c))
    }

    /// Whether the marks of the letter `cluster` land on it. Some fonts, many
    /// for Chinese and Japanese among them, only have marks as wide as a
    /// letter, which would stand beside it.
    fn attaches(&self, cluster: &str) -> bool {
        let places_marks = || {
            let gpos = self.font()?.gpos().ok()?;
            let features = gpos.feature_list().ok()?;
            let mut tags = features.feature_records().iter().map(|r| r.feature_tag());
            Some(tags.any(|tag| tag == Tag::new(b"mark")))
        };
        let mut marks = cluster.chars().skip(1).filter(|&c| !joiner(c));
        marks.all(|c| self.advance(c) == 0.0) || places_marks().unwrap_or(false)
    }

    /// The width of `c`, per unit of font size.
    fn advance(&self, c: char) -> f32 {
        let width = || {
            let font = self.font()?;
            let glyph = font.charmap().map(c)?;
            let em = f32::from(
                font.metrics(Size::unscaled(), LocationRef::default())
                    .units_per_em,
            );
            let widths = font.glyph_metrics(Size::unscaled(), LocationRef::default());
            Some(widths.advance_width(glyph)? / em)
        };
        width().unwrap_or(0.0)
    }
}

/// Letters of a row in one font, before they are placed.
struct Piece {
    /// Which font of the chain.
    face: usize,
    text: String,
    /// egui draws the letter in another font, without its marks.
    borrowed: bool,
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
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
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
