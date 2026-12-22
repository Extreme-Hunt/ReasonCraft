//! The personal dictionary on the settings page: its words in alphabetical
//! order, each with a Remove button. It may hold thousands of words, so
//! only the rows near the view are laid out, with those around the
//! keyboard focus: Tab and Shift+Tab go on to the next row, and the list
//! scrolls along.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use eframe::egui::{
    self, Align, Id, Label, Layout, Rect, Response, RichText, ScrollArea, UiBuilder,
};

use crate::a11y::{labelled, live_region};
use crate::actions::{Action, Spelling};
use crate::app::ReasonCraftApp;
use crate::i18n::{FluentArgs, t, t_args};
use crate::shell::controls::single_line;
use crate::theme::Tokens;
use reasoncraft_spell::lookup_form;

/// The height of a row and the widest a row gets, in points.
const ROW_H: f32 = 28.0;
const MAX_WIDTH: f32 = 400.0;
/// How many rows show at once; with more words there is a field to find one.
const SHOWN: usize = 8;

/// What the list remembers from frame to frame (in egui memory).
#[derive(Clone, Default)]
struct State {
    /// The words listed and what they were worked out from.
    listed: Arc<Vec<String>>,
    listed_for: u64,
    /// The row that has the keyboard focus.
    focused: Option<usize>,
    /// Give the focus to this row: the one that had it was removed.
    focus_next: Option<usize>,
}

/// `words` that hold `find`, in alphabetical order, both ignoring case.
fn listed(words: &[String], find: &str) -> Vec<String> {
    let find = lookup_form(find.trim()).to_lowercase();
    let mut out: Vec<(String, &String)> = (words.iter())
        .map(|w| (lookup_form(w).to_lowercase(), w))
        .filter(|(form, _)| form.contains(&find))
        .collect();
    out.sort();
    out.into_iter().map(|(_, w)| w.clone()).collect()
}

/// The section. `before` is the control above it, which gets the keyboard
/// focus when the last word goes.
pub(super) fn section(ui: &mut egui::Ui, app: &mut ReasonCraftApp, tk: &Tokens, before: &Response) {
    ui.label(RichText::new(t("settings.dictionary")).color(tk.box_text));
    ui.label(RichText::new(t("settings.dictionary.hint")).color(tk.text_muted));
    let id = Id::unique("settings_dictionary");
    let find_id = Id::unique("settings_dictionary_find");
    let mut state: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut find: String = ui.data(|d| d.get_temp(find_id)).unwrap_or_default();
    let words = &app.settings.spell_words;
    let count = words.len();

    live_region(ui, "settings_dictionary_count", |ui| {
        let text = if count == 0 {
            t("settings.dictionary.empty")
        } else {
            let mut args = FluentArgs::new();
            args.set("count", count);
            t_args("settings.dictionary.count", &args)
        };
        ui.label(RichText::new(text).color(tk.text_muted));
    });
    let mut above = before.clone();
    let in_use = !find.is_empty() || ui.memory(|m| m.has_focus(find_id));
    if count > SHOWN || in_use {
        let label = t("settings.dictionary.find");
        let field = single_line(&mut find)
            .id(find_id)
            .hint_text(&label)
            .desired_width(ui.available_width().min(MAX_WIDTH));
        above = labelled_field(ui.add(field), &label);
    }

    let mut hasher = DefaultHasher::new();
    (words, &find).hash(&mut hasher);
    let listed_for = hasher.finish();
    if state.listed_for != listed_for {
        state.listed = Arc::new(listed(words, &find));
        state.listed_for = listed_for;
    }
    let rows = state.listed.clone();
    if rows.is_empty() {
        if count > 0 {
            ui.label(RichText::new(t("settings.dictionary.none")).color(tk.text_muted));
        }
        if state.focus_next.take().is_some() {
            above.request_focus();
        }
        state.focused = None;
    } else if let Some(word) = list(ui, &rows, &mut state, tk) {
        app.push(Action::Spelling(Spelling::RemoveWord(word)));
    }
    ui.data_mut(|d| {
        d.insert_temp(id, state);
        d.insert_temp(find_id, find);
    });
}

/// A text field announced by `label`.
fn labelled_field(field: Response, label: &str) -> Response {
    field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
    field
}

/// The rows. Returns the word whose Remove was pressed.
fn list(ui: &mut egui::Ui, rows: &[String], state: &mut State, tk: &Tokens) -> Option<String> {
    let mut removed = None;
    let next = (state.focus_next.take()).map(|i| i.min(rows.len() - 1));
    let kept = next.or(state.focused);
    let mut focused = None;
    let rows_id = Id::unique("settings_dictionary_row");
    ScrollArea::vertical()
        .id_salt("settings_dictionary_rows")
        .max_height(ROW_H * SHOWN as f32)
        // The page scrolls: what is left of the window is no limit.
        .min_scrolled_height(ROW_H * SHOWN as f32)
        .max_width(MAX_WIDTH)
        .show_viewport(ui, |ui, view| {
            ui.set_height(ROW_H * rows.len() as f32);
            let area = ui.max_rect();
            for (i, word) in rows.iter().enumerate() {
                let top = ROW_H * i as f32;
                let near = top + ROW_H >= view.top() - ROW_H && top <= view.bottom() + ROW_H;
                if !near && kept.is_none_or(|k| k.abs_diff(i) > 1) {
                    continue;
                }
                let min = egui::pos2(area.left(), area.top() + top);
                // Room for the scroll bar floating over the rows.
                let size = egui::vec2(area.width() - super::SCROLL_BAR_ROOM, ROW_H);
                let place = UiBuilder::new()
                    // The same for a row whichever rows are laid out, so the
                    // focus stays on it.
                    .scope_id(rows_id.with(i))
                    .max_rect(Rect::from_min_size(min, size))
                    .layout(Layout::right_to_left(Align::Center));
                let button = ui.scope_builder(place, |ui| row(ui, word, tk)).inner;
                if next == Some(i) {
                    button.request_focus();
                }
                if button.has_focus() {
                    focused = Some(i);
                    if state.focused != Some(i) || next.is_some() {
                        button.scroll_to_me(None);
                    }
                }
                if button.clicked() {
                    removed = Some(word.clone());
                    // The word after it moves to this row.
                    state.focus_next = button.has_focus().then_some(i);
                }
            }
        });
    state.focused = focused;
    removed
}

/// One word and its Remove button, which names the word.
fn row(ui: &mut egui::Ui, word: &str, tk: &Tokens) -> Response {
    let mut args = FluentArgs::new();
    args.set("word", word);
    let button = ui.button(t("settings.dictionary.remove"));
    let button = labelled(button, t_args("settings.dictionary.remove_name", &args));
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add(Label::new(RichText::new(word).color(tk.box_text)).truncate());
    });
    button
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_in_alphabetical_order_and_found_ignoring_case() {
        let words = ["Zebra", "appel", "cafe\u{301}", "Banaan"].map(str::to_owned);
        assert_eq!(
            listed(&words, ""),
            ["appel", "Banaan", "cafe\u{301}", "Zebra"]
        );
        assert_eq!(listed(&words, " AN"), ["Banaan"]);
        assert_eq!(listed(&words, "CAFÉ"), ["cafe\u{301}"]);
        assert!(listed(&words, "x").is_empty());
    }
}
