//! The clock autosave goes by.

use std::time::{Duration, Instant};

/// Seconds since the app started, in real time: egui's own time stands
/// still while the window is minimised or hidden.
pub struct Clock {
    started: Instant,
    /// Added to the real time (tests only).
    skipped: Duration,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            skipped: Duration::ZERO,
        }
    }
}

impl Clock {
    pub fn now(&self) -> f64 {
        (self.started.elapsed() + self.skipped).as_secs_f64()
    }

    /// Move the clock ahead (tests only).
    pub fn skip(&mut self, by: Duration) {
        self.skipped += by;
    }
}
