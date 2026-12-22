//! How choices, toggles and dialog buttons look: an edge on every one, the
//! accent on what is on, and one row of buttons under every dialog.

use eframe::egui::{
    self, Align, Button, Color32, DragValue, IntoAtoms, Layout, Response, Role, Stroke, StrokeKind,
    Style, TextBuffer, TextEdit, Ui, WidgetInfo,
};
use std::sync::Arc;

use super::selected_fill_of;
use crate::theme::Tokens;

/// Run `add` with the style `change` makes of `ui`'s own.
fn restyled<R>(ui: &mut Ui, change: impl FnOnce(&mut Style), add: impl FnOnce(&mut Ui) -> R) -> R {
    let own = Arc::clone(ui.style());
    change(ui.style_mut());
    let out = add(ui);
    ui.set_style(own);
    out
}

/// Draw a button that is `on` or not with `add`: on, it has the accent's
/// tint and edge behind text in the usual colour; off, whatever the style
/// gives a button (no edge in a menu).
pub(crate) fn with_on_look<R>(ui: &mut Ui, on: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !on {
        return add(ui);
    }
    let change = |s: &mut Style| {
        let v = &mut s.visuals;
        let accent = v.hyperlink_color;
        v.selection.bg_fill = selected_fill_of(accent, v.panel_fill);
        v.selection.stroke = v.widgets.inactive.fg_stroke;
        let w = &mut v.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.bg_stroke = Stroke::new(1.5, accent);
        }
    };
    restyled(ui, change, add)
}

/// A choice or a toggle showing `atoms`: always with an edge, and filled
/// only while it is `on`, so it reads as a switch and not as a command.
/// Announced as a toggle; see [`crate::a11y::choice`] for one of several.
pub fn option<'a>(ui: &mut Ui, on: bool, atoms: impl IntoAtoms<'a>) -> Response {
    let button = Button::new(atoms).selected(on);
    let clear = |s: &mut Style| {
        s.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    };
    restyled(ui, clear, |ui| with_on_look(ui, on, |ui| ui.add(button)))
}

/// A one-line field for `text`: as high as a button, so its text goes in
/// the middle of that.
pub fn single_line(text: &mut dyn TextBuffer) -> TextEdit<'_> {
    TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER)
}

/// `field` drawn as a text field: it holds a value and is no command.
pub fn number_field(ui: &mut Ui, field: DragValue<'_>) -> Response {
    let look = |s: &mut Style| {
        let fill = s.visuals.text_edit_bg_color();
        let w = &mut s.visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.weak_bg_fill = fill;
        }
    };
    restyled(ui, look, |ui| ui.add(field))
}

/// The fill of a [`DialogButton::primary`] under the pointer.
pub(crate) fn primary_hover(tk: &Tokens) -> Color32 {
    tk.accent.lerp_to_gamma(tk.box_text, 0.15)
}

/// Its fill while it is pressed.
pub(crate) fn primary_pressed(tk: &Tokens) -> Color32 {
    tk.accent.lerp_to_gamma(tk.box_text, 0.35)
}

/// A button under a dialog.
pub struct DialogButton {
    pub text: String,
    /// The name screen readers say, where it differs from `text`.
    pub name: Option<String>,
    pub enabled: bool,
    /// The answer Enter gives: filled with the accent. At most one.
    pub primary: bool,
}

impl DialogButton {
    pub fn new(text: String) -> Self {
        Self {
            text,
            name: None,
            enabled: true,
            primary: false,
        }
    }

    pub fn named(mut self, name: String) -> Self {
        self.name = Some(name);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }
}

/// The row of buttons that ends a dialog, at its right edge, in the order
/// given: what confirms first, Cancel last. Built from left to right, so
/// Tab goes the way the eye reads. Returns their responses in that order.
pub fn dialog_buttons(ui: &mut Ui, tk: &Tokens, buttons: Vec<DialogButton>) -> Vec<Response> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = |b: &DialogButton| {
        let galley = (ui.painter()).layout_no_wrap(b.text.clone(), font.clone(), tk.box_text);
        galley.size().x
    };
    let pad = 2.0 * ui.spacing().button_padding.x;
    let gaps = ui.spacing().item_spacing.x * buttons.len().saturating_sub(1) as f32;
    let width = buttons.iter().map(|b| text(b) + pad).sum::<f32>() + gaps;
    let room = ui.available_width();
    // One row high, whatever was above it the frame before.
    let row = egui::vec2(room, ui.spacing().interact_size.y);
    let shown = ui.allocate_ui_with_layout(
        row,
        Layout::left_to_right(Align::Center).with_main_wrap(width > room),
        |ui| {
            // Set first: a space gets no gap after it.
            ui.add_space((room - width).max(0.0).floor());
            buttons
                .into_iter()
                .map(|b| dialog_button(ui, tk, b))
                .collect()
        },
    );
    shown.inner
}

fn dialog_button(ui: &mut Ui, tk: &Tokens, button: DialogButton) -> Response {
    // egui has one look for pressed and focused, and the default button has
    // the focus as a dialog opens: its fill is chosen here instead.
    let fill = match ui.ctx().read_response(ui.next_auto_id()) {
        Some(r) if r.is_pointer_button_down_on() => primary_pressed(tk),
        Some(r) if r.hovered() => primary_hover(tk),
        _ => tk.accent,
    };
    let look = |s: &mut Style| {
        if !button.primary {
            return;
        }
        let w = &mut s.visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, fill);
            state.fg_stroke.color = tk.on_accent;
        }
    };
    let resp = restyled(ui, look, |ui| {
        ui.add_enabled(button.enabled, Button::new(button.text))
    });
    if button.primary && resp.has_focus() {
        // The app's focus outline is the accent too (see
        // `a11y::paint_focus_ring`): a second line shows it here.
        let line = Stroke::new(1.5, tk.on_accent);
        (ui.painter()).rect_stroke(resp.rect.shrink(2.0), 3.0, line, StrokeKind::Inside);
    }
    if let Some(name) = button.name {
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, button.enabled, &name));
    }
    resp
}
