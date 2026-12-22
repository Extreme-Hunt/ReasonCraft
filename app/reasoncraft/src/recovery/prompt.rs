//! The offer, on start, to restore documents a crashed session left behind.

use std::path::Path;

use reasoncraft_core::file::{self, FileError};

use super::{RecoveredDoc, session};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;
use crate::file_ops::{self, FileOp, Modal};

/// The answer to the recovery prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryChoice {
    /// Open every document in a tab of its own.
    RestoreAll,
    /// Delete every copy.
    DiscardAll,
    /// Keep the copies; the next start asks again.
    Later,
}

/// Show the recovery prompt when crashed sessions left documents behind
/// (their sessions stay locked until it is answered).
pub(crate) fn offer(app: &mut ReasonCraftApp) {
    let Some(store) = &app.recovery else {
        return;
    };
    let docs = store.orphaned();
    if !docs.is_empty() {
        app.modal = Some(Modal::Recover(docs));
    }
}

/// Put a showing recovery prompt aside, so another message can show first.
pub(crate) fn defer_offer(app: &mut ReasonCraftApp) {
    if let Some(Modal::Recover(docs)) = app.modal.take() {
        app.recovery_offer = Some(docs);
    }
}

/// Show the recovery prompt put aside, once the files named on the
/// command line landed and no other message is open (a command-line error
/// shows first).
pub(crate) fn resume_offer(app: &mut ReasonCraftApp) {
    if app.modal.is_none()
        && !app.opens.from_command_line()
        && let Some(docs) = app.recovery_offer.take()
    {
        app.modal = Some(Modal::Recover(docs));
    }
}

/// The answer to the recovery prompt; then the crashed sessions' locks go.
pub(crate) fn resolve(app: &mut ReasonCraftApp, choice: RecoveryChoice) {
    let Some(Modal::Recover(docs)) = app.modal.take() else {
        return;
    };
    match choice {
        RecoveryChoice::RestoreAll => {
            let mut first_error = None;
            for doc in &docs {
                if let Err(err) = restore(app, doc) {
                    first_error.get_or_insert((doc, err));
                }
            }
            // A copy that cannot be read is kept; the next start offers it
            // again. The message names the document, not the copy's file.
            if let Some((doc, err)) = first_error {
                let name = Path::new(&doc.meta.title);
                file_ops::show_error(app, FileOp::Open, name, &err);
            }
        }
        RecoveryChoice::DiscardAll => {
            if let Some(store) = &app.recovery {
                for doc in &docs {
                    store.discard(doc);
                }
            }
        }
        RecoveryChoice::Later => {}
    }
    // After the removals above: another app may offer what is left.
    if let Some(store) = &app.recovery {
        store.release(docs);
    }
}

/// Open `doc` in a tab: unsaved, under its original path, marked as
/// recovered. It is autosaved under this session at once; the orphaned
/// copy is deleted only once that write succeeded. A relative original
/// path (from an older build) is dropped: it named a folder that is not
/// known any more, so the tab is untitled; so is a copy that lost
/// something or was repaired.
fn restore(app: &mut ReasonCraftApp, doc: &RecoveredDoc) -> Result<(), FileError> {
    let pkg = file::open_package(&doc.package)?;
    if let Some(note) = file_ops::open_note(&pkg) {
        crate::shell::statusbar::add_note(app, note);
    }
    let changed = pkg.cut_on_open || pkg.repaired;
    let mut tab = DocTab::from_package(pkg);
    tab.path = doc.meta.original.clone().filter(|p| p.is_absolute());
    if tab.path.is_some() {
        tab.disk_mtime = doc.meta.original_mtime;
    }
    tab.history.saved_marker = None;
    if changed {
        file_ops::as_unsaved_copy(&mut tab);
    }
    tab.recovered_from = Some(doc.meta.clone());
    let i = file_ops::place_tab(app, tab);
    if let Some(store) = &app.recovery {
        session::autosave_tab(store, &mut app.tabs[i], Some(doc));
    }
    Ok(())
}
