//! The rows of a laid-out text, as text.
//!
//! A galley has the character of each glyph, and that is the text of a row
//! only as long as each character has one glyph, in reading order. Letters
//! of right-to-left scripts come in the order they are drawn, and a letter
//! with its marks can be several glyphs that all carry the letter. A row
//! made of those would be drawn or exported wrong. So there the glyphs only
//! tell where rows end, and the text comes from the source.

use eframe::egui::Galley;
use unicode_normalization::char::is_combining_mark;

/// The text of each row of `galley`, spaces at its end included.
pub(super) fn texts(galley: &Galley) -> Vec<String> {
    let drawn: Vec<String> = galley.rows.iter().map(|r| r.text()).collect();
    let mut rest = galley.text();
    let as_drawn = (galley.rows.iter().zip(&drawn)).all(|(row, text)| {
        let after = rest.strip_prefix(text.as_str());
        let after = after.and_then(|r| match row.ends_with_newline {
            true => r.strip_prefix('\n'),
            false => Some(r),
        });
        rest = after.unwrap_or(rest);
        after.is_some()
    });
    if as_drawn && rest.is_empty() {
        return drawn;
    }
    let mut rows = Vec::with_capacity(drawn.len());
    let mut paragraphs = galley.text().split('\n');
    let ends = galley.rows.iter().map(|r| r.ends_with_newline);
    let last = drawn.len().saturating_sub(1);
    let mut from = 0;
    for (at, newline) in ends.enumerate() {
        if newline || at == last {
            rows.extend(split(paragraphs.next().unwrap_or(""), &drawn[from..=at]));
            from = at + 1;
        }
    }
    rows
}

/// `text` cut into as many rows as `drawn`, the characters of the glyphs
/// in each. No character is lost or doubled, whatever the glyphs say.
fn split(text: &str, drawn: &[String]) -> Vec<String> {
    let glyphs: Vec<(usize, char)> = (drawn.iter().enumerate())
        .flat_map(|(row, chars)| chars.chars().map(move |c| (row, c)))
        .collect();
    let row_at = |g: usize| glyphs.get(g).map_or(drawn.len() - 1, |&(row, _)| row);
    let chars: Vec<char> = text.chars().collect();
    let mut rows = vec![String::new(); drawn.len()];
    let (mut at, mut glyph, mut row) = (0, 0, 0);
    while at < chars.len() {
        let rtl = right_to_left(chars[at]);
        let same = |c: &&char| is_combining_mark(**c) || (rtl && right_to_left(**c));
        let len = 1 + chars[at + 1..].iter().take_while(same).count();
        for (i, &c) in chars[at..at + len].iter().enumerate() {
            // A word may be cut anywhere, a letter with its marks is not.
            let own = if rtl && !is_combining_mark(c) { i } else { 0 };
            row = row_at(glyph + own).max(row);
            rows[row].push(c);
        }
        at += len;
        glyph += len;
        // More glyphs than characters: up to the next character's glyph.
        if let Some(next) = chars.get(at) {
            let extra = glyphs.iter().skip(glyph).take(2 * len + 1);
            glyph += extra.map(|g| g.1).position(|c| c == *next).unwrap_or(0);
        }
    }
    rows
}

/// Whether `c` belongs to a script written from right to left.
pub(crate) fn right_to_left(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}'
        | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
