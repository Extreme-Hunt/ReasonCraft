//! English is checked by two dictionaries, American and British ("ise").

use super::*;

fn right(s: &Speller, words: &[&str]) {
    for w in words {
        assert!(s.check_word(w), "{w} is a word");
    }
}

fn wrong(s: &Speller, words: &[&str]) {
    for w in words {
        assert!(!s.check_word(w), "{w} is no word");
    }
}

#[test]
fn british_and_american_spelling_are_both_right() {
    for tag in ["en", "en-US", "en-GB", "en_AU", "EN-ca"] {
        let s = Speller::load(tag).unwrap();
        right(&s, &["organise", "colour", "travelled", "centre"]);
        right(&s, &["organize", "color", "traveled", "center"]);
        right(&s, &["house", "don’t"]);
        wrong(&s, &["coluor", "organice", "teh"]);
    }
}

#[test]
fn compounds_and_capitals_go_by_either_dictionary() {
    let s = Speller::load("en").unwrap();
    right(&s, &["Colour", "COLOUR", "Color", "Organise", "ORGANIZE"]);
    right(&s, &["colour-blind", "color-blind", "Colour-coded"]);
    // Also with a part from each.
    right(&s, &["colour-center", "Centre’s", "center’s"]);
    wrong(&s, &["Coluor", "COLUOR", "colour-cetner", "coluor-blind"]);
    // A name keeps its capital.
    right(&s, &["London", "LONDON"]);
    wrong(&s, &["london"]);
}

#[test]
fn suggestions_come_from_both_dictionaries_once() {
    let s = Speller::load("en").unwrap();
    let all = s.suggest("coluor", 20);
    let place = |w: &str| all.iter().position(|s| s == w);
    let first_five = |w: &str| assert!(place(w).is_some_and(|i| i < 5), "{w}: {all:?}");
    first_five("colour");
    first_five("color");
    for (word, wanted) in [
        ("recieve", "receive"),
        ("orgnaise", "organise"),
        ("orgnaize", "organize"),
        ("Coluor", "Colour"),
        ("teh", "the"),
    ] {
        let found = s.suggest(word, 5);
        assert!(found.iter().any(|w| w == wanted), "{word}: {found:?}");
        assert!(found.len() <= 5);
        let mut once = found.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), found.len(), "{word}: {found:?}");
        for w in &found {
            assert!(
                w.split(' ').all(|part| s.check_word(part)),
                "{w} is suggested but not right"
            );
        }
    }
}

#[test]
fn a_personal_word_counts_beside_both_dictionaries() {
    let mut s = Speller::load("en").unwrap();
    wrong(&s, &["Blorbish", "colour-Blorbish"]);
    assert!(s.add_word("Blorbish"));
    right(&s, &["Blorbish", "colour-Blorbish", "color-Blorbish"]);
}

#[test]
fn one_dictionary_works_when_the_other_does_not_load() {
    const BROKEN: Source = ("FLAG nonsense\n", "1\nhouse\n");
    let [american, british] = ENGLISH;
    for (sources, has, lacks) in [
        ([BROKEN, british], "colour", "color"),
        ([american, BROKEN], "color", "colour"),
    ] {
        let mut s = Speller::of(&sources).unwrap();
        assert_eq!(s.failures().len(), 1);
        right(&s, &["house", has]);
        wrong(&s, &[lacks, "blorb"]);
        assert_eq!(s.suggest("coluor", 5), [has]);
        assert!(s.add_word("blorb") && s.check_word("blorb"));
    }
    assert!(Speller::of(&[BROKEN, BROKEN]).is_err());
    for lang in LANGUAGES {
        assert!(Speller::load(lang).unwrap().failures().is_empty());
    }
}

#[test]
#[ignore = "timing; run with --release"]
fn suggestion_speed() {
    let s = Speller::load("en").unwrap();
    let long = "misunderstandinginterpretationally".repeat(3)[..MAX_SUGGEST_CHARS].to_owned();
    for word in ["coluor", "recieve", "xqzvw", "internationalisatoin", &long] {
        let both = std::time::Instant::now();
        let found = s.suggest(word, 5);
        let both = both.elapsed();
        let each: Vec<_> = (s.dicts.iter())
            .map(|d| {
                let start = std::time::Instant::now();
                d.suggest(word, &mut Vec::new());
                start.elapsed()
            })
            .collect();
        println!("{word}: {both:?}, each {each:?}, {found:?}");
        assert!(both.as_secs_f64() < 3.0, "{word}: {both:?}");
    }
}
