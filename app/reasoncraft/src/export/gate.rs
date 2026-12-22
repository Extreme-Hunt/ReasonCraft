//! Keeps exports in order: when two go to the same place, the one asked
//! for last wins, whichever is made first.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::ExportError;

/// Where an export puts its result.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Target {
    File(PathBuf),
    Clipboard,
}

/// An export's target and its number in the order the exports were asked
/// for.
#[derive(Clone, Debug)]
pub(super) struct Request {
    pub target: Target,
    pub number: u64,
}

impl Request {
    /// Whether `later` went to the same place and was asked for later.
    pub fn replaced_by(&self, later: &Self) -> bool {
        self.target == later.target && self.number < later.number
    }

    /// The target as given, and as the file system knows it: its folder's
    /// real path, also before the file exists, and that of the file. So
    /// another spelling of a path is the same target. Looks on the disk.
    fn names(&self) -> HashSet<Target> {
        let mut names = HashSet::from([self.target.clone()]);
        if let Target::File(path) = &self.target {
            if let (Some(folder), Some(name)) = (path.parent(), path.file_name())
                && let Ok(folder) = folder.canonicalize()
            {
                names.insert(Target::File(folder.join(name)));
            }
            if let Ok(resolved) = path.canonicalize() {
                names.insert(Target::File(resolved));
            }
        }
        names
    }
}

/// Lets exports put their results in place, one at a time for each target,
/// until it is closed. Closing waits a moment for the writes in progress,
/// so the process can end without leaving a temporary file. Nothing waits
/// for an export that is still being made, nor for a write to another file,
/// whose disk may hang. Clones share the gate.
#[derive(Clone, Default)]
pub(super) struct WriteGate(Arc<(Mutex<State>, Condvar)>);

#[derive(Default)]
struct State {
    closed: bool,
    /// How many writes are in progress, and the names of their targets.
    writes: usize,
    busy: HashSet<Target>,
    /// The number of the last request written to each target.
    written: HashMap<Target, u64>,
}

/// A write in progress; it ends when this is dropped, also by a panic.
struct Writing<'a> {
    gate: &'a WriteGate,
    names: HashSet<Target>,
}

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        let mut state = self.gate.state();
        state.writes -= 1;
        for name in &self.names {
            state.busy.remove(name);
        }
        self.gate.0.1.notify_all();
    }
}

impl WriteGate {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing panics while it holds the lock.
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `write`, after a write to the same target in progress, unless
    /// a later request already wrote there (then `None`); an error once the
    /// gate is closed. The lock is never held while the disk is used.
    pub fn write<T>(
        &self,
        request: Option<&Request>,
        write: impl FnOnce() -> Result<T, ExportError>,
    ) -> Result<Option<T>, ExportError> {
        let names = request.map(Request::names).unwrap_or_default();
        let in_use = |s: &mut State| !s.closed && !s.busy.is_disjoint(&names);
        let mut state = (self.0.1)
            .wait_while(self.state(), in_use)
            .unwrap_or_else(PoisonError::into_inner);
        if state.closed {
            return Err(ExportError::Stopped);
        }
        if let Some(request) = request {
            let later = |t: &Target| state.written.get(t).is_some_and(|n| *n > request.number);
            if names.iter().any(later) {
                return Ok(None);
            }
        }
        state.writes += 1;
        state.busy.extend(names.iter().cloned());
        drop(state);
        let writing = Writing { gate: self, names };
        let out = write()?;
        if let Some(request) = request {
            // Before the write ends, for the next one to the same target.
            let names = request.names();
            let numbered = names.into_iter().map(|name| (name, request.number));
            self.state().written.extend(numbered);
        }
        drop(writing);
        Ok(Some(out))
    }

    /// Closes the gate: no write starts from now on. Waits for the writes
    /// in progress, but at most `limit`: one on a disk that hangs is left
    /// behind, with its temporary file.
    pub fn close(&self, limit: Duration) {
        let mut state = self.state();
        state.closed = true;
        self.0.1.notify_all();
        let _ = (self.0.1).wait_timeout_while(state, limit, |s| s.writes > 0);
    }
}
