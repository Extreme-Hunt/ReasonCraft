use super::*;

fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Text needs 4.5:1 (WCAG AA); role colours are mostly borders and
/// connectors, so they need the 3:1 for non-text UI.
#[test]
fn contrast_of_all_text_tokens_aa() {
    for t in [Tokens::dark(), Tokens::light()] {
        for bg in [t.bg, t.panel, t.ribbon, t.box_fill, t.canvas] {
            let text = [t.box_text, t.text_muted, t.accent].map(|c| (c, 4.5));
            let roles = [t.reason, t.objection, t.rebuttal].map(|c| (c, 3.0));
            for (fg, min) in text.into_iter().chain(roles) {
                let c = contrast(fg, bg);
                assert!(c >= min, "{fg:?} on {bg:?}: {c:.2} (dark = {})", t.dark);
            }
        }
    }
    for t in [Tokens::dark(), Tokens::light()] {
        assert!(
            contrast(t.note_text, t.note) >= 4.5,
            "note (dark = {})",
            t.dark
        );
    }
    // The find-hit outline must stand out on the canvas.
    for t in [Tokens::dark(), Tokens::light()] {
        let c = contrast(t.find_hit, t.canvas);
        assert!(c >= 4.5, "find_hit: {c:.2} (dark = {})", t.dark);
    }
    // Spelling underlines must stand out under field text.
    for t in [Tokens::dark(), Tokens::light()] {
        for bg in [t.panel, t.box_fill, t.canvas] {
            let c = contrast(t.spell_error, bg);
            assert!(c >= 3.0, "spell_error: {c:.2} (dark = {})", t.dark);
        }
    }
    // Close glyphs: on the tabs (also hovered), the panels, and the
    // window's Close button, hovered on its danger fill.
    for t in [Tokens::dark(), Tokens::light()] {
        // A hovered close button on a hovered tab is hovered twice.
        let hover = |s| crate::shell::hover_fill(&t, s);
        let surfaces = [t.bg, t.ribbon, t.panel].map(|s| [s, hover(s), hover(hover(s))]);
        for bg in surfaces.into_iter().flatten() {
            let c = contrast(t.box_text, bg);
            assert!(
                c >= 4.5,
                "close glyph on {bg:?}: {c:.2} (dark = {})",
                t.dark
            );
        }
        let c = contrast(t.on_danger, t.danger);
        assert!(
            c >= 4.5,
            "close glyph on danger: {c:.2} (dark = {})",
            t.dark
        );
    }
    // Light-theme role colours are also used for label text.
    let t = Tokens::light();
    for fg in [t.reason, t.objection, t.rebuttal] {
        assert!(contrast(fg, t.box_fill) >= 4.5, "{fg:?}");
    }
}

/// `fg` at `alpha` over `bg`, blended in gamma space as egui does.
fn over(bg: Color32, fg: Color32, alpha: f32) -> Color32 {
    let mix = |b: u8, f: u8| (f32::from(b) * (1.0 - alpha) + f32::from(f) * alpha).round() as u8;
    Color32::from_rgb(
        mix(bg.r(), fg.r()),
        mix(bg.g(), fg.g()),
        mix(bg.b(), fg.b()),
    )
}

/// The rating label is text in the card colour on the card's own tint:
/// the strongest tint (strong cards) still leaves 4.5:1.
#[test]
fn label_contrast_on_tinted_frames() {
    use crate::scene::rating::{FRAME_ALPHA, STRONG_ALPHA};
    for t in [Tokens::dark(), Tokens::light()] {
        let labels = [
            (t.reason, STRONG_ALPHA),
            (t.objection, STRONG_ALPHA),
            (t.rebuttal, STRONG_ALPHA),
            // Nil cards are tinted less; FRAME_ALPHA covers shading off.
            (t.nil, FRAME_ALPHA),
        ];
        for (fg, alpha) in labels {
            let bg = over(t.canvas, fg, alpha);
            let c = contrast(fg, bg);
            assert!(c >= 4.5, "{fg:?} on its tint: {c:.2} (dark = {})", t.dark);
        }
        for bg in [t.bg, t.panel, t.ribbon, t.box_fill, t.canvas] {
            assert!(
                contrast(t.nil, bg) >= 3.0,
                "nil on {bg:?} (dark = {})",
                t.dark
            );
        }
    }
}

/// Non-text contrast (WCAG 1.4.11, 3:1): the edges of text fields and
/// source boxes and the attachment lines on every surface; muted text
/// on a highlighted row (Search commands) still 4.5:1.
#[test]
fn edges_lines_and_highlighted_rows_contrast() {
    for t in [Tokens::dark(), Tokens::light()] {
        for bg in [t.bg, t.panel, t.ribbon, t.box_fill, t.canvas] {
            for (name, fg) in [("edge", t.edge), ("attachment_line", t.attachment_line)] {
                let c = contrast(fg, bg);
                assert!(c >= 3.0, "{name} on {bg:?}: {c:.2} (dark = {})", t.dark);
            }
        }
        for surface in [t.panel, t.ribbon, t.bg] {
            let row = crate::shell::selected_fill(&t, surface);
            let c = contrast(t.text_muted, row);
            assert!(
                c >= 4.5,
                "muted on a highlighted row: {c:.2} (dark = {})",
                t.dark
            );
        }
    }
}

/// What is drawn on a selected choice or toggle (also in menus and on the
/// ribbon) and on a dialog's default button, at rest and hovered: text
/// 4.5:1, and the accent edge that marks "on" 3:1 on both sides.
#[test]
fn selected_and_primary_controls_contrast() {
    use crate::shell::controls::{primary_hover, primary_pressed};
    for t in [Tokens::dark(), Tokens::light()] {
        for surface in [t.panel, t.ribbon, t.bg] {
            let on = crate::shell::selected_fill(&t, surface);
            let at = format!("on {surface:?} (dark = {})", t.dark);
            let c = contrast(t.box_text, on);
            assert!(c >= 4.5, "selected text {at}: {c:.2}");
            for side in [on, surface] {
                let c = contrast(t.accent, side);
                assert!(c >= 3.0, "selected edge {at}: {c:.2}");
            }
        }
        for fill in [t.accent, primary_hover(&t), primary_pressed(&t)] {
            let c = contrast(t.on_accent, fill);
            assert!(c >= 4.5, "primary button: {c:.2} (dark = {})", t.dark);
            let c = contrast(fill, t.panel);
            assert!(c >= 3.0, "primary edge: {c:.2} (dark = {})", t.dark);
        }
    }
}

/// Text fields: what is typed and the hint on the field, the field white
/// in the light theme, and its edge.
#[test]
fn text_fields_read_as_fields() {
    for t in [Tokens::dark(), Tokens::light()] {
        let ctx = egui::Context::default();
        apply(&ctx, &t);
        let field = ctx.global_style().visuals.text_edit_bg_color();
        if !t.dark {
            assert_eq!(field, Color32::from_rgb(255, 255, 255));
        }
        for text in [t.box_text, t.text_muted] {
            let c = contrast(text, field);
            assert!(c >= 4.5, "{text:?} in a field: {c:.2} (dark = {})", t.dark);
        }
        let c = contrast(t.edge, field);
        assert!(c >= 3.0, "field edge: {c:.2} (dark = {})", t.dark);
    }
}

/// Text fields show their edge at rest: egui draws an inactive text
/// field's frame with `widgets.inactive.bg_stroke`.
#[test]
fn text_fields_have_an_edge_at_rest() {
    for t in [Tokens::dark(), Tokens::light()] {
        let ctx = egui::Context::default();
        apply(&ctx, &t);
        let stroke = ctx.global_style().visuals.widgets.inactive.bg_stroke;
        assert_eq!(stroke.color, t.edge);
        assert!(stroke.width >= 1.0);
    }
}

#[test]
fn resolve_follows_os_only_for_system() {
    assert!(resolve(ThemeChoice::System, true).dark);
    assert!(!resolve(ThemeChoice::System, false).dark);
    assert!(resolve(ThemeChoice::Dark, false).dark);
    assert!(!resolve(ThemeChoice::Light, true).dark);
}

/// An OS that does not say (some Linux desktops) gets the dark theme.
#[test]
fn an_unknown_os_theme_counts_as_dark() {
    assert!(os_dark(None));
    assert!(os_dark(Some(Theme::Dark)));
    assert!(!os_dark(Some(Theme::Light)));
    assert_eq!(ThemeChoice::default(), ThemeChoice::System);
}
