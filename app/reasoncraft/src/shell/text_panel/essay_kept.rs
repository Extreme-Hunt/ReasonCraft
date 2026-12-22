//! Below the essay: texts that are kept but not part of it right now, of
//! parked items and of items that were deleted.

use eframe::egui::{Frame, Margin, RichText, Stroke, Ui};
use reasoncraft_core::Item;

use super::essay::{Ctx, heading, one_line};
use super::essay_slot::{self, Statement};
use crate::a11y::labelled;
use crate::actions::Action;
use crate::i18n::{FluentArgs, t, t_args};
use crate::theme::Tokens;

/// A note in a frame, like a snippet card.
fn note_frame(ui: &mut Ui, tk: &Tokens, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(tk.box_fill)
        .stroke(Stroke::new(1.0, tk.attachment_line.gamma_multiply(0.5)))
        .corner_radius(6.0)
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
    ui.add_space(6.0);
}

/// A list heading with an explanation under it.
pub(super) fn list_heading(ui: &mut Ui, tk: &Tokens, key: &str) {
    ui.add_space(14.0);
    heading(ui, &t(key), 0, tk.box_text, tk);
    ui.label(RichText::new(t(&format!("{key}.hint"))).color(tk.text_muted));
    ui.add_space(4.0);
}

/// The paragraph of a parked item, or of one no longer in an argument:
/// read-only, with Copy. It counts again when the item returns.
pub(super) fn inactive(
    ui: &mut Ui,
    cx: &Ctx,
    item: Item,
    label: &str,
    text: &str,
    out: &mut Vec<Action>,
) {
    note_frame(ui, cx.tk, |ui| {
        let s = Statement {
            item,
            caption: String::new(),
            text: label,
            depth: 0,
            bar: None,
            source: None,
            mark: None,
            selected: cx.selection == Some(item),
            part: None,
        };
        essay_slot::statement(ui, &s, cx.tk, out);
        ui.label(text);
        // Named as the statement above it reads, "(empty)" for none.
        let shown = Some(one_line(label))
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| t("outline.empty"));
        let copy = ui.button(t("essay.copy"));
        if labelled(copy, named("essay.copy_name", &shown)).clicked() {
            ui.ctx().copy_text(text.to_owned());
        }
    });
}

/// `key` with `name` as its `$name`.
fn named(key: &str, name: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("name", name);
    t_args(key, &args)
}

/// The `i`th note whose item was deleted, with Copy and Remove. A note
/// without a label is called by its number, and so is one whose label
/// another note has too.
pub(super) fn unplaced(
    ui: &mut Ui,
    cx: &Ctx,
    i: usize,
    label: &str,
    text: &str,
    out: &mut Vec<Action>,
) {
    let mut args = FluentArgs::new();
    args.set("n", i + 1);
    let shared = cx
        .doc
        .essay
        .unplaced
        .iter()
        .filter(|u| u.label == label)
        .count()
        > 1;
    let label = if label.trim().is_empty() {
        t_args("essay.unplaced_note", &args)
    } else if shared {
        args.set("label", label);
        t_args("essay.unplaced_numbered", &args)
    } else {
        label.to_owned()
    };
    note_frame(ui, cx.tk, |ui| {
        ui.label(RichText::new(&label).strong().color(cx.tk.text_muted));
        ui.label(text);
        ui.horizontal(|ui| {
            let copy = ui.button(t("essay.copy"));
            if labelled(copy, named("essay.copy_name", &label)).clicked() {
                ui.ctx().copy_text(text.to_owned());
            }
            let remove = ui.button(t("essay.remove"));
            if labelled(remove, named("essay.remove_name", &label)).clicked() {
                out.push(Action::RemoveUnplaced(i));
            }
        });
    });
}
