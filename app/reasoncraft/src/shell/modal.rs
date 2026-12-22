//! The window-wide modal: a file error, "save changes before closing?",
//! "replace the existing file?" (for a save or an export) or "restore the
//! documents a crash left behind?", the report of an Argdown import, or
//! "put every setting back to its default?".

use eframe::egui;

use crate::actions::{Action, UnsavedChoice};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;
use crate::file_ops::Modal;
use crate::i18n::{FluentArgs, t, t_args};
use crate::recovery::{RecoveredDoc, RecoveryChoice};
use crate::shell::controls::{DialogButton, dialog_buttons};

/// A modal button: visible text key, accessible name key, action.
type Button = (&'static str, &'static str, Action);

/// The most and the least height of a dialog's message; more scrolls.
const MAX_MESSAGE: f32 = 320.0;
const MIN_MESSAGE: f32 = 40.0;

/// The height of a dialog without its heading and message: margins, the
/// line that says what it waits for, and the buttons.
const AROUND_MESSAGE: f32 = 130.0;

/// Draw the open modal, if any, and queue the user's answer.
pub fn show(ctx: &egui::Context, app: &mut ReasonCraftApp) {
    let Some(modal) = app.modal.clone() else {
        return;
    };
    let tk = app.tokens;
    let (heading, body) = texts(app, &modal);
    let (buttons, dismiss, default) = buttons(&modal);
    let id = egui::Id::unique("file_modal");
    let opened = crate::a11y::dialog_opened(ctx, id, &identity(&modal, &heading));
    // Enter with no button focused (say after a click on the text) takes
    // the default answer; with a button focused, egui presses that one.
    let enter = ctx.memory(|m| m.focused().is_none())
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let frame = egui::Frame::popup(&ctx.global_style())
        .fill(tk.panel)
        .inner_margin(egui::Margin::same(20));
    let response = egui::Modal::new(id).frame(frame).show(ctx, |ui| {
        ui.set_max_width(440.0);
        crate::a11y::name_dialog(ui, &heading);
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(
            egui::RichText::new(&heading)
                .strong()
                .size(16.0)
                .color(tk.box_text),
        );
        // A long message scrolls instead of growing past the window: the
        // buttons stay in view.
        let room = ctx.content_rect().height() - ui.min_rect().height() - AROUND_MESSAGE;
        egui::ScrollArea::vertical()
            .max_height(room.clamp(MIN_MESSAGE, MAX_MESSAGE))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(body).color(tk.box_text));
            });
        // Save (or the close) goes ahead by itself once the work is done.
        let waiting = match modal {
            Modal::Unsaved { waiting: true, .. } => Some("unsaved.waiting_images"),
            Modal::WorkRunning => Some("closing.work.waiting"),
            _ => None,
        };
        if let Some(key) = waiting {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0).color(tk.accent));
                ui.label(egui::RichText::new(t(key)).color(tk.box_text));
            });
        }
        let mut answer = None;
        // The default is the one that looks it: Cancel where the other
        // answer loses something.
        let row = (buttons.iter().enumerate())
            .map(|(i, (text, name, _))| {
                // A name of its own, so it differs from the title bar's Save.
                DialogButton::new(t(text))
                    .named(t(name))
                    .primary(i == default)
            })
            .collect();
        let row = dialog_buttons(ui, &tk, row);
        for (i, (resp, (_, _, action))) in row.into_iter().zip(buttons).enumerate() {
            if i == default && opened {
                resp.request_focus();
            }
            if resp.clicked() || (i == default && enter) {
                answer = Some(action);
            }
        }
        answer
    });
    // Esc or a click outside the modal dismisses / cancels it. The
    // recovery prompt goes only by Esc or its buttons: a click that just
    // focuses the window must not put the offer off until the next start.
    let beside = response.backdrop_response.clicked();
    let keep = beside && matches!(modal, Modal::Recover(_));
    let close = response.should_close() && !keep;
    let answer = response.inner.or_else(|| close.then_some(dismiss));
    if let Some(action) = answer {
        app.push(action);
    }
}

/// What tells `modal` apart from the dialog before it: its heading, and
/// the tab it is about (two "Untitled" tabs ask in turn with one heading).
fn identity(modal: &Modal, heading: &str) -> String {
    match modal {
        Modal::Unsaved { tab, .. } | Modal::ConfirmReplace { tab, .. } => {
            format!("{heading}\n{tab}")
        }
        _ => heading.to_owned(),
    }
}

/// The heading and body text of `modal`.
fn texts(app: &ReasonCraftApp, modal: &Modal) -> (String, String) {
    match modal {
        Modal::Error { title, message } => (title.clone(), message.clone()),
        Modal::Unsaved { tab, .. } => {
            let mut args = FluentArgs::new();
            let name = (app.tabs.iter())
                .find(|t| t.recovery_key == *tab)
                .map(DocTab::name)
                .unwrap_or_default();
            args.set("name", name);
            (t_args("unsaved.title", &args), t("unsaved.message"))
        }
        Modal::WorkRunning => {
            // Quit anyway copies the maps still being saved to the
            // recovery folder; say so when it cannot. Files handed over
            // that are not open yet it leaves unopened.
            let kept = app.recovery.as_ref().is_some_and(|r| !r.failing());
            let lost = app.saves.busy() && !kept;
            let files = crate::instance::files_to_open(app);
            let working = app.saves.busy() || app.export.busy();
            let (title, message) = match (files > 0, lost) {
                (true, _) if !working => ("closing.files.title", "closing.files.message"),
                (true, true) => ("closing.work.title", "closing.work.message_files_lost"),
                (true, false) => ("closing.work.title", "closing.work.message_files"),
                (false, true) => ("closing.work.title", "closing.work.message_lost"),
                (false, false) => ("closing.work.title", "closing.work.message"),
            };
            let mut args = FluentArgs::new();
            args.set("count", files);
            (t(title), t_args(message, &args))
        }
        Modal::ConfirmReplace { path, .. } | Modal::ConfirmExportReplace { path, .. } => {
            let mut args = FluentArgs::new();
            let file = path.file_name().unwrap_or(path.as_os_str());
            args.set("file", file.to_string_lossy().into_owned());
            let message = match modal {
                Modal::ConfirmReplace {
                    original_changed: true,
                    ..
                } => "recovery.original_changed",
                _ => "replace.message",
            };
            (t_args("replace.title", &args), t(message))
        }
        Modal::Recover(docs) => (t("recovery.title"), recover_body(docs)),
        Modal::ImportReport(notes) => (
            t("argdown.report.title"),
            crate::actions::import_report_text(notes),
        ),
        Modal::ResetSettings => (t("settings.reset.title"), t("settings.reset.message")),
    }
}

/// The recovery prompt's text: one line per document with its name, file
/// and when it was autosaved.
fn recover_body(docs: &[RecoveredDoc]) -> String {
    let mut body = t("recovery.message");
    for doc in docs {
        let mut args = FluentArgs::new();
        args.set("title", doc.meta.title.clone());
        let file = match &doc.meta.original {
            Some(path) => path.display().to_string(),
            None if doc.meta_lost => t("recovery.file_unknown"),
            None => t("recovery.never_saved"),
        };
        args.set("file", file);
        let time = doc.meta.saved_at.to_zoned(jiff::tz::TimeZone::system());
        args.set("time", time.strftime("%Y-%m-%d %H:%M").to_string());
        body.push_str("\n• ");
        body.push_str(&t_args("recovery.entry", &args));
    }
    body
}

/// The buttons of `modal`, the action for Esc or a click outside it, and
/// the index of its default button, which takes the focus when it opens:
/// Save, Restore all and OK, or Cancel where the answer replaces, quits
/// or resets something.
fn buttons(modal: &Modal) -> (Vec<Button>, Action, usize) {
    let (buttons, dismiss) = buttons_and_dismiss(modal);
    let default = match modal {
        Modal::Unsaved { waiting: false, .. } | Modal::Recover(_) => 0,
        _ => buttons.len() - 1,
    };
    (buttons, dismiss, default)
}

/// The buttons of `modal` from left to right (what confirms first, Cancel
/// or Later last), and the action for Esc or a click outside it.
fn buttons_and_dismiss(modal: &Modal) -> (Vec<Button>, Action) {
    let unsaved = Action::ResolveUnsaved;
    match modal {
        Modal::Error { .. } | Modal::ImportReport(_) => (
            vec![("modal.ok", "modal.ok", Action::DismissModal)],
            Action::DismissModal,
        ),
        Modal::Unsaved { waiting, .. } => {
            let mut buttons = vec![
                (
                    "unsaved.save",
                    "unsaved.save_changes",
                    unsaved(UnsavedChoice::Save),
                ),
                (
                    "unsaved.discard",
                    "unsaved.discard",
                    unsaved(UnsavedChoice::Discard),
                ),
                (
                    "unsaved.cancel",
                    "unsaved.cancel",
                    unsaved(UnsavedChoice::Cancel),
                ),
            ];
            // While Save waits for images, it is already chosen.
            if *waiting {
                buttons.remove(0);
            }
            (buttons, unsaved(UnsavedChoice::Cancel))
        }
        Modal::ConfirmReplace { .. } => (
            vec![
                (
                    "replace.confirm",
                    "replace.confirm",
                    Action::ResolveReplace(true),
                ),
                (
                    "replace.cancel",
                    "replace.cancel",
                    Action::ResolveReplace(false),
                ),
            ],
            Action::ResolveReplace(false),
        ),
        Modal::WorkRunning => (
            vec![
                (
                    "closing.work.quit",
                    "closing.work.quit",
                    Action::ResolveClosingWork(true),
                ),
                (
                    "unsaved.cancel",
                    "unsaved.cancel",
                    Action::ResolveClosingWork(false),
                ),
            ],
            Action::ResolveClosingWork(false),
        ),
        Modal::Recover(_) => {
            let answer = Action::ResolveRecovery;
            (
                vec![
                    (
                        "recovery.restore_all",
                        "recovery.restore_all",
                        answer(RecoveryChoice::RestoreAll),
                    ),
                    (
                        "recovery.discard_all",
                        "recovery.discard_all",
                        answer(RecoveryChoice::DiscardAll),
                    ),
                    (
                        "recovery.later",
                        "recovery.later",
                        answer(RecoveryChoice::Later),
                    ),
                ],
                answer(RecoveryChoice::Later),
            )
        }
        Modal::ResetSettings => (
            vec![
                (
                    "settings.reset.confirm",
                    "settings.reset.confirm",
                    Action::ConfirmResetSettings,
                ),
                (
                    "settings.reset.cancel",
                    "settings.reset.cancel",
                    Action::DismissModal,
                ),
            ],
            Action::DismissModal,
        ),
        Modal::ConfirmExportReplace { .. } => (
            vec![
                (
                    "replace.confirm",
                    "replace.confirm",
                    Action::ResolveExportReplace(true),
                ),
                (
                    "replace.cancel",
                    "replace.cancel",
                    Action::ResolveExportReplace(false),
                ),
            ],
            Action::ResolveExportReplace(false),
        ),
    }
}
