//! A text field's buffer with a length limit that tells when something did
//! not fit.

use std::any::TypeId;
use std::ops::Range;

use eframe::egui::TextBuffer;
use eframe::egui::text::CharIndex;
use reasoncraft_core::caps::capped;

/// Edits `text`, keeping it within `max` characters: of a longer paste
/// only what fits goes in, before the field lays anything out, and the text
/// already there stays whole. egui's own `char_limit` does the same but
/// does not tell that it left something out.
pub struct CappedText<'a> {
    text: &'a mut String,
    max: usize,
    /// Part of what was typed or pasted did not fit.
    pub cut: bool,
}

impl<'a> CappedText<'a> {
    pub fn new(text: &'a mut String, max: usize) -> Self {
        Self {
            text,
            max,
            cut: false,
        }
    }
}

impl TextBuffer for CappedText<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.text
    }

    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        let room = self.max.saturating_sub(self.text.chars().count());
        let fits = capped(text, room);
        self.cut |= fits.len() < text.len();
        self.text.insert_text(fits, at)
    }

    fn delete_char_range(&mut self, range: Range<CharIndex>) {
        self.text.delete_char_range(range);
    }

    fn type_id(&self) -> TypeId {
        TypeId::of::<CappedText<'static>>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_fits_goes_in() {
        let mut text = "één".to_owned();
        let mut field = CappedText::new(&mut text, 5);
        assert_eq!(field.insert_text("日", CharIndex(1)), 1);
        assert!(!field.cut);
        assert_eq!(field.insert_text("xyz", CharIndex(0)), 1);
        assert!(field.cut);
        assert_eq!(field.insert_text("q", CharIndex(5)), 0, "full");
        assert_eq!(text, "xé日én");
    }

    /// Text over the limit already is left alone: it can only shrink.
    #[test]
    fn longer_text_stays() {
        let mut text = "abcdef".to_owned();
        let mut field = CappedText::new(&mut text, 3);
        assert_eq!(field.insert_text("x", CharIndex(0)), 0);
        field.delete_char_range(CharIndex(0)..CharIndex(1));
        assert_eq!(text, "bcdef");
    }
}
