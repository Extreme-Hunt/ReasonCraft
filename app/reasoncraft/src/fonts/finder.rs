//! Finding fonts of this computer for characters, on a worker thread.
//!
//! The list of installed fonts is made once, at the first search. Looking
//! for a character maps the font files; only a font that is taken is read
//! into memory.

use std::collections::BTreeSet;

use eframe::egui::FontData;
use resvg::usvg::fontdb::{Database, FaceInfo, ID, Source, Stretch, Style, Weight};
use skrifa::raw::TableProvider as _;
use skrifa::{FontRef, MetadataProvider as _, Tag};

use super::{SystemFont, check, choice};
use crate::export::ExportFonts;
use crate::jobs::catch;

/// The most fonts of the computer in use at a time.
pub const MAX_FONTS: usize = 12;
/// The most memory their files take together.
pub const MAX_BYTES: u64 = 128 * 1024 * 1024;

/// Fills a database with the computer's fonts.
type Installed = Box<dyn Fn(&mut Database) + Send>;

/// Looks for fonts, and keeps what it has seen between searches.
pub struct Finder {
    installed: Installed,
    /// The fonts worth trying, listed at the first search.
    pub(super) faces: Option<(Database, Vec<ID>)>,
    /// The families in use, egui's among them: an export names a font by
    /// its family, so each is taken once.
    taken: BTreeSet<String>,
    pub(super) fonts: usize,
    pub(super) bytes: u64,
}

/// What a font file says about the characters looked for.
struct Coverage {
    id: ID,
    families: Vec<String>,
    /// How far from the normal weight and width it is.
    off: (u16, bool),
    chars: BTreeSet<char>,
}

impl Finder {
    /// Looks among the fonts installed on this computer.
    pub fn system() -> Self {
        Self::new(Database::load_system_fonts)
    }

    /// Finds nothing (tests).
    pub fn none() -> Self {
        Self::new(|_| {})
    }

    /// Looks among the fonts that `installed` puts in a database.
    pub fn new(installed: impl Fn(&mut Database) + Send + 'static) -> Self {
        Self {
            installed: Box::new(installed),
            faces: None,
            taken: ExportFonts::bundled()
                .families()
                .map(str::to_owned)
                .collect(),
            fonts: 0,
            bytes: 0,
        }
    }

    /// The fonts to add for `wanted`, as few as have them, in the order to
    /// add them. Characters no usable font has are left out.
    pub fn find(&mut self, wanted: &BTreeSet<char>) -> Vec<SystemFont> {
        let (db, faces) = self.faces.get_or_insert_with(|| {
            let mut db = Database::new();
            // A font that breaks the parser ends the list; those before it
            // are in.
            let _ = catch(|| (self.installed)(&mut db));
            let faces = worth_trying(&db);
            (db, faces)
        });
        let mut covers = Vec::new();
        // One that breaks the parser is never tried again.
        faces.retain(|&id| {
            let seen = catch(|| coverage(db, id, wanted));
            seen.is_ok_and(|cover| {
                covers.extend(cover);
                true
            })
        });
        let mut found = Vec::new();
        let mut left = wanted.clone();
        while self.fonts < MAX_FONTS
            && let Some(c) = choice::first(&left)
        {
            let Some(at) = best(&covers, c, wanted, &left) else {
                left.remove(&c);
                continue;
            };
            // Out of the list either way: a font that fails is not tried
            // again for the next character.
            let taken = covers.remove(at);
            let family = taken.families[0].clone();
            if self.taken.contains(&family) {
                continue;
            }
            let room = MAX_BYTES - self.bytes;
            let load = || Some(SystemFont::new(family.clone(), read(db, taken.id, room)?));
            let Some(font) = catch(load).ok().flatten() else {
                continue;
            };
            let of_font: String = taken.chars.iter().collect();
            if !check::usable(&font, &of_font) {
                // Nor in a later search.
                faces.retain(|id| *id != taken.id);
                continue;
            }
            self.fonts += 1;
            self.bytes += font.data.bytes().len() as u64;
            self.taken.insert(family);
            left.retain(|c| !taken.chars.contains(c));
            found.push(font);
        }
        found
    }
}

/// The upright faces of `db`, those of normal weight and width first, then
/// by name, so the same computer always gives the same fonts.
fn worth_trying(db: &Database) -> Vec<ID> {
    let mut faces: Vec<&FaceInfo> = db
        .faces()
        .filter(|f| f.style == Style::Normal && f.families.first().is_some_and(plain_name))
        .collect();
    faces.sort_by_cached_key(|f| {
        (
            off(f),
            f.monospaced,
            f.families[0].0.clone(),
            f.post_script_name.clone(),
        )
    });
    faces.into_iter().map(|f| f.id).collect()
}

/// How far a face is from the normal weight, and whether it is from the
/// normal width.
fn off(face: &FaceInfo) -> (u16, bool) {
    (
        face.weight.0.abs_diff(Weight::NORMAL.0),
        face.stretch != Stretch::Normal,
    )
}

/// Whether an SVG can name the family between quotes as it is.
fn plain_name<L>((name, _): &(String, L)) -> bool {
    !name.is_empty() && !name.contains(|c: char| c.is_control() || "'\"\\,;".contains(c))
}

/// The characters of `wanted` that face `id` has, if it has any and may be
/// used.
fn coverage(db: &Database, id: ID, wanted: &BTreeSet<char>) -> Option<Coverage> {
    let info = db.face(id)?;
    let chars = db.with_face_data(id, |bytes, index| {
        let font = FontRef::from_index(bytes, index).ok()?;
        let map = font.charmap();
        let chars: BTreeSet<char> = (wanted.iter().copied())
            .filter(|&c| map.map(c).is_some_and(|g| g.to_u32() != 0))
            .collect();
        (!chars.is_empty() && drawable(&font) && embeddable(&font)).then_some(chars)
    })??;
    Some(Coverage {
        id,
        families: info.families.iter().map(|(name, _)| name.clone()).collect(),
        off: off(info),
        chars,
    })
}

/// Whether every part of the app draws the font alike: from outlines a PDF
/// can hold, and without colours, which only the exports would show.
fn drawable(font: &FontRef<'_>) -> bool {
    let has = |tag: &[u8; 4]| font.table_data(Tag::new(tag)).is_some();
    (has(b"glyf") || has(b"CFF ")) && ![b"COLR", b"CBDT", b"sbix", b"SVG "].into_iter().any(has)
}

/// Whether the font's licence bits (OS/2 `fsType`) let a PDF hold a part of
/// it. A font that says nothing may be embedded.
fn embeddable(font: &FontRef<'_>) -> bool {
    /// The bits for "restricted", "preview and print" and "editable"; the
    /// least strict one that is set counts.
    const USAGE: u16 = 0x000E;
    const RESTRICTED: u16 = 0x0002;
    const NO_SUBSET: u16 = 0x0100;
    const BITMAPS_ONLY: u16 = 0x0200;
    let bits = font.os2().map_or(0, |os2| os2.fs_type());
    bits & USAGE != RESTRICTED && bits & (NO_SUBSET | BITMAPS_ONLY) == 0
}

/// The place in `covers` of the font to take for `c`: by the names for its
/// script, then the most normal face, then the one with most of what is
/// `left`, then the first.
fn best(
    covers: &[Coverage],
    c: char,
    wanted: &BTreeSet<char>,
    left: &BTreeSet<char>,
) -> Option<usize> {
    let names = choice::families(c, wanted);
    let known = |cover: &Coverage| {
        let place = |name: &String| names.iter().position(|n| n == name);
        cover.families.iter().filter_map(place).min()
    };
    let having = covers
        .iter()
        .enumerate()
        .filter(|(_, f)| f.chars.contains(&c));
    having
        .min_by_key(|(at, cover)| {
            let more = cover.chars.intersection(left).count();
            (
                known(cover).unwrap_or(usize::MAX),
                cover.off,
                usize::MAX - more,
                *at,
            )
        })
        .map(|(at, _)| at)
}

/// The file of face `id`, read into memory if it takes at most `room`.
fn read(db: &Database, id: ID, room: u64) -> Option<FontData> {
    let (source, index) = db.face_source(id)?;
    let bytes = match source {
        Source::File(path) => {
            use std::io::Read as _;
            let file = std::fs::File::open(path).ok()?;
            let mut bytes = Vec::new();
            file.take(room + 1).read_to_end(&mut bytes).ok()?;
            bytes
        }
        Source::Binary(data) | Source::SharedFile(_, data) => (*data).as_ref().to_vec(),
    };
    (bytes.len() as u64 <= room).then(|| FontData {
        index,
        ..FontData::from_owned(bytes)
    })
}
