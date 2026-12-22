use eframe::egui;
use reasoncraft_core::BoxKind;

use crate::canvas::measure::{galley, wrapped_rows};
use crate::fonts::{definitions, testing::scripts};

/// The rows of `text` in a box, with the test font, and what egui's glyphs
/// alone would say.
fn rows(text: &str, width: f32) -> (Vec<String>, Vec<String>) {
    let ctx = egui::Context::default();
    ctx.set_fonts(definitions(&[scripts()]));
    let mut out = None;
    let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        let laid_out = galley(ui.ctx(), text, width, &BoxKind::Premise);
        let drawn = laid_out.rows.iter().map(|r| r.text()).collect();
        out = Some((
            wrapped_rows(ui.ctx(), text, width, &BoxKind::Premise),
            drawn,
        ));
    });
    frame.textures_delta.clear();
    out.unwrap()
}

#[test]
fn a_right_to_left_row_keeps_the_order_it_was_typed_in() {
    let (rows, drawn) = rows("שלום עולם", 400.0);
    assert_eq!(rows, ["שלום עולם"]);
    assert_ne!(drawn, rows, "egui gives the letters as drawn");
}

#[test]
fn marks_stay_with_their_letter() {
    for text in ["कि की कि", "กีก่กิก", "กีกีกี"] {
        let (rows, drawn) = rows(text, 400.0);
        assert_eq!(rows, [text]);
        assert_ne!(drawn, rows, "{text}: egui doubles letters");
    }
}

/// Wrapped rows hold the whole text once, also where a row ends inside a
/// word, and as many rows as were measured.
#[test]
fn no_character_is_lost_or_doubled_by_wrapping() {
    let texts = [
        "שלום עולם זה טקסט ארוך יותר משורה אחת בתיבה",
        "שלוםעולםזהטקסטארוךיותרמשורהאחתבתיבה",
        "กีก่กิกกีก่กิกกีก่กิกกีก่กิกกีก่กิกกีก่กิก",
        "कि की कि क कि की कि क कि की कि क",
        "Dit is 中文字 en dat 日本語漢 en nog een שלום erbij",
        "中文字日本語漢人東京大学生活的是不在有我中文字",
        "one\n\nשלום\nकि\n",
    ];
    for text in texts {
        let (rows, drawn) = rows(text, 90.0);
        assert_eq!(rows.len(), drawn.len(), "{text}");
        assert!(rows.len() > 1, "{text}");
        let bare = |s: &str| s.replace([' ', '\n'], "");
        assert_eq!(bare(&rows.concat()), bare(text));
        assert!(!rows.iter().any(|r| r.starts_with('\u{0E48}')), "{rows:?}");
    }
}

/// Rows end where egui ends them when letters and glyphs match up.
#[test]
fn rows_end_where_they_were_measured() {
    let (rows, _) = rows("שלום עולם שלום עולם", 45.0);
    assert_eq!(rows, ["שלום", "עולם", "שלום", "עולם"]);
    let (thai, drawn) = self::rows("กีก่กิกกีก่กิกกีก่กิก", 45.0);
    for (row, glyphs) in thai.iter().zip(drawn) {
        assert_eq!(row.chars().count(), glyphs.chars().count(), "{thai:?}");
    }
}
