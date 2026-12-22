//! Keeps exports in order: when two go to the same place, the one asked
//! for last wins, whichever is made first.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

    /// The target as given, and as the file system knows it once it
    /// exists, so another spelling of a path is the same target.
    fn names(&self) -> Vec<Target> {
        let mut names = vec![self.target.clone()];
        if let Target::File(path) = &self.target
            && let Ok(resolved) = path.canonicalize()
        {
            names.push(Target::File(resolved));
        }
        names
    }
}

/// Lets exports put their results in place, one at a time, until it is
/// closed. Closing waits for a write in progress, so afterwards no export
/// is in the middle of writing and none starts: the process can end
/// without leaving a temporary file. Nothing waits for an export that is
/// still being made. Clones share the gate.
#[derive(Clone, Default)]
pub(super) struct WriteGate(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    closed: bool,
    /// The number of the last request written to each target.
    written: HashMap<Target, u64>,
}

impl WriteGate {
    fn state(&self) -> MutexGuard<'_, State> {
        // A writer that panicked left nothing half done we could fix.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `write`, unless a later request already wrote to the same
    /// target (then `None`); an error once the gate is closed.
    pub fn write<T>(
        &self,
        request: Option<&Request>,
        write: impl FnOnce() -> Result<T, ExportError>,
    ) -> Result<Option<T>, ExportError> {
        let mut state = self.state();
        if state.closed {
            return Err(ExportError::Stopped);
        }
        if let Some(request) = request {
            let later = |t: &Target| state.written.get(t).is_some_and(|n| *n > request.number);
            if request.names().iter().any(later) {
                return Ok(None);
            }
        }
        let out = write()?;
        if let Some(request) = request {
            for name in request.names() {
                state.written.insert(name, request.number);
            }
        }
        Ok(Some(out))
    }

    /// Closes the gate, after the write in progress (if any) finished.
    pub fn close(&self) {
        self.state().closed = true;
    }
}
