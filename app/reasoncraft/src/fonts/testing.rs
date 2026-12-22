//! A font for tests: boxes for a few letters of scripts egui's fonts lack
//! (see `tests/fonts/make.py`).

use eframe::egui::FontData;
use skrifa::raw::TableProvider as _;

use super::SystemFont;

pub const SCRIPTS: &[u8] = include_bytes!("../../tests/fonts/scripts.ttf");

pub fn scripts() -> SystemFont {
    SystemFont::new(
        "ReasonCraft Test Scripts".to_owned(),
        FontData::from_static(SCRIPTS),
    )
}

/// [`SCRIPTS`] with other licence bits (OS/2 `fsType`).
pub fn with_fs_type(bits: u16) -> Vec<u8> {
    let font = skrifa::FontRef::new(SCRIPTS).unwrap();
    let at = table_start(&font, b"OS/2") + font.os2().unwrap().fs_type_byte_range().start;
    let mut bytes = SCRIPTS.to_vec();
    bytes[at..at + 2].copy_from_slice(&bits.to_be_bytes());
    bytes
}

/// `bytes` (a copy of [`SCRIPTS`]) with another weight.
pub fn with_weight(bytes: &[u8], weight: u16) -> Vec<u8> {
    let font = skrifa::FontRef::new(SCRIPTS).unwrap();
    // `usWeightClass` is the third field of OS/2.
    let at = table_start(&font, b"OS/2") + 4;
    let mut bytes = bytes.to_vec();
    bytes[at..at + 2].copy_from_slice(&weight.to_be_bytes());
    bytes
}

/// `bytes` (a copy of [`SCRIPTS`]) without `c`, which must have a segment of
/// its own in the character map: the segment gets the next code.
pub fn without(bytes: &[u8], c: char) -> Vec<u8> {
    let font = skrifa::FontRef::new(SCRIPTS).unwrap();
    let start = table_start(&font, b"cmap");
    let len = font.table_data(skrifa::Tag::new(b"cmap")).unwrap().len();
    let code = u16::try_from(u32::from(c)).unwrap();
    let mut bytes = bytes.to_vec();
    for pair in bytes[start..start + len].as_chunks_mut::<2>().0 {
        if *pair == code.to_be_bytes() {
            *pair = (code + 1).to_be_bytes();
        }
    }
    bytes
}

/// [`SCRIPTS`] with table `tag` filled with `byte`.
pub fn with_broken(tag: &[u8; 4], byte: u8) -> Vec<u8> {
    let font = skrifa::FontRef::new(SCRIPTS).unwrap();
    let start = table_start(&font, tag);
    let len = font.table_data(skrifa::Tag::new(tag)).unwrap().len();
    let mut bytes = SCRIPTS.to_vec();
    bytes[start..start + len].fill(byte);
    bytes
}

fn table_start(font: &skrifa::FontRef<'_>, tag: &[u8; 4]) -> usize {
    let table = font.table_data(skrifa::Tag::new(tag)).unwrap();
    table.as_bytes().as_ptr() as usize - SCRIPTS.as_ptr() as usize
}
