//! Colour tokens for the dark and light themes, and applying them to egui.

use eframe::egui::{self, Color32, Stroke, Theme, Visuals};
use serde::{Deserialize, Serialize};

/// The theme the user picked. `System` follows the OS, and is what a
/// first run starts with (ruling RR-5); saved settings keep their choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

/// Every colour the app uses. Nothing else in the app hard-codes a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    /// Whether these are dark-theme tokens.
    pub dark: bool,
    /// Window background (title bar, tabs row).
    pub bg: Color32,
    /// Side panels, status bar, popups.
    pub panel: Color32,
    pub ribbon: Color32,
    pub canvas: Color32,
    pub canvas_dot: Color32,
    pub box_fill: Color32,
    /// Main text colour, on boxes and in the chrome.
    pub box_text: Color32,
    pub claim_border: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    /// Text on a control filled with the accent (a dialog's default button).
    pub on_accent: Color32,
    pub reason: Color32,
    pub objection: Color32,
    pub rebuttal: Color32,
    /// Cards rated nil: frame, label, premise borders and connector.
    pub nil: Color32,
    pub attachment_line: Color32,
    /// The edge of text fields, buttons, choices and toggles, and of source
    /// boxes: 3:1 on every surface.
    pub edge: Color32,
    /// Sticky-note fill and its text.
    pub note: Color32,
    pub note_text: Color32,
    /// The screen-only outline around boxes with a find hit.
    pub find_hit: Color32,
    /// The screen-only underline under misspelled words in editing fields.
    pub spell_error: Color32,
    /// The hovered window Close button, and its glyph.
    pub danger: Color32,
    pub on_danger: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

impl Tokens {
    pub const fn dark() -> Self {
        Self {
            dark: true,
            bg: hex(0x141416),
            panel: hex(0x202024),
            ribbon: hex(0x232327),
            canvas: hex(0x161618),
            canvas_dot: hex(0x2C2C32),
            box_fill: hex(0x26262B),
            box_text: hex(0xE8E8EC),
            claim_border: hex(0xC8C8D0),
            text_muted: hex(0xA8A8B2),
            accent: hex(0x8AB4FF),
            on_accent: hex(0x141416),
            reason: hex(0x4CC073),
            objection: hex(0xF07474),
            rebuttal: hex(0xE0A05A),
            nil: hex(0x8C8C96),
            attachment_line: hex(0x72727C),
            edge: hex(0x76767F),
            note: hex(0xD6C267),
            note_text: hex(0x26220F),
            find_hit: hex(0xE879F9),
            spell_error: hex(0xFF5C5C),
            danger: hex(0xC42B1C),
            on_danger: hex(0xFFFFFF),
        }
    }

    pub const fn light() -> Self {
        Self {
            dark: false,
            bg: hex(0xE9E9EE),
            panel: hex(0xF7F7F9),
            ribbon: hex(0xFFFFFF),
            canvas: hex(0xFBFBFC),
            canvas_dot: hex(0xD4D4DB),
            box_fill: hex(0xFFFFFF),
            box_text: hex(0x1C1C20),
            claim_border: hex(0x3A3A42),
            text_muted: hex(0x56565F),
            accent: hex(0x1A5CC8),
            on_accent: hex(0xFFFFFF),
            reason: hex(0x166A39),
            objection: hex(0xA82B24),
            rebuttal: hex(0x8E4B00),
            nil: hex(0x66666F),
            attachment_line: hex(0x84848E),
            edge: hex(0x7A7A84),
            note: hex(0xFFF1A6),
            note_text: hex(0x3A3412),
            find_hit: hex(0xA21CAF),
            spell_error: hex(0xD92020),
            danger: hex(0xC42B1C),
            on_danger: hex(0xFFFFFF),
        }
    }
}

/// Whether the OS's theme, as the window reports it, is dark. When the OS
/// does not say (some Linux desktops without a portal, or before the
/// window knows), dark: the app's own look.
pub fn os_dark(system: Option<Theme>) -> bool {
    system.is_none_or(|t| t == Theme::Dark)
}

/// The tokens for `choice`; `os_dark` decides for [`ThemeChoice::System`].
pub fn resolve(choice: ThemeChoice, os_dark: bool) -> Tokens {
    match choice {
        ThemeChoice::Dark => Tokens::dark(),
        ThemeChoice::Light => Tokens::light(),
        ThemeChoice::System if os_dark => Tokens::dark(),
        ThemeChoice::System => Tokens::light(),
    }
}

/// The least height of a control (buttons, toggles, choices, fields), in
/// points: easy to hit with a mouse, a pen or a finger.
pub const CONTROL_H: f32 = 24.0;

/// Make `t` the active egui theme.
pub fn apply(ctx: &egui::Context, t: &Tokens) {
    let (theme, mut v) = if t.dark {
        (Theme::Dark, Visuals::dark())
    } else {
        (Theme::Light, Visuals::light())
    };
    v.panel_fill = t.panel;
    v.window_fill = t.panel;
    v.extreme_bg_color = t.bg;
    // On light surfaces a grey field looks like a disabled one.
    v.text_edit_bg_color = (!t.dark).then_some(t.box_fill);
    v.faint_bg_color = t.ribbon;
    v.hyperlink_color = t.accent;
    v.weak_text_color = Some(t.text_muted);
    v.selection.bg_fill = t.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.widgets.noninteractive.fg_stroke.color = t.box_text;
    v.widgets.inactive.fg_stroke.color = t.box_text;
    v.widgets.hovered.fg_stroke.color = t.box_text;
    v.widgets.active.fg_stroke.color = t.box_text;
    v.widgets.noninteractive.bg_stroke.color = t.attachment_line.gamma_multiply(0.6);
    // Text fields (and framed buttons, check boxes) show their edge at
    // rest, not only while hovered or focused.
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, t.edge);
    ctx.set_visuals_of(theme, v);
    ctx.style_mut_of(theme, |s| s.spacing.interact_size.y = CONTROL_H);
    ctx.set_theme(theme);
}

#[cfg(test)]
mod tests;
