//! Which of the computer's fonts to take for a character: first the ones
//! its systems and common font packages have for that script, by name, then
//! any other.
//!
//! Chinese, Japanese and Korean share the Han characters but draw some of
//! them differently, so the other characters looked for decide: with kana
//! among them a Japanese font comes first, else with hangul a Korean one,
//! else the order is simplified Chinese, traditional Chinese, Japanese,
//! Korean.

use std::collections::BTreeSet;

use unicode_normalization::char::is_combining_mark;

const SIMPLIFIED: &[&str] = &[
    "Microsoft YaHei",
    "PingFang SC",
    "Hiragino Sans GB",
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "WenQuanYi Micro Hei",
    "WenQuanYi Zen Hei",
    "SimSun",
];
const TRADITIONAL: &[&str] = &[
    "Microsoft JhengHei",
    "PingFang TC",
    "Noto Sans CJK TC",
    "Noto Sans TC",
    "Source Han Sans TC",
];
const JAPANESE: &[&str] = &[
    // Of the same weight as "Yu Gothic" by name, but drawn less thin, so it
    // differs less from the other fonts beside it.
    "Yu Gothic UI",
    "Yu Gothic",
    "Meiryo",
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Source Han Sans",
    "IPAexGothic",
    "IPAGothic",
    "MS Gothic",
];
const KOREAN: &[&str] = &[
    "Malgun Gothic",
    "Apple SD Gothic Neo",
    "Noto Sans CJK KR",
    "Noto Sans KR",
    "Source Han Sans K",
    "NanumGothic",
];
const THAI: &[&str] = &["Leelawadee UI", "Thonburi", "Noto Sans Thai", "Loma"];
const INDIC: &[&str] = &[
    "Nirmala UI",
    "Kohinoor Devanagari",
    "Devanagari Sangam MN",
    "Noto Sans Devanagari",
    "Lohit Devanagari",
];
/// For every other script, and after a script's own.
const GENERAL: &[&str] = &[
    "Segoe UI",
    "Arial Hebrew",
    "Geeza Pro",
    "Noto Sans",
    "Noto Sans Hebrew",
    "Noto Sans Arabic",
    "Segoe UI Symbol",
    "Apple Symbols",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "DejaVu Sans",
    "Arial",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Kana,
    Hangul,
    Han,
    Thai,
    Indic,
    Other,
}

fn script(c: char) -> Script {
    match c {
        '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => Script::Kana,
        '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7FF}' => {
            Script::Hangul
        }
        '\u{2E80}'..='\u{303F}'
        | '\u{3100}'..='\u{312F}'
        | '\u{31A0}'..='\u{31EF}'
        | '\u{3200}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FF00}'..='\u{FFEF}'
        | '\u{20000}'..='\u{3FFFF}' => Script::Han,
        '\u{0E00}'..='\u{0E7F}' => Script::Thai,
        '\u{0900}'..='\u{0DFF}' => Script::Indic,
        _ => Script::Other,
    }
}

/// The character of `wanted` to look for first. Kana and hangul go before
/// Han characters, as their fonts have most of those too. A character that
/// shows nothing decides nothing: it would take the font for a script the
/// text may not have. Nor does a mark, as egui shows a letter in the first
/// font that has the letter, whatever has its marks.
pub(super) fn first(wanted: &BTreeSet<char>) -> Option<char> {
    let rank = |c: &char| match script(*c) {
        Script::Kana => 0,
        Script::Hangul => 1,
        Script::Han => 2,
        _ => 3,
    };
    (wanted.iter().copied())
        .filter(|&c| !is_combining_mark(c) && !blank(c))
        .min_by_key(|c| (rank(c), *c))
}

/// Whether `c` shows nothing by design: spaces, fillers and the characters
/// Unicode calls ignorable.
fn blank(c: char) -> bool {
    c.is_whitespace()
        || matches!(c, '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}'
            | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFF8}'
            | '\u{E0000}'..='\u{E0FFF}')
}

/// The families to try for `c`, best first, when `text` holds the
/// characters looked for.
pub(super) fn families(c: char, text: &BTreeSet<char>) -> Vec<&'static str> {
    let has = |s| text.iter().any(|&c| script(c) == s);
    let own: &[&[&str]] = match script(c) {
        Script::Kana => &[JAPANESE],
        Script::Hangul => &[KOREAN],
        Script::Han if has(Script::Kana) => &[JAPANESE, SIMPLIFIED, TRADITIONAL, KOREAN],
        Script::Han if has(Script::Hangul) => &[KOREAN, SIMPLIFIED, TRADITIONAL, JAPANESE],
        Script::Han => &[SIMPLIFIED, TRADITIONAL, JAPANESE, KOREAN],
        Script::Thai => &[THAI],
        Script::Indic => &[INDIC],
        Script::Other => &[],
    };
    own.iter()
        .copied()
        .chain([GENERAL])
        .flatten()
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The family tried first for `c` in `text`.
    fn best(c: char, text: &str) -> &'static str {
        families(c, &text.chars().collect())[0]
    }

    #[test]
    fn han_characters_follow_the_kana_or_hangul_in_the_text() {
        assert_eq!(best('漢', "漢字かな"), "Yu Gothic UI");
        assert_eq!(best('漢', "漢字カナ한국"), "Yu Gothic UI");
        assert_eq!(best('漢', "漢字 한국어"), "Malgun Gothic");
        assert_eq!(best('漢', "漢字"), "Microsoft YaHei");
        let order = families('漢', &BTreeSet::from(['漢']));
        let at = |name| order.iter().position(|f| *f == name).unwrap();
        assert!(at("Microsoft YaHei") < at("Microsoft JhengHei"));
        assert!(at("Microsoft JhengHei") < at("Yu Gothic"));
        assert!(at("Yu Gothic") < at("Malgun Gothic"));
    }

    #[test]
    fn kana_and_hangul_are_looked_for_before_han() {
        let first = |text: &str| first(&text.chars().collect());
        assert_eq!(first("א漢かな한"), Some('か'));
        assert_eq!(first("א漢한"), Some('한'));
        assert_eq!(first("א漢"), Some('漢'));
        assert_eq!(first("א"), Some('א'));
        assert_eq!(first(""), None);
        assert_eq!(first("\u{3000}\u{1160}\u{E48}א"), Some('א'));
        assert_eq!(first("\u{3000}\u{1160}\u{E48}"), None);
    }

    #[test]
    fn each_script_starts_with_its_own_fonts() {
        assert_eq!(best('ก', "ก"), "Leelawadee UI");
        assert_eq!(best('क', "क"), "Nirmala UI");
        assert_eq!(best('ש', "ש"), "Segoe UI");
    }
}
