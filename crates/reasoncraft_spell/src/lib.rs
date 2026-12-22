//! Offline English (American and British) and Dutch spell checking on bundled
//! Hunspell dictionaries.

#[cfg(test)]
mod english_tests;
mod suggest;
#[cfg(test)]
mod tests;
mod tokens;

use std::ops::Range;

use unicode_normalization::UnicodeNormalization as _;

pub use tokens::words;

/// A hyphen that shows only where a line breaks: part of the word it is
/// in, but not of its spelling.
const SOFT_HYPHEN: char = '\u{ad}';

/// `word` without soft hyphens, its accents composed with their letters
/// (NFC), as the dictionaries have them.
fn composed(word: &str) -> String {
    word.chars().filter(|&c| c != SOFT_HYPHEN).nfc().collect()
}

/// `word` as it is looked up: words with the same form are one word,
/// however they are written (no soft hyphens, accents composed with their
/// letters, straight apostrophes).
pub fn lookup_form(word: &str) -> String {
    composed(word).replace('’', "'")
}

/// `word` as a personal dictionary keeps it (trimmed, no soft hyphens,
/// accents composed with their letters), or `None` for a word no
/// dictionary can hold: a blank one, or one holding `/` (the dictionary
/// would read what follows as affix flags).
pub fn personal_word(word: &str) -> Option<String> {
    let word = composed(word.trim());
    (!word.is_empty() && !word.contains('/')).then_some(word)
}

/// The longest word that gets suggestions, in characters (Hunspell's
/// MAXWORDLEN): finding them takes time superlinear in the length, and a
/// worker cannot be stopped half way.
pub const MAX_SUGGEST_CHARS: usize = 100;

/// Languages with a dictionary; English has two.
pub const LANGUAGES: [&str; 2] = ["en", "nl"];

/// The one of [`LANGUAGES`] that checks text with language tag `tag`: its
/// language part counts, in any case (`nl` for `nl-NL`). `None` for
/// another language.
pub fn dictionary(tag: &str) -> Option<&'static str> {
    let language = tag.split(['-', '_', '.', '@']).next()?;
    LANGUAGES
        .into_iter()
        .find(|l| l.eq_ignore_ascii_case(language))
}

#[derive(Debug, thiserror::Error)]
pub enum SpellError {
    #[error("unsupported language {0}")]
    Unsupported(String),
    #[error("dictionary failed to load: {0}")]
    Parse(String),
}

/// An affix file and its word list.
type Source = (&'static str, &'static str);

/// American and British English. The British list writes "organise", so the
/// two together also accept "organize" beside "colour".
const ENGLISH: [Source; 2] = [
    (
        include_str!("../dict/en/index.aff"),
        include_str!("../dict/en/index.dic"),
    ),
    (
        include_str!("../dict/en-GB/index.aff"),
        include_str!("../dict/en-GB/index.dic"),
    ),
];

const DUTCH: [Source; 1] = [(
    include_str!("../dict/nl/index.aff"),
    include_str!("../dict/nl/index.dic"),
)];

/// The loaded dictionaries of a language plus the user's personal words. A
/// word is right when any of them has it.
pub struct Speller {
    /// At least one; the first also holds the personal words.
    dicts: Vec<spellbook::Dictionary>,
    failures: Vec<SpellError>,
}

impl Speller {
    /// The dictionaries for language tag `lang` (see [`dictionary`]). When
    /// one of two does not load, the other does the work alone (see
    /// [`Speller::failures`]).
    pub fn load(lang: &str) -> Result<Speller, SpellError> {
        match dictionary(lang) {
            Some("en") => Speller::of(&ENGLISH),
            Some("nl") => Speller::of(&DUTCH),
            _ => Err(SpellError::Unsupported(lang.to_string())),
        }
    }

    fn of(sources: &[Source]) -> Result<Speller, SpellError> {
        let mut dicts = Vec::new();
        let mut failures = Vec::new();
        for (aff, dic) in sources {
            match spellbook::Dictionary::new(aff, dic) {
                Ok(dict) => dicts.push(dict),
                Err(e) => failures.push(SpellError::Parse(e.to_string())),
            }
        }
        if dicts.is_empty() {
            let none = || SpellError::Parse("no dictionary".to_owned());
            return Err(failures.pop().unwrap_or_else(none));
        }
        Ok(Speller { dicts, failures })
    }

    /// Why a dictionary of the language is missing, for each that is.
    pub fn failures(&self) -> &[SpellError] {
        &self.failures
    }

    /// Whether a single token is spelled correctly. Hyphenated tokens pass when the
    /// whole token checks or every part does.
    pub fn check_word(&self, word: &str) -> bool {
        let word = lookup_form(word);
        if self.has(&word) {
            return true;
        }
        word.contains('-')
            && word
                .split('-')
                .all(|part| part.is_empty() || self.has(part))
    }

    fn has(&self, word: &str) -> bool {
        self.dicts.iter().any(|d| d.check(word))
    }

    /// Byte ranges of misspelled words in `text`.
    pub fn misspelled(&self, text: &str) -> Vec<Range<usize>> {
        words(text)
            .into_iter()
            .filter(|r| !self.check_word(&text[r.clone()]))
            .collect()
    }

    /// Up to `max` corrections for `word`; none for a word longer than
    /// [`MAX_SUGGEST_CHARS`].
    pub fn suggest(&self, word: &str, max: usize) -> Vec<String> {
        let word = lookup_form(word);
        if word.chars().nth(MAX_SUGGEST_CHARS).is_some() {
            return Vec::new();
        }
        let lists = self.dicts.iter().map(|dict| {
            let mut found = Vec::new();
            dict.suggest(&word, &mut found);
            found
        });
        let mut out = lists
            .reduce(|a, b| suggest::merge(&word, a, b))
            .unwrap_or_default();
        out.truncate(max);
        out
    }

    /// Adds a word to the personal dictionary for this session. Returns
    /// false, adding nothing, for a word [`personal_word`] refuses.
    pub fn add_word(&mut self, word: &str) -> bool {
        let Some(word) = personal_word(word) else {
            return false;
        };
        // One dictionary that has it is enough.
        let dict = self.dicts.first_mut();
        dict.is_some_and(|d| d.add(&lookup_form(&word)).is_ok())
    }
}
