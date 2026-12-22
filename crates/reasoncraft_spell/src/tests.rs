use super::*;

fn flagged<'a>(s: &Speller, text: &'a str) -> Vec<&'a str> {
    s.misspelled(text).into_iter().map(|r| &text[r]).collect()
}

#[test]
fn english_basics() {
    let s = Speller::load("en").unwrap();
    assert!(flagged(&s, "The quick brown fox jumps").is_empty());
    assert_eq!(flagged(&s, "I recieve teh mail"), ["recieve", "teh"]);
    assert!(s.suggest("recieve", 5).contains(&"receive".to_string()));
}

#[test]
fn dutch_basics() {
    let s = Speller::load("nl").unwrap();
    assert!(flagged(&s, "Dit is een fietsenstalling bij het station").is_empty());
    for w in ["tijdsgebonden", "ijsje", "e-mail", "zo’n"] {
        assert!(flagged(&s, w).is_empty(), "{w} should be accepted");
    }
    assert_eq!(flagged(&s, "fietz"), ["fietz"]);
}

#[test]
fn unsupported_language() {
    assert!(matches!(
        Speller::load("fr"),
        Err(SpellError::Unsupported(_))
    ));
}

#[test]
fn tokenizer_skips_urls_numbers_acronyms() {
    let text = "See https://x.nl, NATO and 2024 or a@b.nl";
    let got: Vec<&str> = words(text).into_iter().map(|r| &text[r]).collect();
    assert_eq!(got, ["See", "and", "or"]);
}

#[test]
fn tokenizer_keeps_internal_connectors_only() {
    let text = "'quoted' don’t well-known -dash- x1 www.site.nl A";
    let got: Vec<&str> = words(text).into_iter().map(|r| &text[r]).collect();
    assert_eq!(got, ["quoted", "don’t", "well-known", "dash"]);
}

#[test]
fn add_word_accepts() {
    let mut s = Speller::load("en").unwrap();
    assert_eq!(flagged(&s, "Reasoncraftish"), ["Reasoncraftish"]);
    assert!(s.add_word("Reasoncraftish"));
    assert!(flagged(&s, "Reasoncraftish").is_empty());
}

#[test]
fn add_word_refuses_affix_flags_and_blanks() {
    let mut s = Speller::load("en").unwrap();
    for bad in ["Reasoncraftish/S", "/", "", "  "] {
        assert!(!s.add_word(bad), "{bad:?} must be refused");
    }
    assert_eq!(
        flagged(&s, "Reasoncraftish"),
        ["Reasoncraftish"],
        "nothing added"
    );
}

#[test]
fn ranges_on_char_boundaries() {
    let s = Speller::load("en").unwrap();
    let text = "😀 café 😀 teh é";
    for r in words(text) {
        assert!(text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
    }
    // The English dictionary may or may not know "café"; either way the slices are exact.
    let bad = flagged(&s, text);
    assert!(bad.contains(&"teh") && bad.iter().all(|w| ["café", "teh"].contains(w)));
}

#[test]
#[ignore = "timing; run with --release"]
fn load_speed() {
    use std::time::Instant;
    for lang in LANGUAGES {
        let t = Instant::now();
        let s = Speller::load(lang).unwrap();
        assert!(
            t.elapsed().as_secs_f64() < 1.5,
            "{lang} load {:?}",
            t.elapsed()
        );
        let t = Instant::now();
        for i in 0..10_000 {
            let _ = s.check_word(if i % 2 == 0 { "the" } else { "huis" });
        }
        assert!(
            t.elapsed().as_millis() < 200,
            "{lang} check {:?}",
            t.elapsed()
        );
    }
}

#[test]
fn no_suggestions_for_words_past_hunspells_length() {
    // Suggesting takes time superlinear in the length (346 characters
    // took 28 s, uncancellable): past MAX_SUGGEST_CHARS there are none.
    let s = Speller::load("nl").unwrap();
    let long = "ziekenhuisparkeerplaats".repeat(15) + "q";
    let start = std::time::Instant::now();
    assert!(s.suggest(&long, 5).is_empty());
    assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    let at_cap = "x".repeat(MAX_SUGGEST_CHARS + 1);
    assert!(s.suggest(&at_cap, 5).is_empty());
    assert!(!s.suggest("ziekenhuisparkeerplaatz", 5).is_empty());
}

/// Combining marks (a decomposed "é") and soft hyphens belong to the word:
/// it is looked up composed and without the hyphens, and its range covers
/// every byte of it.
#[test]
fn marks_and_soft_hyphens_belong_to_the_word() {
    let s = Speller::load("nl").unwrap();
    for good in [
        "cafe\u{301}",
        "ideee\u{308}n",
        "fietsen\u{ad}stalling",
        "e-\u{ad}mail",
        "zo\u{ad}’n",
    ] {
        let text = format!("een {good} hier");
        assert!(flagged(&s, &text).is_empty(), "{good:?} is a word");
        assert_eq!(words(&text)[1], 4..4 + good.len(), "{good:?} is one word");
    }
    // A soft hyphen that no letter follows joins nothing.
    assert_eq!(
        flagged(&s, "\u{ad}tehh\u{ad}\u{ad} fietz\u{ad}."),
        ["tehh", "fietz"]
    );
    // Replacing the range leaves nothing of the old word behind.
    let text = "één fie\u{301}\u{ad}tz.";
    let bad = s.misspelled(text);
    assert_eq!((bad.len(), bad[0].clone()), (1, 6..15));
    let mut fixed = text.to_owned();
    fixed.replace_range(bad[0].clone(), "fiets");
    assert_eq!(fixed, "één fiets.");
    let chars = |to: usize| text[..to].chars().count();
    assert_eq!((chars(6), chars(15)), (4, 11), "the range in characters");
    // One letter or an acronym is still skipped, however it is written.
    for skipped in ["e\u{301}", "x\u{ad}", "\u{ad}", "NA\u{ad}TO", "E\u{301}E"] {
        assert!(words(skipped).is_empty(), "{skipped:?}");
    }
}

#[test]
fn suggestions_and_personal_words_ignore_marks_and_soft_hyphens() {
    let mut s = Speller::load("nl").unwrap();
    assert!(s.suggest("fie\u{ad}tz", 5).contains(&"fiets".to_owned()));
    assert_eq!(s.suggest("ide\u{308}enn", 5), s.suggest("ideënn", 5));
    assert!(!s.check_word("blorbé"));
    assert!(s.add_word("blor\u{ad}be\u{301}"));
    assert!(s.check_word("blorbé") && s.check_word("blorbe\u{301}"));
    assert_eq!(personal_word(" be\u{301}\u{ad}x ").as_deref(), Some("béx"));
    assert_eq!(personal_word("don’t").as_deref(), Some("don’t"));
    assert_eq!(personal_word("\u{ad}"), None);
}

#[test]
fn words_in_other_scripts_are_skipped() {
    let got =
        |text: &'static str| -> Vec<&str> { words(text).into_iter().map(|r| &text[r]).collect() };
    assert_eq!(
        got("The word λόγος and слово or 言葉 and שלום"),
        ["The", "word", "and", "or", "and"]
    );
    assert_eq!(got("β-carotene हिन्दी"), [""; 0], "also partly");
    let latin = "Łódź straße œuvre Đức ỳes ﬁne";
    assert_eq!(got(latin), latin.split(' ').collect::<Vec<_>>());
}

#[test]
fn bare_domains_are_skipped() {
    let got =
        |text: &'static str| -> Vec<&str> { words(text).into_iter().map(|r| &text[r]).collect() };
    for skipped in [
        "exmaple.com",
        "(sub.exmaple.co.uk)",
        "exmaple.nl/patth?q=thinng",
        "exmaple.org:8080/x",
        "my-exmaple.com.",
        "EXMAPLE.COM",
        "“münchenn.de”",
    ] {
        assert_eq!(got(skipped), [""; 0], "{skipped}");
    }
    // The words around one are checked, and so is a missing space.
    assert_eq!(got("teh/exmaple.com, zie"), ["teh", "zie"]);
    assert_eq!(got("exmaple.com’s"), [""; 0]);
    assert_eq!(
        got("the mial.Then wait...what"),
        ["the", "mial", "Then", "wait", "what"]
    );
    assert_eq!(got("either/orr"), ["either", "orr"]);
    // A number is no name, and only a well-known ending takes what
    // follows with it.
    assert_eq!(got("1.recieve 2.3.recieve"), ["recieve", "recieve"]);
    assert_eq!(got("etc.recieve/teh etc.recieve:teh"), ["teh", "teh"]);
    assert_eq!(got("exmaple.com:teh"), ["teh"]);
    assert_eq!(got("exmaple.com:80/patth exmaple.nl#thinng"), [""; 0]);
}

#[test]
fn a_region_reads_as_its_language() {
    for (tag, word) in [
        ("nl-NL", "fietsenstalling"),
        ("NL_be", "fiets"),
        ("en-GB", "house"),
    ] {
        assert!(Speller::load(tag).unwrap().check_word(word), "{tag}");
    }
    assert_eq!(dictionary("nl-NL"), Some("nl"));
    for other in ["", "fr", "nld", "fr-NL"] {
        assert_eq!(dictionary(other), None, "{other:?}");
    }
}
