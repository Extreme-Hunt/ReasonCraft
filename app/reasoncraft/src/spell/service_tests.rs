//! Tests of the spell service: loading, the cache and suggestions.

use std::time::{Duration, Instant};

use super::*;

/// Poll `service` until `lang` is loaded (or 20 s pass).
pub(crate) fn wait(service: &mut SpellService, lang: &str) -> Arc<Speller> {
    let start = Instant::now();
    loop {
        if let Some(s) = service.get(lang) {
            return s;
        }
        assert!(start.elapsed().as_secs() < 20, "{lang} never loaded");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn dictionary_loads_off_ui_thread() {
    let mut s = SpellService::new(&[]);
    let hold = Hold::default();
    s.hold = Some(hold.clone());
    assert!(s.get("en").is_none(), "the first call only starts the load");
    assert!(s.is_loading("en") && s.busy());
    assert!(s.misspelled("en", "teh").is_none(), "no underlines yet");
    hold.release();
    let speller = wait(&mut s, "en");
    assert!(!speller.check_word("recieve"));
    assert!(!s.busy());
    let found = s.misspelled("en", "I recieve").unwrap();
    assert_eq!(found.first(), Some(&(2..9)));
    assert_eq!(found.len(), 1);
}

#[test]
fn personal_and_ignored_words_are_accepted() {
    let mut s = SpellService::new(&["Reasoncraftish".to_owned()]);
    wait(&mut s, "en");
    assert!(s.misspelled("en", "Reasoncraftish").unwrap().is_empty());
    assert_eq!(s.misspelled("en", "teh blorb").unwrap().len(), 2);
    s.ignore_all("teh");
    assert_eq!(s.add_word(" blorb ").as_deref(), Some("blorb"));
    assert_eq!(s.add_word("blorb").as_deref(), Some("blorb"));
    assert_eq!(s.personal, ["Reasoncraftish", "blorb"], "kept once");
    assert!(s.misspelled("en", "teh blorb").unwrap().is_empty());
    assert!(s.add_word("a/b").is_none() && s.add_word(" ").is_none());
}

#[test]
fn unknown_language_fails_once() {
    let mut s = SpellService::new(&[]);
    assert!(s.get("fr").is_none());
    let start = Instant::now();
    while s.failure("fr").is_none() {
        assert!(start.elapsed().as_secs() < 20);
        s.poll_all();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.take_error().is_some());
    assert!(s.take_error().is_none(), "reported once");
    assert!(s.get("fr").is_none(), "not retried");
}

#[test]
fn typing_rechecks_one_line() {
    let mut s = SpellService::new(&[]);
    wait(&mut s, "en");
    let text = "The first line\nI recieve mail\nThe last line";
    let found = s.misspelled("en", text).unwrap();
    assert_eq!((found.len(), found[0].clone()), (1, 17..24));
    assert_eq!(s.checks_run(), 3, "each line checked once");
    // Typing in the middle line checks only that line again.
    let typed = "The first line\nI recieve maill\nThe last line";
    let found = s.misspelled("en", typed).unwrap();
    assert_eq!(found.as_slice(), [17..24, 25..30]);
    assert_eq!(s.checks_run(), 4);
}

#[test]
fn cache_keeps_the_lines_used_last() {
    use super::super::line_cache::LINE_CACHE;
    let mut s = SpellService::new(&[]);
    wait(&mut s, "en");
    let n = LINE_CACHE + 500;
    for i in 0..n {
        s.misspelled("en", &format!("teh {i}"));
    }
    assert_eq!(s.checks_run(), n as u64);
    assert!(s.cache.len() <= LINE_CACHE);
    s.misspelled("en", &format!("teh {}", n - 1));
    assert_eq!(s.checks_run(), n as u64, "a recent line is cached");
    s.misspelled("en", "teh 0");
    assert_eq!(s.checks_run(), n as u64 + 1, "the oldest was dropped");
}

#[test]
fn long_text_is_checked_once() {
    // More lines than the old cache held: the second look checks none.
    let mut s = SpellService::new(&[]);
    wait(&mut s, "en");
    let text: Vec<String> = (0..300)
        .map(|i| format!("line {i} with teh typo"))
        .collect();
    let text = text.join("\n");
    let first = s.misspelled("en", &text).unwrap();
    assert_eq!((first.len(), s.checks_run()), (300, 300));
    let again = s.misspelled("en", &text).unwrap();
    assert_eq!(again, first);
    assert_eq!(s.checks_run(), 300, "no new checks");
}

#[test]
fn a_region_uses_its_languages_dictionary() {
    let mut s = SpellService::new(&[]);
    wait(&mut s, "nl-NL");
    assert!(s.requested("nl") && s.requested("NL_be"));
    let found = s
        .misspelled("nl-NL", "een fietsenstalling, een fietz")
        .unwrap();
    assert_eq!((found.len(), found[0].clone()), (1, 25..30));
    assert_eq!(s.dicts.len(), 1, "loaded once");
}

#[test]
fn a_word_taken_out_of_the_personal_dictionary_is_misspelled_again() {
    let mut s = SpellService::new(&["blorb".to_owned(), "house".to_owned()]);
    wait(&mut s, "en");
    // Added while a suggestion job holds the dictionary: only accepted for
    // the session, which ends with its removal too.
    let held = s.get("en");
    s.add_word("snarfle").unwrap();
    drop(held);
    let text = "blorb house snarfle";
    assert!(s.misspelled("en", text).unwrap().is_empty());
    s.set_personal(&["snarfle".to_owned()]);
    wait(&mut s, "en");
    let found = s.misspelled("en", text).unwrap();
    let first = (found.len(), found[0].clone());
    assert_eq!(first, (1, 0..5), "the dictionary's own house stays");
    s.set_personal(&[]);
    wait(&mut s, "en");
    assert_eq!(s.misspelled("en", text).unwrap().len(), 2);
    // The same words in another order change nothing.
    s.set_personal(&["a1b".to_owned(), "b1a".to_owned()]);
    wait(&mut s, "en");
    s.set_personal(&["b1a".to_owned(), "a1b".to_owned()]);
    assert!(s.requested("en"));
}

#[test]
fn an_ignored_word_is_ignored_however_it_is_written() {
    let mut s = SpellService::new(&[]);
    wait(&mut s, "en");
    s.ignore_all("blor\u{ad}be\u{301}");
    let text = "blorb\u{e9} blorbe\u{301}";
    assert!(s.misspelled("en", text).unwrap().is_empty());
}

/// Taking a word out of the personal dictionary leaves the bundled ones as
/// they are, British and American alike.
#[test]
fn a_removed_word_is_right_only_if_a_dictionary_has_it() {
    let words = ["colour", "color", "blorb"].map(str::to_owned);
    let mut s = SpellService::new(&words);
    wait(&mut s, "en");
    let text = "colour color blorb";
    assert!(s.misspelled("en", text).unwrap().is_empty());
    s.set_personal(&[]);
    assert!(s.misspelled("en", text).is_none(), "loads afresh");
    wait(&mut s, "en-GB");
    let found = s.misspelled("en-GB", text).unwrap();
    assert_eq!((found.len(), found[0].clone()), (1, 13..18));
}
