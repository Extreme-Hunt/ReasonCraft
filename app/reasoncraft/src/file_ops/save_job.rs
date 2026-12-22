//! Saves run on a worker thread, like autosave, so a slow disk (a network
//! or synced folder) never freezes the window. They run one after another,
//! so two saves of one file never interleave. The frame loop picks up each
//! result ([`poll_saves`]): the tab takes the path and counts as saved,
//! unless it changed while the file was written, and what the save was
//! part of (a tab or window close) carries on once no dialog is open.
//! Tabs are named by their [`DocTab::recovery_key`] throughout: a close
//! that a save carries on may remove a tab before the others.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use reasoncraft_core::file::{self, FileError};
use reasoncraft_core::{Package, Uuid};

use super::{AfterSave, FileOp, ask_next, ask_or_close, show_error, tab_index};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;
use crate::jobs::{Hold, Job, JobState, Queue};

/// What a save may replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overwrite {
    /// Whatever is there: a new file, or one the user chose to replace.
    Any,
    /// The tab's own file, only while it still has this modification time
    /// (the one the tab opened or last saved), or is gone: else someone
    /// else changed it since, and the user is asked first. The worker
    /// looks, as a slow disk (a network share) must not freeze the window.
    IfUnchanged(Option<SystemTime>),
}

/// How a write ended, short of an error.
#[derive(Debug)]
pub(super) enum Written {
    /// The file was written: its modification time and its resolved path,
    /// when they can be read.
    Saved {
        mtime: Option<SystemTime>,
        resolved: Option<PathBuf>,
    },
    /// Nothing was written: the file changed on disk (see [`Overwrite`]).
    ChangedOnDisk,
}

type WriteResult = Result<Written, FileError>;

struct Running {
    /// The tab's [`DocTab::recovery_key`]: tabs may close or move meanwhile.
    tab: Uuid,
    path: PathBuf,
    /// The tab's revision when it was snapshotted.
    revision: u64,
    then: AfterSave,
    job: Job<WriteResult>,
}

/// What a finished save leaves to do once no dialog is open: carry on
/// with what it was part of, or say why it failed.
enum Next {
    Then(Uuid, AfterSave),
    Failed(PathBuf, FileError, AfterSave),
    /// The tab's file changed on disk: ask before replacing it.
    Changed(Uuid, PathBuf, AfterSave),
}

/// How long a close waits on the UI thread for the saves being written
/// (they are usually done). A save still running after that goes on in
/// the background, and its tab is asked about as unsaved meanwhile.
pub const SAVE_CLOSE_WAIT: Duration = Duration::from_secs(30);

/// The saves being written, for all tabs.
#[derive(Default)]
pub struct SaveJobs {
    running: Vec<Running>,
    queue: Queue,
    /// Finished saves whose follow-up waits for the open dialog to close.
    next: VecDeque<Next>,
    /// The window closes once every save ended and left nothing to do
    /// (then its tabs are looked at again).
    pub(super) close_waits: bool,
    /// Hold each save back until released, before it writes (tests only).
    pub hold: Option<Hold>,
}

impl SaveJobs {
    /// Whether a save is still being written.
    pub fn busy(&self) -> bool {
        !self.running.is_empty()
    }

    /// Whether no save is being written and none left anything to do.
    pub(crate) fn settled(&self) -> bool {
        self.running.is_empty() && self.next.is_empty()
    }

    /// Whether a save failed and its error has not shown yet.
    pub(super) fn failed(&self) -> bool {
        self.next.iter().any(|n| matches!(n, Next::Failed(..)))
    }

    /// End the window close that waits for saves or that one carries on;
    /// the saves themselves go on. Returns whether there was one.
    pub(super) fn stop_window_close(&mut self) -> bool {
        let was_closing = self.part_of_window_close();
        self.close_waits = false;
        let closes = |then: &AfterSave| *then == AfterSave::ContinueWindowClose;
        (self.next).retain(|n| !matches!(n, Next::Then(_, then) if closes(then)));
        let running = self.running.iter_mut().map(|r| &mut r.then);
        let changed = self.next.iter_mut().filter_map(|n| match n {
            Next::Changed(_, _, then) => Some(then),
            _ => None,
        });
        for then in running.chain(changed).filter(|then| closes(then)) {
            *then = AfterSave::Nothing;
        }
        was_closing
    }

    /// Whether the window close waits for the saves, or one being written,
    /// or what one left to do, carries it on.
    pub(super) fn part_of_window_close(&self) -> bool {
        let closes = |then: &AfterSave| *then == AfterSave::ContinueWindowClose;
        self.close_waits
            || self.running.iter().any(|r| closes(&r.then))
            || self.next.iter().any(|n| match n {
                Next::Then(_, then) | Next::Changed(_, _, then) => closes(then),
                Next::Failed(..) => false,
            })
    }

    /// Where the last save of `tab` that is still being written goes: a
    /// Save meanwhile writes there too, not to the tab's old file.
    pub fn pending_path(&self, tab: &DocTab) -> Option<&Path> {
        (self.running.iter().rev())
            .find(|r| r.tab == tab.recovery_key)
            .map(|r| r.path.as_path())
    }

    /// Start writing `tab` as it is now to `path`, replacing what
    /// `overwrite` allows; `then` carries on once it is written.
    pub(super) fn start(
        &mut self,
        tab: &DocTab,
        path: PathBuf,
        overwrite: Overwrite,
        then: AfterSave,
    ) {
        let pkg = snapshot(tab);
        let to = path.clone();
        let job = (self.queue).push(self.hold.clone(), move || write(&pkg, &to, overwrite));
        self.running.push(Running {
            tab: tab.recovery_key,
            path,
            revision: tab.revision(),
            then,
            job,
        });
    }

    /// The saves that ended since the last call, in the order started. A
    /// worker that died reads as an I/O error.
    fn finished(&mut self) -> Vec<(Running, WriteResult)> {
        let mut done = Vec::new();
        let mut still = Vec::new();
        for r in std::mem::take(&mut self.running) {
            let result = match r.job.poll() {
                JobState::Running => {
                    still.push(r);
                    continue;
                }
                JobState::Done(result) => result,
                JobState::Lost => Err(std::io::Error::other("the save stopped").into()),
            };
            done.push((r, result));
        }
        self.running = still;
        done
    }
}

/// What a save of `tab` writes. Only the assets the document refers to are
/// written; the tab keeps the rest, so a redo after the save still finds
/// its image. The bytes are shared, so nothing large is copied.
pub(super) fn snapshot(tab: &DocTab) -> Package {
    Package {
        doc: tab.doc.clone(),
        assets: tab.assets.clone(),
        other_entries: tab.other_entries.clone(),
        cut_on_open: false,
        parked_on_open: false,
        repaired: false,
        generator: None,
    }
}

/// Write `pkg` to `path`, unless `overwrite` forbids it (on the worker).
pub(super) fn write(pkg: &Package, path: &Path, overwrite: Overwrite) -> WriteResult {
    if let Overwrite::IfUnchanged(known) = overwrite
        && path.exists()
        && crate::recovery::file_mtime(path) != known
    {
        return Ok(Written::ChangedOnDisk);
    }
    file::save_package(pkg, path)?;
    Ok(Written::Saved {
        mtime: crate::recovery::file_mtime(path),
        resolved: path.canonicalize().ok(),
    })
}

/// `tab`, snapshotted at `revision`, was written to `path`: it takes the
/// path, and counts as saved unless it changed since (then it stays
/// unsaved until saved again, even undone back to what was written).
pub(super) fn mark_written(
    tab: &mut DocTab,
    path: PathBuf,
    revision: u64,
    mtime: Option<SystemTime>,
    resolved: Option<PathBuf>,
) {
    if tab.revision() == revision {
        tab.history.mark_saved();
    } else {
        tab.history.saved_marker = None;
    }
    tab.disk_mtime = mtime;
    tab.path = Some(path);
    tab.resolved_path = resolved;
    tab.recovered_from = None;
}

/// Picks up the saves that ended: marks their tabs saved, then carries on
/// with what each was part of, or shows why it failed (which ends a close
/// it was part of). While a dialog is open (a message, the export dialog
/// or the link editor), that waits: the dialog acts on a tab, and a new
/// message must not replace it. Run once per frame.
pub fn poll_saves(app: &mut ReasonCraftApp) {
    for (r, result) in app.saves.finished() {
        let Some(i) = tab_index(app, r.tab) else {
            continue;
        };
        match result {
            Ok(Written::Saved { mtime, resolved }) => {
                mark_written(&mut app.tabs[i], r.path, r.revision, mtime, resolved);
                super::save::note_saved(app, i);
                super::release_other_tabs(app, r.tab);
                if r.then != AfterSave::Nothing {
                    app.saves.next.push_back(Next::Then(r.tab, r.then));
                }
            }
            Ok(Written::ChangedOnDisk) => {
                (app.saves.next).push_back(Next::Changed(r.tab, r.path, r.then));
            }
            Err(err) => (app.saves.next).push_back(Next::Failed(r.path, err, r.then)),
        }
    }
    while !app.dialog_open()
        && let Some(next) = app.saves.next.pop_front()
    {
        match next {
            Next::Then(tab, then) => after_save(app, tab, then),
            Next::Failed(path, err, then) => {
                let stopped = app.saves.stop_window_close();
                show_error(app, FileOp::Save, &path, &err);
                if stopped || then == AfterSave::ContinueWindowClose {
                    app.close_needs_user();
                }
            }
            Next::Changed(tab, path, then) => {
                if let Some(i) = tab_index(app, tab) {
                    super::save::ask_replace(app, i, path, then, true);
                    if super::window_closing(app) {
                        app.close_needs_user();
                    }
                }
            }
        }
    }
    if app.saves.close_waits && app.saves.settled() && !app.dialog_open() {
        app.saves.close_waits = false;
        ask_next(app);
    }
}

/// Carry on with `then` for tab `tab` once no dialog is open, after what
/// the saves that ended left to do: a close asked for while a save's
/// error shows waits behind it.
pub(super) fn after_dialogs(app: &mut ReasonCraftApp, tab: Uuid, then: AfterSave) {
    app.saves.next.push_back(Next::Then(tab, then));
    poll_saves(app);
}

/// Carry on with what tab `tab`'s save was part of. A tab changed while
/// it was being written still has unsaved work: its close asks again.
fn after_save(app: &mut ReasonCraftApp, tab: Uuid, then: AfterSave) {
    let Some(i) = tab_index(app, tab) else {
        return;
    };
    match then {
        AfterSave::Nothing => {}
        AfterSave::CloseTab => ask_or_close(app, i),
        AfterSave::ContinueWindowClose => ask_next(app),
    }
}

/// Waits for every running save (at most [`SAVE_CLOSE_WAIT`]) and applies
/// the results: before a close (so a tab being saved is not asked about),
/// and for tests and scripted runs, which have no frame loop.
pub fn wait_for_saves(app: &mut ReasonCraftApp) {
    let start = Instant::now();
    while app.saves.busy() {
        poll_saves(app);
        if !app.saves.busy() || start.elapsed() > SAVE_CLOSE_WAIT {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
