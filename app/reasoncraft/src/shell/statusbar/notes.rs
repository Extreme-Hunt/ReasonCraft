//! Status notes. A passing note (an image that was discarded, text that
//! was cut) shows in the bar for [`NOTE_SECS`] or until the next action.
//! A lasting note is about the safety of the user's work: autosave that
//! does not run, a map cut on open, settings that could not be read. It
//! has a row of its own above the bar until the user dismisses it.

use std::sync::Arc;

use eframe::egui::{
    self, Align, FontId, Galley, Id, Label, Layout, ScrollArea, UiBuilder, accesskit, vec2,
};

use crate::app::ReasonCraftApp;
use crate::i18n::{FluentArgs, t_args};
use crate::shell::icon_button;
use crate::shell::icons::Icon;
use crate::theme::{CONTROL_H, Tokens};

/// A note that stays until it is dismissed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastingNote {
    /// What it is about (autosave, a file): a new note about the same
    /// thing takes its place.
    about: String,
    pub text: String,
}

/// Show `text`, about `about`, until the user dismisses it (`notes` are
/// the app's [`ReasonCraftApp::lasting_notes`]). It takes the
/// place of an earlier note about the same thing; others stay.
pub(crate) fn add_lasting_note(
    notes: &mut Vec<LastingNote>,
    about: impl Into<String>,
    text: String,
) {
    let about = about.into();
    match notes.iter_mut().find(|n| n.about == about) {
        Some(note) => note.text = text,
        None => notes.push(LastingNote { about, text }),
    }
}

/// Take away the lasting note about `about`, if it shows: it is no longer
/// true.
pub(crate) fn remove_lasting_note(notes: &mut Vec<LastingNote>, about: &str) {
    notes.retain(|n| n.about != about);
}

/// Show `note` in the status bar after the note already showing, if any
/// (so none is wiped by the next); a note showing already stays once.
pub(crate) fn add_note(app: &mut ReasonCraftApp, note: String) {
    app.status_note = Some(match app.status_note.take() {
        Some(existing) if existing.contains(&note) => existing,
        Some(existing) => format!("{existing} {note}"),
        None => note,
    });
}

/// How long a status note or export notice stays, in seconds.
pub const NOTE_SECS: f64 = 6.0;

/// Clears the status note and the export notice once they have shown for
/// [`NOTE_SECS`]; a new note starts the time again.
pub(crate) fn expire_notes(ctx: &egui::Context, app: &mut ReasonCraftApp) {
    if app.status_note.is_none() && app.export.notice.is_none() {
        app.notes_shown = None;
        return;
    }
    let now = ctx.input(|i| i.time);
    let current = (app.status_note.clone(), app.export.notice.clone());
    let since = match &app.notes_shown {
        Some((since, note, notice)) if (note, notice) == (&current.0, &current.1) => *since,
        _ => {
            app.notes_shown = Some((now, current.0, current.1));
            now
        }
    };
    let left = NOTE_SECS - (now - since);
    if left <= 0.0 {
        app.status_note = None;
        app.export.notice = None;
        app.notes_shown = None;
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
}

/// The most of the window's height the lasting notes take; more scroll.
const MAX_SHARE: f32 = 0.15;
const DISMISS: f32 = CONTROL_H;
const GAP: f32 = 8.0;
/// Room for a scroll bar floating over the rows.
const SCROLL_BAR: f32 = 10.0;

/// The lasting notes laid out for this frame, one row each.
pub(super) struct Rows {
    galleys: Vec<Arc<Galley>>,
    max_height: f32,
}

impl Rows {
    /// Lay the notes out, wrapped to rows `width` wide.
    pub(super) fn new(ui: &egui::Ui, app: &ReasonCraftApp, width: f32) -> Self {
        let wrap = (width - DISMISS - GAP - SCROLL_BAR).max(80.0);
        let (font, colour) = (FontId::proportional(12.0), app.tokens.box_text);
        let galley = |n: &LastingNote| {
            ui.painter()
                .layout(n.text.clone(), font.clone(), colour, wrap)
        };
        Self {
            galleys: app.lasting_notes.iter().map(galley).collect(),
            max_height: ui.ctx().content_rect().height() * MAX_SHARE,
        }
    }

    fn row_height(galley: &Galley) -> f32 {
        (galley.size().y + 4.0).max(DISMISS)
    }

    /// The height the notes take above the bar.
    pub(super) fn height(&self) -> f32 {
        let all: f32 = self.galleys.iter().map(|g| Self::row_height(g)).sum();
        all.min(self.max_height)
    }

    /// Show the notes, each with a button that dismisses it. The keyboard
    /// focus goes on to the note that takes a dismissed one's place; true
    /// when none is left and the bar should take it.
    pub(super) fn show(self, ui: &mut egui::Ui, app: &mut ReasonCraftApp, tk: &Tokens) -> bool {
        let focus_id = Id::unique("status_notes_focus");
        let row_id = Id::unique("status_note_row");
        let focus = ui.data_mut(|d| d.remove_temp::<usize>(focus_id));
        let height = self.height();
        let mut dismissed = None;
        // Always there, so a note that appears is read out.
        crate::a11y::live_region(ui, "status_notes", |ui| {
            if self.galleys.is_empty() {
                return;
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let list = ScrollArea::vertical()
                .id_salt("status_notes")
                .max_height(height)
                .min_scrolled_height(height);
            list.show(ui, |ui| {
                for (i, (galley, note)) in self.galleys.iter().zip(&app.lasting_notes).enumerate() {
                    let size = vec2(ui.available_width() - SCROLL_BAR, Self::row_height(galley));
                    let place = UiBuilder::new()
                        .scope_id(row_id.with(i))
                        .max_rect(egui::Rect::from_min_size(ui.cursor().min, size))
                        .layout(Layout::left_to_right(Align::Center));
                    let button = ui.scope_builder(place, |ui| {
                        ui.set_min_size(size);
                        row(ui, galley, &note.text, tk)
                    });
                    let button = button.inner;
                    if focus.is_some_and(|f| f.min(self.galleys.len() - 1) == i) {
                        button.request_focus();
                    }
                    if button.gained_focus() {
                        button.scroll_to_me(None);
                    }
                    if button.clicked() {
                        dismissed = Some((i, button.has_focus()));
                    }
                }
            });
        });
        if let Some((i, focused)) = dismissed {
            app.lasting_notes.remove(i);
            if focused {
                ui.data_mut(|d| d.insert_temp(focus_id, i));
            }
            ui.ctx().request_repaint();
        }
        focus.is_some() && self.galleys.is_empty()
    }
}

/// One note and the button that dismisses it.
fn row(ui: &mut egui::Ui, galley: &Arc<Galley>, text: &str, tk: &Tokens) -> egui::Response {
    let mut args = FluentArgs::new();
    args.set("note", text);
    let name = t_args("status.dismiss_note", &args);
    ui.add(Label::new(galley.clone())).on_hover_text(text);
    let button = ui
        .with_layout(Layout::right_to_left(Align::Center), |ui| {
            icon_button(ui, Icon::Close, &name, DISMISS, true, tk, tk.panel)
        })
        .inner;
    // Only the note is read out as it appears, not its button.
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_live(accesskit::Live::Off);
    });
    button
}
