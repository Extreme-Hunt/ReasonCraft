//! Restoring what a crashed session left behind. A worker reads the copies
//! and resolves the paths of their files, as either may be on a disk that
//! is slow or does not answer; the frame loop lands them all in tabs once
//! they are read and no dialog is open. Until then the copies and their
//! sessions' locks stay, so a quit or a crash meanwhile loses nothing.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reasoncraft_core::Package;
use reasoncraft_core::file::{self, FileError};

use super::store::fault;
use super::{Orphans, RecoveredDoc, session};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;
use crate::file_ops::{self, FileOp};
use crate::jobs::{self, Job, JobState};

/// A copy as read, with the resolved path of the file it is of.
type ReadCopy = Result<(Package, Option<PathBuf>), FileError>;

/// The copies being restored.
pub(crate) struct Restoring {
    docs: Orphans,
    job: Job<Vec<ReadCopy>>,
    /// The copies of `docs`, in order, once the job is done.
    read: Option<Vec<ReadCopy>>,
}

impl Restoring {
    /// Whether the copies are still being read.
    pub(crate) fn busy(&self) -> bool {
        self.read.is_none()
    }
}

/// Start restoring `docs` (see [`poll`]).
pub(super) fn start(app: &mut ReasonCraftApp, docs: Orphans) {
    let copies = docs.to_vec();
    let job = Job::spawn(None, move || {
        // A copy that makes the reader panic does not take the others with it.
        let read = |doc| jobs::catch(|| read(doc)).unwrap_or_else(|_| Err(fault().into()));
        copies.iter().map(read).collect()
    });
    app.restoring = Some(Restoring {
        docs,
        job,
        read: None,
    });
}

/// Read `doc`'s copy (on the worker).
fn read(doc: &RecoveredDoc) -> ReadCopy {
    let pkg = file::open_package(&doc.package)?;
    let resolved = original(doc).and_then(|p| p.canonicalize().ok());
    Ok((pkg, resolved))
}

/// The file `doc` is of. A relative path (from an older build) is dropped:
/// it named a folder that is not known any more.
fn original(doc: &RecoveredDoc) -> Option<&Path> {
    doc.meta.original.as_deref().filter(|p| p.is_absolute())
}

/// Land the copies in tabs once they were read; then the crashed sessions'
/// locks go. Run once per frame. Not after the recovery session ended: the
/// app is closing, and the next start offers them again.
pub(super) fn poll(app: &mut ReasonCraftApp) {
    let Some(restoring) = &mut app.restoring else {
        return;
    };
    if restoring.read.is_none() {
        restoring.read = match restoring.job.poll() {
            JobState::Running => return,
            JobState::Done(copies) => Some(copies),
            JobState::Lost => {
                let lost = restoring.docs.iter().map(|_| Err(fault().into()));
                Some(lost.collect())
            }
        };
    }
    if app.dialog_open() || app.recovery.is_none() {
        return;
    }
    let Some(Restoring { docs, read, .. }) = app.restoring.take() else {
        return;
    };
    let mut first_error = None;
    for (doc, copy) in docs.iter().zip(read.unwrap_or_default()) {
        match copy {
            Ok((pkg, resolved)) => land(app, doc, pkg, resolved),
            Err(err) => {
                first_error.get_or_insert((doc, err));
            }
        }
    }
    // A copy that cannot be read is kept; the next start offers it
    // again. The message names the document, not the copy's file.
    if let Some((doc, err)) = first_error {
        file_ops::show_error(app, FileOp::Open, Path::new(&doc.meta.title), &err);
    }
    if let Some(store) = &app.recovery {
        store.release(docs);
    }
}

/// Show `doc`'s copy `pkg` in a tab: unsaved, under its original path,
/// marked as recovered. It is autosaved under this session at once; the
/// orphaned copy is deleted only once that write succeeded. A copy that
/// lost something or was repaired is untitled.
fn land(app: &mut ReasonCraftApp, doc: &RecoveredDoc, pkg: Package, resolved: Option<PathBuf>) {
    if let Some(note) = file_ops::open_note(&pkg) {
        crate::shell::statusbar::add_note(app, note);
    }
    let changed = pkg.cut_on_open || pkg.repaired;
    let mut tab = DocTab::from_package(pkg);
    tab.path = original(doc).map(Path::to_path_buf);
    if tab.path.is_some() {
        tab.disk_mtime = doc.meta.original_mtime;
        tab.resolved_path = resolved;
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
}

/// Waits until the copies being restored were read (at most
/// [`file_ops::OPEN_WAIT`]) and lands them: for tests and scripted runs,
/// which have no frame loop.
pub fn wait_for_restore(app: &mut ReasonCraftApp) {
    let start = Instant::now();
    loop {
        poll(app);
        let busy = app.restoring.as_ref().is_some_and(Restoring::busy);
        if !busy || start.elapsed() > file_ops::OPEN_WAIT {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
