use super::*;

#[test]
fn labels_tip_shows_the_table_linking_words() {
    for lang in crate::i18n::UI_LANGUAGES {
        let w = linking_words(lang);
        let words = format!("{}, {}, {}", w.because, w.but, w.however);
        let tip = toggle_tip(lang, "labels");
        assert!(tip.contains(&words), "{lang}: {tip}");
        // The words come from the placeable, not from the .ftl text.
        let mut args = crate::i18n::FluentArgs::new();
        args.set("words", "W1, W2, W3");
        let tip = crate::i18n::t_lang_args(lang, "outline.tip.labels", &args);
        assert!(tip.contains("W1, W2, W3") && !tip.contains(&words), "{tip}");
    }
    assert_eq!(toggle_tip("en", "notes"), "Include notes");
}

#[test]
fn rows_flatten_only_the_start_of_long_text() {
    assert_eq!(
        one_line_start(
            "a  b
c", 10
        ),
        ("a b c".to_owned(), false)
    );
    let long = "word ".repeat(10_000);
    let (start, more) = one_line_start(&long, SHOWN_CHARS);
    assert!(more);
    assert!(start.len() <= SHOWN_CHARS + 5, "{}", start.len());
    assert!(long.starts_with(&start));
    assert_eq!(one_line_start("", 10), (String::new(), false));
}

#[test]
fn fitted_text_never_passes_its_right_edge() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let p = ui.painter();
        let font = FontId::proportional(FONT);
        let long = "1a.1.1.1.1.1.1.1.1.1.1.1".to_owned();
        let (end, cut) = fitted(p, 10.0, 20.0, 60.0, long, &font, Color32::WHITE);
        assert!(end <= 60.0 && cut, "{end}");
        let (end, cut) = fitted(p, 10.0, 20.0, 200.0, "1".into(), &font, Color32::WHITE);
        assert!(end < 30.0 && !cut);
        // No room at all: nothing painted, counted as cut.
        assert_eq!(
            fitted(p, 60.0, 20.0, 60.0, "x".into(), &font, Color32::WHITE),
            (60.0, true)
        );
    });
    out.textures_delta.clear();
}
