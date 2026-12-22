//! Opens read their files on a worker thread, like saves, so a slow disk
//! (a network or synced folder) never freezes the window. The files are
//! read one after another, and the frame loop lands each in a tab
//! ([`poll_opens`]) in the order the opens started, and only while no
//! dialog is open: the export dialog and the link editor act on the active
//! tab, which landing a file changes, and a message must not be replaced.
//! An open of several files at once (the command line, files handed over
//! by a later launch) shows only the first that failed, once all of them
//! were read, as it did when they were read on the UI thread.

use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use reasoncraft_core::Package;
use reasoncraft_core::file::{self, FileError};

use super::open::{as_unsaved_copy, note_changes, place_tab, shows_file};
use super::{FileOp, show_error};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;
use crate::jobs::{Hold, Job, JobState, Queue};

/// Where an open came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenFrom {
    /// The Open dialog (and opens without a place of their own).
    Dialog,
    /// The recent files: one that is gone also leaves the list.
    Recent,
    /// The command line of this start: the recovery prompt waits for it.
    CommandLine,
    /// A later launch handed the file over (see [`crate::instance`]).
    HandedOver,
}

/// The read file with its resolved path and modification time, or why it
/// cannot be opened and whether it is gone.
type ReadResult = Result<(Package, Option<PathBuf>, Option<SystemTime>), (FileError, bool)>;

enum State {
    Reading(Job<ReadResult>),
    /// Boxed: a read package is far larger than a running job.
    Read(Box<ReadResult>),
}

struct Pending {
    /// The absolute path the open asked for.
    path: PathBuf,
    from: OpenFrom,
    /// The opens started together share one; only the first of their
    /// failures shows.
    batch: u64,
    state: State,
}

/// A failed open whose message waits for the rest of its batch.
struct Failure {
    path: PathBuf,
    from: OpenFrom,
    batch: u64,
    err: FileError,
}

/// How long [`wait_for_opens`] waits for the files being read.
pub const OPEN_WAIT: Duration = Duration::from_secs(30);

/// The opens whose files are being read or wait to land in a tab.
#[derive(Default)]
pub struct OpenJobs {
    pending: VecDeque<Pending>,
    failures: VecDeque<Failure>,
    queue: Queue,
    last_batch: u64,
    /// Hold each read back until released (tests only).
    pub hold: Option<Hold>,
}

impl OpenJobs {
    /// Whether a file is still being read.
    pub fn busy(&self) -> bool {
        (self.pending.iter()).any(|p| matches!(p.state, State::Reading(_)))
    }

    /// Whether a file is being read, or read and waiting to land in a tab
    /// (behind a dialog).
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether an open from the command line has not ended yet: its file
    /// has not landed, or its error has not shown. The recovery prompt
    /// waits for it.
    // Named for where the opens came from, not a conversion.
    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn from_command_line(&self) -> bool {
        let cli = |from: OpenFrom| from == OpenFrom::CommandLine;
        self.pending.iter().any(|p| cli(p.from)) || self.failures.iter().any(|f| cli(f.from))
    }

    /// How many files later launches handed over are being read or wait to
    /// land: a close must not drop them unsaid.
    pub(crate) fn handed_over(&self) -> usize {
        let handed = |p: &&Pending| p.from == OpenFrom::HandedOver;
        self.pending.iter().filter(handed).count()
    }

    /// Whether a file a later launch handed over is still being read.
    pub(crate) fn reading_handed_over(&self) -> bool {
        (self.pending.iter())
            .any(|p| p.from == OpenFrom::HandedOver && matches!(p.state, State::Reading(_)))
    }

    fn next_batch(&mut self) -> u64 {
        self.last_batch += 1;
        self.last_batch
    }

    /// Picks up the reads that ended. A worker that died reads as an I/O
    /// error.
    fn collect(&mut self) {
        for p in &mut self.pending {
            if let State::Reading(job) = &p.state {
                match job.poll() {
                    JobState::Running => {}
                    JobState::Done(result) => p.state = State::Read(Box::new(result)),
                    JobState::Lost => {
                        let err = std::io::Error::other("the open stopped").into();
                        p.state = State::Read(Box::new(Err((err, false))));
                    }
                }
            }
        }
    }

    /// The first failure whose batch was read in full, to show now.
    fn ready_failure(&mut self) -> Option<Failure> {
        let batch = self.failures.front()?.batch;
        if self.pending.iter().any(|p| p.batch == batch) {
            return None;
        }
        self.failures.pop_front()
    }

    /// The next open in start order, once its file was read.
    fn next_read(&mut self) -> Option<(PathBuf, OpenFrom, u64, ReadResult)> {
        if !matches!(self.pending.front()?.state, State::Read(_)) {
            return None;
        }
        let Pending {
            path,
            from,
            batch,
            state,
        } = self.pending.pop_front()?;
        let State::Read(result) = state else {
            return None;
        };
        Some((path, from, batch, *result))
    }
}

/// Open `path` in a tab, or show why it cannot be opened (no tab changes):
/// read on the worker, it lands in a later frame (see [`poll_opens`]).
pub fn start_open(app: &mut ReasonCraftApp, path: &Path, from: OpenFrom) {
    let batch = app.opens.next_batch();
    start_in(app, path, from, batch);
}

/// Open each of `paths` (see [`start_open`]); only the first that fails
/// shows. Returns whether any file is read.
pub(super) fn start_all(
    app: &mut ReasonCraftApp,
    paths: impl IntoIterator<Item = PathBuf>,
    from: OpenFrom,
) -> bool {
    let batch = app.opens.next_batch();
    let mut started = false;
    for path in paths {
        started |= start_in(app, &path, from, batch);
    }
    started
}

/// Start opening `path` as part of `batch`. A relative path (from the
/// command line) is made absolute first: the tab, the recent files and a
/// recovered copy must not depend on the folder the app was started in.
/// A tab showing the file under this very path is activated at once,
/// unless earlier opens or a dialog must come first; a file being read
/// already is not read twice. Returns whether an open was queued.
fn start_in(app: &mut ReasonCraftApp, path: &Path, from: OpenFrom, batch: u64) -> bool {
    let (path, state) = match std::path::absolute(path) {
        Ok(path) => {
            let open_tab = || app.tabs.iter().position(|t| t.path.as_ref() == Some(&path));
            if !app.opens.pending()
                && !app.dialog_open()
                && let Some(i) = open_tab()
            {
                app.active = i;
                let resolved = app.tabs[i].resolved_path.clone();
                note_opened(app, &path, resolved.as_deref());
                return false;
            }
            if app.opens.pending.iter().any(|p| p.path == path) {
                return false;
            }
            let to = path.clone();
            let job = (app.opens.queue).push(app.opens.hold.clone(), move || read(&to));
            (path, State::Reading(job))
        }
        Err(err) => (
            path.to_path_buf(),
            State::Read(Box::new(Err((err.into(), false)))),
        ),
    };
    app.opens.pending.push_back(Pending {
        path,
        from,
        batch,
        state,
    });
    true
}

/// Read the map at `path` (on the worker), with what its tab keeps of the
/// file; a folder is not a map. On failure, also whether the file is gone.
fn read(path: &Path) -> ReadResult {
    read_with(path, || {})
}

/// [`read`], doing `meanwhile` while the file is open (tests change it).
pub(super) fn read_with(path: &Path, meanwhile: impl FnOnce()) -> ReadResult {
    let read = || {
        if path.is_dir() {
            return Err(FileError::NotAReasonCraftFile);
        }
        let file = File::open(path)?;
        // Before the content, and of this very file: when it changes or is
        // replaced meanwhile, the next save notices.
        let mtime = file.metadata().and_then(|m| m.modified()).ok();
        meanwhile();
        let pkg = file::open_package_file(file)?;
        Ok((pkg, path.canonicalize().ok(), mtime))
    };
    read().map_err(|err| (err, matches!(path.try_exists(), Ok(false))))
}

/// The file `path` (`resolved`, when known) was opened or its tab
/// activated: it goes first in the recent files.
fn note_opened(app: &mut ReasonCraftApp, path: &Path, resolved: Option<&Path>) {
    app.settings.push_recent(path, resolved);
    crate::instance::log_opened(path);
}

/// Lands the files that were read, in the order their opens started, and
/// shows why an open failed; while a dialog is open that waits. A tab
/// showing the file (by any spelling, or a restored copy of it) is only
/// activated, so its work is never replaced. A window close waiting for a
/// read goes on first. Run once per frame.
pub fn poll_opens(app: &mut ReasonCraftApp) {
    app.opens.collect();
    super::go_on_when_done(app);
    while !app.dialog_open() {
        if let Some(f) = app.opens.ready_failure() {
            show_error(app, FileOp::Open, &f.path, &f.err);
            continue;
        }
        let Some((path, from, batch, result)) = app.opens.next_read() else {
            break;
        };
        match result {
            Ok((pkg, resolved, mtime)) => land(app, &path, pkg, resolved, mtime),
            Err((err, gone)) => {
                if from == OpenFrom::Recent && gone {
                    let same = |r: &PathBuf| std::path::absolute(r).is_ok_and(|r| r == path);
                    app.settings.recent_files.retain(|r| !same(r));
                }
                if !app.opens.failures.iter().any(|f| f.batch == batch) {
                    (app.opens.failures).push_back(Failure {
                        path,
                        from,
                        batch,
                        err,
                    });
                }
            }
        }
    }
}

/// Show the read `pkg` of `path`: activate the tab that shows the file
/// already, else load it into the active tab when that one is untouched,
/// else into a new tab.
fn land(
    app: &mut ReasonCraftApp,
    path: &Path,
    pkg: Package,
    resolved: Option<PathBuf>,
    mtime: Option<SystemTime>,
) {
    let open_tab = (app.tabs.iter()).position(|tab| shows_file(tab, path, resolved.as_deref()));
    if let Some(i) = open_tab {
        app.active = i;
    } else {
        let name = path.file_name().unwrap_or(path.as_os_str());
        note_changes(app, &pkg, &path.to_string_lossy(), &name.to_string_lossy());
        let changed = pkg.cut_on_open || pkg.repaired;
        let mut tab = DocTab::from_package(pkg);
        if changed {
            as_unsaved_copy(&mut tab);
        } else {
            tab.path = Some(path.to_path_buf());
            tab.resolved_path = resolved.clone();
            tab.disk_mtime = mtime;
        }
        place_tab(app, tab);
    }
    note_opened(app, path, resolved.as_deref());
}

/// Waits for every file being read (at most [`OPEN_WAIT`]) and lands what
/// it can: for tests and scripted runs, which have no frame loop.
pub fn wait_for_opens(app: &mut ReasonCraftApp) {
    let start = Instant::now();
    loop {
        poll_opens(app);
        if !app.opens.busy() || start.elapsed() > OPEN_WAIT {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
