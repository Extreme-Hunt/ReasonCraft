//! Exports of text in scripts egui's fonts lack, with a test font for them.

use eframe::egui::{self, Align, Color32, Pos2, Rect, vec2};
use resvg::usvg;

use super::fonts::Run;
use super::text_face::{FaceMetrics, TEXT_FACE};
use super::*;
use crate::fonts::{definitions, testing::scripts};
use crate::scene::{Scene, Shape};
use crate::theme::Tokens;
use reasoncraft_core::Assets;

const FAMILY: &str = "ReasonCraft Test Scripts";

fn fonts() -> ExportFonts {
    ExportFonts::new(&[scripts()])
}

/// A scene of one row, at the origin.
fn scene(row: &str, align: Align, bold: bool) -> Scene {
    Scene {
        shapes: vec![Shape::Text {
            origin: Pos2::ZERO,
            rows: vec![row.to_owned()],
            size: 13.0,
            bold,
            color: Color32::BLACK,
            align,
            line_height: 15.0,
        }],
        bounds: Rect::from_min_size(Pos2::new(-200.0, 0.0), vec2(400.0, 20.0)),
    }
}

fn svg(row: &str, opts: SvgOptions, fonts: &ExportFonts) -> String {
    scene_to_svg(
        &scene(row, Align::Center, false),
        &Assets::default(),
        &opts,
        fonts,
    )
    .unwrap()
}

fn live() -> SvgOptions {
    SvgOptions {
        text_as_paths: false,
        ..SvgOptions::new(&Tokens::light())
    }
}

/// The row `text` as the window lays it out at 100 %: for each glyph with a
/// width, where it starts.
fn in_window(text: &str) -> (Vec<f32>, f32) {
    let ctx = egui::Context::default();
    ctx.set_fonts(definitions(&[scripts()]));
    let mut out = None;
    let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        let font = egui::FontId::proportional(13.0);
        let text = text.to_owned();
        let g = ui
            .ctx()
            .fonts_mut(|f| f.layout_no_wrap(text, font, Color32::BLACK));
        let glyphs = g.rows[0].glyphs.iter().filter(|g| g.advance_width > 0.0);
        out = Some((glyphs.map(|g| g.pos.x).collect(), g.size().x));
    });
    frame.textures_delta.clear();
    out.unwrap()
}

/// Where usvg puts each glyph of `svg`, from left to right.
fn in_export(svg: &str, fonts: &ExportFonts) -> Vec<(f32, f32)> {
    fn texts(group: &usvg::Group, out: &mut Vec<(f32, f32)>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(g) => texts(g, out),
                usvg::Node::Text(t) => {
                    let glyphs = t.layouted().iter().flat_map(|s| &s.positioned_glyphs);
                    out.extend(glyphs.map(|g| {
                        let at = g.outline_transform();
                        (at.tx, at.ty)
                    }));
                }
                _ => {}
            }
        }
    }
    let tree = usvg::Tree::from_str(svg, &fonts.usvg_options()).unwrap();
    let mut out = Vec::new();
    texts(tree.root(), &mut out);
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Every glyph is where the window has it: the same font for the same
/// letters, in the same order, on the same line.
#[test]
fn an_export_places_glyphs_as_the_window_does() {
    for row in [
        "a中文b",
        "שלום עולם",
        "x กกข y",
        "กีก่กิก",
        "किकीक कीकिक",
        "日本語 → 한국어",
        "plain",
    ] {
        let fonts = fonts();
        let (window, width) = in_window(row);
        let export = in_export(&svg(row, live(), &fonts), &fonts);
        // Rows are centred on 0. Marks have a glyph but no width.
        let x: Vec<f32> = export.iter().map(|(x, _)| x + width / 2.0).collect();
        for wx in &window {
            let there = x.iter().any(|x| (x - wx).abs() < 1.0);
            assert!(there, "{row}: {wx} in {x:?}");
        }
        assert!(x.len() >= window.len(), "{row}");
        assert!(x.iter().all(|x| *x < width), "{row}: {x:?} in {width}");
        let line = TEXT_FACE.baseline(13.0);
        let on_line = |(_, y): &&(f32, f32)| (*y - line).abs() < 0.01;
        assert!(
            export.iter().filter(on_line).count() >= window.len(),
            "{row}"
        );
    }
}

/// A letter with a mark of its own width, or tied to the next by a virama,
/// is a run of its own; one without is not.
#[test]
fn letters_of_several_glyphs_are_placed_one_by_one() {
    let texts = |row: &str| -> Vec<String> {
        let runs = fonts().runs(row, 13.0).unwrap();
        runs.into_iter().map(|r| r.text).collect()
    };
    assert_eq!(texts("ककिकक"), ["क", "कि", "कक"]);
    assert_eq!(texts("कक्तिक"), ["क", "क्ति", "क"]);
    assert_eq!(texts("שָׁלוֹם"), ["שָׁלוֹם"], "right-to-left letters may join");
}

#[test]
fn a_row_is_cut_where_its_font_changes() {
    let runs = fonts().runs("a中文b กี", 13.0).unwrap();
    let texts: Vec<&str> = runs.iter().map(|r: &Run| r.text.as_str()).collect();
    assert_eq!(texts, ["a", "中文", "b ", "กี"]);
    assert!(runs[1].family.starts_with(&format!("'{FAMILY}', ")));
    assert_eq!(runs[0].family, fonts().text_family());
    for pair in runs.windows(2) {
        assert_eq!(pair[0].x + pair[0].width, pair[1].x);
    }
    let bundled = ExportFonts::bundled();
    assert!(fonts().runs("Één café", 13.0).is_none(), "one font");
    assert!(bundled.runs("中", 13.0).is_none(), "no font has it");
}

/// Live text names the fallback font, then the text font, so a viewer with
/// other fonts still shows something.
#[test]
fn live_svg_text_names_the_fallback_font() {
    let out = svg("a中b", live(), &fonts());
    let named =
        format!("font-family=\"&apos;{FAMILY}&apos;, &apos;Ubuntu&apos;, sans-serif\">中</tspan>");
    assert!(out.contains(&named), "{out}");
    let before = svg("plain", live(), &fonts());
    assert_eq!(before, svg("plain", live(), &ExportFonts::bundled()));
}

/// Each form draws the letters, and draws them differently without the font.
#[test]
fn every_picture_draws_the_letters() {
    let assets = Assets::default();
    let tokens = Tokens::light();
    for bold in [false, true] {
        let map = scene("中文 שלום", Align::Center, bold);
        let png = |fonts: &ExportFonts| {
            scene_to_png(&map, &assets, &tokens, &PngOptions::default(), fonts).unwrap()
        };
        assert_ne!(png(&fonts()), png(&ExportFonts::bundled()));
        let outlined = SvgOptions::new(&tokens);
        let svg = scene_to_svg(&map, &assets, &outlined, &fonts()).unwrap();
        assert!(!svg.contains("<text") && svg.contains("<path"));
        let setup = PageSetup::default();
        let pdf = scene_to_pdf(&map, &assets, &tokens, &setup, &fonts()).unwrap();
        let name = b"ReasonCraftTestScripts-Regular";
        assert!(pdf.windows(name.len()).any(|w| w == name), "embedded");
    }
}

/// Letters of any font stand on the line of the text font: egui centres each
/// font by its own height, which differs a lot between fonts.
#[test]
fn fonts_share_one_baseline() {
    let font = scripts();
    let own = FaceMetrics::of(&font.data).unwrap();
    let ctx = egui::Context::default();
    ctx.set_fonts(definitions(std::slice::from_ref(&font)));
    let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        for size in [9.0, 13.0, 20.0, 48.0] {
            let id = egui::FontId::proportional(size);
            let g =
                (ui.ctx()).fonts_mut(|f| f.layout_no_wrap("a中".to_owned(), id, Color32::BLACK));
            let y: Vec<f32> = g.rows[0].glyphs.iter().map(|g| g.pos.y).collect();
            let lowered = y[1] + font.data.tweak.y_offset_factor * size;
            assert!((lowered - y[0]).abs() <= 1.0, "{size}: {y:?} {lowered}");
        }
    });
    frame.textures_delta.clear();
    assert!(own.lowering() != 0.0, "the test font's metrics differ");
}

/// egui does not order words from right to left: letters within a word
/// are, the words of a line are not. The help says so.
#[test]
fn words_of_right_to_left_text_stand_from_left_to_right() {
    let ctx = egui::Context::default();
    ctx.set_fonts(definitions(&[scripts()]));
    let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        let id = egui::FontId::proportional(13.0);
        let text = "שלום עולם".to_owned();
        let g = ui
            .ctx()
            .fonts_mut(|f| f.layout_no_wrap(text, id, Color32::BLACK));
        let x = |c| g.rows[0].glyphs.iter().find(|g| g.chr == c).unwrap().pos.x;
        assert!(x('ש') < x('ע'), "the first word is on the left");
        assert!(x('ש') > x('ו'), "a word reads from the right");
    });
    frame.textures_delta.clear();
}

/// Text exports drew before the computer's fonts were used: arrows and signs
/// that only egui's other font has.
#[test]
fn signs_of_the_bundled_fonts_are_exported() {
    let bundled = ExportFonts::bundled();
    for row in ["a → b", "∀x"] {
        let runs = bundled.runs(row, 13.0).expect("another font");
        assert!(
            runs.iter().any(|r| r.family.starts_with("'Hack', ")),
            "{row}"
        );
        assert_eq!(
            empty_boxes(&svg(row, live(), &bundled), &bundled),
            0,
            "{row}"
        );
    }
}

/// A letter is drawn in a font that has its marks too. A mark no font has is
/// left out, as egui does, instead of drawn as an empty box.
#[test]
fn marks_on_letters_are_drawn_or_left_out() {
    let bundled = ExportFonts::bundled();
    let row = "сто\u{301}ит за\u{301}мок";
    let runs = bundled.runs(row, 13.0).expect("a font with the accent");
    let texts: Vec<&str> = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["ст", "о\u{301}", "ит з", "а\u{301}", "мок"]);
    assert!(runs[1].family.starts_with("'Hack', "));
    for pair in runs.windows(2) {
        assert_eq!(pair[0].x + pair[0].width, pair[1].x);
    }
    // No bundled font has the macron.
    let runs = bundled.runs("x\u{304} is", 13.0).expect("changed");
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "x is");
    // Nor does a font help that would put it beside the letter.
    assert_eq!(fonts().runs("x\u{304} is", 13.0), Some(runs));
    for row in [row, "x\u{304} is", "e\u{301}e\u{308}", "ก\u{302}"] {
        let drawn = svg(row, live(), &fonts());
        assert_eq!(empty_boxes(&drawn, &fonts()), 0, "{row}");
    }
    // Letters that have a form with the accent stay in the text font.
    assert!(bundled.runs("cafe\u{301}", 13.0).is_none());
}

/// How many characters `svg` draws as the glyph for a missing one.
fn empty_boxes(svg: &str, fonts: &ExportFonts) -> usize {
    fn count(group: &usvg::Group) -> usize {
        let of = |node: &usvg::Node| match node {
            usvg::Node::Group(g) => count(g),
            usvg::Node::Text(t) => {
                let glyphs = t.layouted().iter().flat_map(|s| &s.positioned_glyphs);
                glyphs.filter(|g| g.id.0 == 0).count()
            }
            _ => 0,
        };
        group.children().iter().map(of).sum()
    }
    count(
        usvg::Tree::from_str(svg, &fonts.usvg_options())
            .unwrap()
            .root(),
    )
}
