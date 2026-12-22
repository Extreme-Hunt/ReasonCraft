//! What a recovery copy says about its map, and how that is stored.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::instance::{path_bytes, path_from_bytes};

/// What the recovery prompt shows about an autosaved document, and what a
/// save of the restored document checks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct RecoveryMeta {
    /// The file the tab was saved to or opened from, if any.
    pub original: Option<PathBuf>,
    /// That file's modification time when the tab last opened or saved it.
    pub original_mtime: Option<SystemTime>,
    /// The tab's name.
    pub title: String,
    pub saved_at: Timestamp,
}

/// [`RecoveryMeta`] as the file holds it. JSON takes no path that is not
/// valid Unicode and serde no time before 1970: those go in fields of
/// their own, so that every value is kept exactly. An older build reads
/// `null` for them, and restores the map untitled or asks before a save.
#[derive(Serialize, Deserialize)]
struct Stored {
    original: Option<PathBuf>,
    /// The path in the platform's own encoding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original_bytes: Option<Vec<u8>>,
    original_mtime: Option<SystemTime>,
    /// How long before 1970 the file was modified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original_before_1970: Option<Duration>,
    title: String,
    saved_at: Timestamp,
}

impl From<RecoveryMeta> for Stored {
    fn from(meta: RecoveryMeta) -> Self {
        let odd = |p: &PathBuf| p.to_str().is_none();
        let before_1970 = |t: SystemTime| {
            let before = SystemTime::UNIX_EPOCH.duration_since(t).ok()?;
            (!before.is_zero()).then_some(before)
        };
        let original_before_1970 = meta.original_mtime.and_then(before_1970);
        Self {
            original_bytes: (meta.original.as_ref())
                .filter(|p| odd(p))
                .map(|p| path_bytes(p)),
            original: meta.original.filter(|p| !odd(p)),
            original_mtime: (meta.original_mtime).filter(|_| original_before_1970.is_none()),
            original_before_1970,
            title: meta.title,
            saved_at: meta.saved_at,
        }
    }
}

impl From<Stored> for RecoveryMeta {
    fn from(s: Stored) -> Self {
        let odd = s.original_bytes.and_then(|b| path_from_bytes(&b));
        let old = (s.original_before_1970).and_then(|d| SystemTime::UNIX_EPOCH.checked_sub(d));
        Self {
            original: s.original.or(odd),
            original_mtime: s.original_mtime.or(old),
            title: s.title,
            saved_at: s.saved_at,
        }
    }
}
