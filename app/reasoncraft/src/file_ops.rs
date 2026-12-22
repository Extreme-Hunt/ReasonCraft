//! New, Open, Save, Save As and the unsaved-changes prompts.
//!
//! File dialogs sit behind [`FileDialogs`], so tests drive every flow with
//! [`FakeDialogs`]. Failures never touch open work: a failed open changes no
//! tabs, and a failed save keeps the tab dirty and its old path.

use std::ffi::OsString;
use std::path::PathBuf;

use reasoncraft_core::Uuid;

use crate::actions::{Action, UnsavedChoice};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;

mod dialogs;
mod errors;
mod open;
mod open_job;
mod save;
mod save_job;
pub use dialogs::{FakeDialogs, FileDialogs, RfdDialogs};
pub use errors::{error_key, error_text, io_detail};
pub(crate) use errors::{explain_missing_dialog, show_error};
pub(crate) use open::{as_unsaved_copy, note_changes, place_tab, release_other_tabs};
pub use open::{open_handed_over, open_into_app, open_paths, open_recent, open_with_dialog};
pub use open_job::{OPEN_WAIT, OpenFrom, OpenJobs, poll_opens, start_open, wait_for_opens};
use save::save_and_report;
pub use save::{resolve_replace, save_active, save_tab};
pub(crate) use save_job::snapshot;
pub use save_job::{SAVE_CLOSE_WAIT, SaveJobs, poll_saves, wait_for_saves};

/// The file extension of ReasonCraft maps.
pub const EXTENSION: &str = "rcraft";

/// A dialog shown over the whole window. Tabs are named by their
/// [`DocTab::recovery_key`]: a save ending behind the dialog may close a
/// tab before them.
#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    Error {
        title: String,
        message: String,
    },
    /// Tab `tab` has unsaved changes and is about to close. `window`: the
    /// whole window is closing, so the remaining dirty tabs come next.
    /// `waiting`: the user chose Save, which happens once the tab's images
    /// are prepared (Cancel still works meanwhile).
    Unsaved {
        tab: Uuid,
        window: bool,
        waiting: bool,
    },
    /// Saving tab `tab` to `path` would replace an existing file that the
    /// save dialog never checked (`.rcraft` was appended to the chosen name),
    /// or, `original_changed`, the tab's file, changed on disk since the
    /// tab opened or saved it (or, restored, since the crashed app did).
    ConfirmReplace {
        tab: Uuid,
        path: PathBuf,
        then: AfterSave,
        original_changed: bool,
    },
    /// The window is closing, every tab is saved, being saved or discarded,
    /// and saves or exports are still running, or a file handed over by a
    /// later launch is still being read: the close goes on once they finish
    /// (or on Quit anyway).
    WorkRunning,
    /// An export to `path` would replace an existing file that the file
    /// dialog never checked (the extension was added to the chosen name).
    ConfirmExportReplace {
        path: PathBuf,
        request: crate::export::ExportRequest,
    },
    /// A crashed session left these documents behind: restore them?
    Recover(crate::recovery::Orphans),
    /// An Argdown import changed or left out these constructs.
    ImportReport(Vec<reasoncraft_core::ImportNote>),
    /// Put every setting back to its default?
    ResetSettings,
}

/// What a save was part of, so it can carry on once the file is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterSave {
    Nothing,
    /// Close the tab (the unsaved-changes prompt of a tab close).
    CloseTab,
    /// Ask about the next dirty tab (the prompt of a window close).
    ContinueWindowClose,
}

/// How a save ended, short of an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// The save dialog was cancelled; nothing was written.
    Cancelled,
    /// Nothing was written yet: `.rcraft` was appended to the chosen name
    /// and that file exists, so the user must confirm replacing it.
    NeedsReplaceConfirm(PathBuf),
    /// Nothing was written yet: the tab's file changed on disk since the
    /// tab opened or saved it, so the user must confirm replacing it.
    OriginalChanged(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOp {
    Open,
    Save,
}

/// `path` with `.rcraft` appended unless it already ends in it (any case).
pub fn with_rcraft_extension(path: PathBuf) -> PathBuf {
    with_extension(path, EXTENSION)
}

/// `path` with `.ext` appended unless it already ends in it (any case).
pub fn with_extension(path: PathBuf, ext: &str) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        return path;
    }
    let mut name = OsString::from(path.as_os_str());
    name.push(".");
    name.push(ext);
    PathBuf::from(name)
}

/// Where the tab `key` names is now, if it is still open.
pub(crate) fn tab_index(app: &ReasonCraftApp, key: Uuid) -> Option<usize> {
    app.tabs.iter().position(|t| t.recovery_key == key)
}

/// Close the tab `key` names, asking first if it has unsaved changes (or
/// an image still being prepared). Saves being written finish first; one
/// may close another tab, so the tab is looked for after them, and one
/// that failed shows its error, which the close then waits behind.
pub fn request_close_tab(app: &mut ReasonCraftApp, key: Uuid) {
    wait_for_saves(app);
    save_job::after_dialogs(app, key, AfterSave::CloseTab);
}

/// Close tab `i`, asking first if it has unsaved changes.
fn ask_or_close(app: &mut ReasonCraftApp, i: usize) {
    let tab = &mut app.tabs[i];
    tab.commit_session();
    if tab.has_unsaved_work() {
        app.modal = Some(Modal::Unsaved {
            tab: tab.recovery_key,
            window: false,
            waiting: false,
        });
    } else {
        remove_tab(app, i);
    }
}

/// Remove tab `i` without asking. The window always keeps one tab.
pub fn remove_tab(app: &mut ReasonCraftApp, i: usize) {
    if i >= app.tabs.len() {
        return;
    }
    let tab = app.tabs.remove(i);
    crate::recovery::forget(app, &tab);
    if app.tabs.is_empty() {
        app.tabs.push(DocTab::new());
    }
    if app.active > i || app.active >= app.tabs.len() {
        app.active = app.active.saturating_sub(1);
    }
}

/// Close the window, asking about each dirty tab in order first (saves
/// being written finish first). The link editor and the export dialog
/// close first: they act on the active tab, and asking may turn to
/// another one. A close already under way goes on as it is.
pub fn request_close_window(app: &mut ReasonCraftApp) {
    if window_closing(app) {
        return;
    }
    save_job::wait_for_window_close(app);
    app.link_edit = None;
    app.export_dialog = None;
    for tab in &mut app.tabs {
        tab.commit_session();
        tab.discarded_revision = None;
    }
    // The window keeps one tab; asking starts from it (behind a save's
    // error, if one shows).
    let first = app.tabs[0].recovery_key;
    save_job::after_dialogs(app, first, AfterSave::ContinueWindowClose);
}

/// Whether the window is closing: the close was asked for and waits for a
/// drawn frame or a dialog, a prompt of it is open, it is waiting for
/// work in the background, or it was let go.
pub fn window_closing(app: &ReasonCraftApp) -> bool {
    let prompt = matches!(
        app.modal,
        Some(
            Modal::Unsaved { window: true, .. }
                | Modal::WorkRunning
                | Modal::ConfirmReplace {
                    then: AfterSave::ContinueWindowClose,
                    ..
                }
        )
    );
    let asked_for = app.pending.contains(&Action::CloseWindow);
    prompt || asked_for || app.close_confirmed() || app.saves.window_close_queued()
}

/// Ask about the first tab with unsaved work; with none left, close, after
/// waiting in a dialog for the running saves and exports (closing would
/// stop them half-way) and for files handed over that are being read
/// (nobody would know that they did not open). An error not shown yet
/// stops the close: it shows once no dialog is open. Every tab is looked at each time, as one that
/// was clean may have been edited meanwhile. Skipped are a tab whose work
/// this close discarded, while it is unchanged, and one that is being
/// written as it is: the close waits for that and looks again.
fn ask_next(app: &mut ReasonCraftApp) {
    let to_ask = |t: &DocTab| {
        let written = app.saves.writing(t) && t.pending_images.is_empty();
        t.has_unsaved_work() && !written && t.discarded_revision != Some(t.revision())
    };
    if app.saves.failed() {
        app.close_needs_user();
    } else if let Some(i) = app.tabs.iter().position(to_ask) {
        app.active = i;
        app.modal = Some(Modal::Unsaved {
            tab: app.tabs[i].recovery_key,
            window: true,
            waiting: false,
        });
        app.close_needs_user();
    } else if work_running(app) {
        app.modal = Some(Modal::WorkRunning);
    } else if app.export.waiting_errors.is_empty() {
        crate::actions::let_go(app);
    } else {
        app.close_needs_user();
    }
}

/// Whether a window close has to wait for work in the background.
fn work_running(app: &ReasonCraftApp) -> bool {
    app.export.busy() || !app.saves.settled() || app.opens.reading_handed_over()
}

/// A window close waiting for saves, exports and files being read goes on
/// once all ended. Run after picking up any of them.
pub(crate) fn go_on_when_done(app: &mut ReasonCraftApp) {
    if app.modal == Some(Modal::WorkRunning) && !work_running(app) {
        app.modal = None;
        ask_next(app);
    }
}

/// The answer to the unsaved-changes prompt.
pub fn resolve_unsaved(app: &mut ReasonCraftApp, choice: UnsavedChoice) {
    let Some(Modal::Unsaved { tab, window, .. }) = app.modal.take() else {
        return;
    };
    let Some(i) = tab_index(app, tab) else {
        return;
    };
    match choice {
        UnsavedChoice::Cancel => {}
        UnsavedChoice::Discard if window => {
            let tab = &mut app.tabs[i];
            tab.discarded_revision = Some(tab.revision());
            ask_next(app);
        }
        UnsavedChoice::Discard => remove_tab(app, i),
        // The close goes on once the file is written (after a replace prompt,
        // once it is answered); a failed or cancelled save ends the close
        // (a failure shows its error).
        UnsavedChoice::Save => {
            let then = if window {
                AfterSave::ContinueWindowClose
            } else {
                AfterSave::CloseTab
            };
            save_and_report(app, i, false, then);
        }
    }
}

#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod disk_tests;
#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod save_job_tests;
#[cfg(test)]
mod tests;
