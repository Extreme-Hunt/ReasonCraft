//! Word tokenizer for spell checking.

use std::ops::Range;

use unicode_normalization::char::is_combining_mark;

use crate::{SOFT_HYPHEN, composed};

fn is_connector(c: char) -> bool {
    matches!(c, '\'' | '’' | '-')
}

/// Whether `c` belongs to the letter before it: a combining mark (the
/// accent of a decomposed "é") or a soft hyphen.
fn is_attached(c: char) -> bool {
    c == SOFT_HYPHEN || is_combining_mark(c)
}

/// Whether `c` is a letter of the Latin script, in a block that holds
/// letters of it.
fn is_latin(c: char) -> bool {
    c.is_alphabetic()
        && matches!(c,
            '\0'..='\u{7f}'
            | '\u{aa}' | '\u{ba}'
            | '\u{c0}'..='\u{2af}'
            | '\u{1e00}'..='\u{1eff}'
            | '\u{2c60}'..='\u{2c7f}'
            | '\u{a722}'..='\u{a7ff}'
            | '\u{fb00}'..='\u{fb06}')
}

/// Whether the dictionaries can judge `token`: more than one letter, all
/// Latin, and not a short acronym.
fn is_checkable(token: &str) -> bool {
    let word = composed(token);
    let chars = || word.chars().filter(|&c| !is_combining_mark(c));
    let count = chars().count();
    let acronym = count <= 5 && chars().all(char::is_uppercase);
    count > 1 && !acronym && chars().all(|c| is_connector(c) || is_latin(c))
}

/// Whether `run` (letters, digits, dots and hyphens) reads as a domain
/// such as `example.co.uk`: labels between dots, the last of ASCII letters
/// in one case. A capital there ("end.Next") is a missing space instead.
fn is_domain(run: &str) -> bool {
    let Some((name, last)) = run.rsplit_once('.') else {
        return false;
    };
    let label = |l: &str| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-');
    last.len() > 1
        && last.chars().all(|c| c.is_ascii_alphabetic())
        && (last.chars().all(|c| c.is_ascii_lowercase()) || !run.contains(char::is_lowercase))
        && name.split('.').all(label)
}

/// Byte ranges of checkable words in `text`.
///
/// A word is a run of letters, with their combining marks and soft hyphens, that may
/// hold internal `'`, `’` or `-`. Chunks that look like URLs or e-mail addresses, bare
/// domains with what follows them, tokens with digits or letters of another script than
/// Latin, single letters and short all-caps acronyms are skipped.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut chunk_start = None;
    for (i, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        match (c.is_whitespace(), chunk_start) {
            (false, None) => chunk_start = Some(i),
            (true, Some(s)) => {
                chunk_words(text, s..i, &mut out);
                chunk_start = None;
            }
            _ => {}
        }
    }
    out
}

fn chunk_words(text: &str, chunk: Range<usize>, out: &mut Vec<Range<usize>>) {
    let s = &text[chunk.clone()];
    if s.contains("://") || s.contains('@') || s.to_lowercase().starts_with("www.") {
        return;
    }
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    // The byte at which character `i` starts (the end of `s` past the last).
    let byte = |i: usize| chars.get(i).map_or(s.len(), |c| c.0);
    // `i` moved past the characters that `more` holds for.
    let past = |mut i: usize, more: &dyn Fn(usize, char) -> bool| {
        while i < chars.len() && more(i, chars[i].1) {
            i += 1;
        }
        i
    };
    let in_word = |c: char| c.is_alphanumeric() || is_attached(c);
    let joins = |i: usize, c: char| {
        is_connector(c)
            && (chars[i + 1..].iter())
                .find(|n| !is_attached(n.1))
                .is_some_and(|n| n.1.is_alphanumeric())
    };
    let mut i = 0;
    // Up to where it is known not to be a domain.
    let mut looked = 0;
    while i < chars.len() {
        if !chars[i].1.is_alphanumeric() {
            i += 1;
            continue;
        }
        if i >= looked {
            looked = past(i, &|_, c| in_word(c) || matches!(c, '.' | '-'));
            let run = &s[byte(i)..byte(looked)];
            if is_domain(run.trim_end_matches(['.', '-'])) {
                if (chars.get(looked)).is_some_and(|c| matches!(c.1, '/' | ':' | '?' | '#')) {
                    return;
                }
                i = looked;
                continue;
            }
        }
        let start = i;
        i = past(i, &|i, c| in_word(c) || joins(i, c));
        let token = &s[byte(start)..byte(i)];
        if !token.chars().any(char::is_numeric) && is_checkable(token) {
            out.push(chunk.start + byte(start)..chunk.start + byte(i));
        }
    }
}
