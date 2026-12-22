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
