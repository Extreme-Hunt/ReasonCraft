//! The offer, on start, to restore documents a crashed session left behind.

use super::restore;
use crate::app::ReasonCraftApp;
use crate::file_ops::Modal;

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
        // The locks go once the copies were read.
        RecoveryChoice::RestoreAll => return restore::start(app, docs),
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
