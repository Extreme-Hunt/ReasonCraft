//! The personal dictionary's file: `dictionary.txt` beside the settings
//! file, one word a line. It is replaced whole or not at all, so unlike
//! the settings file it is never cut short.
//!
//! Several copies of the app may use it (see [`crate::instance`]). Each
//! remembers the words the file held when it last looked; what differs
//! from that, in the file or in memory, was added or removed since, and
//! both sides' changes count.

use std::collections::HashSet;
use std::fs::{File, TryLockError};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reasoncraft_core::file::atomic_write;

/// The longest a write waits for another copy's (they take milliseconds).
const LOCK_WAIT: Duration = Duration::from_millis(500);

pub(super) struct Dictionary {
    path: PathBuf,
    /// The words the file held after the last [`Self::sync`].
    synced: HashSet<String>,
    /// Where a copy of a damaged file was kept, to tell the user.
    pub(super) kept_aside: Option<PathBuf>,
}

/// What the file and the words in memory make together.
struct Merged {
    words: Vec<String>,
    /// The file holds something else.
    write: bool,
    /// Part of the file cannot be read.
    damaged: bool,
}

impl Dictionary {
    /// The dictionary that goes with the settings file `settings_file`.
    pub(super) fn beside(settings_file: &Path) -> Self {
        Self {
            path: settings_file.with_file_name("dictionary.txt"),
            synced: HashSet::new(),
            kept_aside: None,
        }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Bring `words` and the file together: what either added or removed
    /// since the last time goes for both. On an error the file is as it
    /// was, and so is what counts as added or removed next time.
    pub(super) fn sync(&mut self, words: &mut Vec<String>) -> io::Result<()> {
        *words = clean(words.iter().map(String::as_str));
        let mut merged = self.merge(words)?;
        if merged.write {
            if let Some(folder) = self.path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            // Another copy may have written it just now: look again, and
            // keep others out until this write is done.
            let _lock = self.lock()?;
            merged = self.merge(words)?;
            let mut kept = None;
            if merged.damaged {
                let damaged = File::open(&self.path)?;
                kept = Some(super::aside::copy_aside(&self.path, damaged)?);
            }
            if merged.write
                && let Err(err) = write(&self.path, &merged.words)
            {
                // The damaged file is still there: no copy at every try.
                if let Some(kept) = kept {
                    let _ = std::fs::remove_file(kept);
                }
                return Err(err);
            }
            self.kept_aside = kept;
        }
        self.synced = merged.words.iter().cloned().collect();
        *words = merged.words;
        Ok(())
    }

    /// Where the words go while the file cannot be written: only another
    /// name in the same folder, but a file in use, read-only, damaged
    /// beyond a copy or without its lock does not stop it.
    fn backup_path(&self) -> PathBuf {
        self.path.with_extension("backup.txt")
    }

    /// The words in the backup, if there is one.
    pub(super) fn backup(&self) -> Vec<String> {
        let bytes = std::fs::read(self.backup_path()).unwrap_or_default();
        read_words(&bytes).0
    }

    /// Make the backup hold `words`.
    pub(super) fn write_backup(&self, words: &[String]) -> io::Result<()> {
        if self.backup() == words {
            return Ok(());
        }
        write(&self.backup_path(), words)
    }

    /// The file holds the backup's words now.
    pub(super) fn drop_backup(&self) {
        let _ = std::fs::remove_file(self.backup_path());
    }

    fn merge(&self, words: &[String]) -> io::Result<Merged> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            // Not there yet, or lost: that removes no word.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(Merged {
                    words: words.to_vec(),
                    write: !words.is_empty(),
                    damaged: false,
                });
            }
            Err(e) => return Err(e),
        };
        let (on_disk, damaged) = read_words(&bytes);
        let mine: HashSet<&String> = words.iter().collect();
        let theirs: HashSet<&String> = on_disk.iter().collect();
        // A word only one side has now: added there when it is new, else
        // removed on the other side. What a damaged file lacks was not
        // removed.
        let added = |w: &String| damaged || !self.synced.contains(w);
        let kept = on_disk.iter().filter(|w| mine.contains(w) || added(w));
        let new = words.iter().filter(|w| !theirs.contains(w) && added(w));
        let merged: Vec<String> = kept.chain(new).cloned().collect();
        Ok(Merged {
            write: damaged || merged != on_disk,
            words: merged,
            damaged,
        })
    }

    /// Keep other copies from writing the file until the result is
    /// dropped. The lock is on a file of its own, as a write replaces the
    /// dictionary's. Without it nothing may be written: another copy could
    /// write over it, and what is missing then would read as removed.
    fn lock(&self) -> io::Result<File> {
        let mut options = File::options();
        options.write(true).create(true).truncate(false);
        let lock = options.open(self.path.with_extension("lock"))?;
        let start = Instant::now();
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(lock),
                Err(TryLockError::WouldBlock) if start.elapsed() < LOCK_WAIT => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(err) => return Err(err.into()),
            }
        }
    }
}

/// Replace the file `path` with `words`, one a line.
fn write(path: &Path, words: &[String]) -> io::Result<()> {
    let text: String = words.iter().flat_map(|w| [w, "\n"]).collect();
    atomic_write(path, false, |f| f.write_all(text.as_bytes()))
}

/// The words in the file's `bytes`, and whether some could not be read.
fn read_words(bytes: &[u8]) -> (Vec<String>, bool) {
    let text = String::from_utf8_lossy(bytes);
    // Text in another encoding shows as invalid UTF-8 or as NULs.
    let odd = |c| c == char::REPLACEMENT_CHARACTER || c == '\0';
    let damaged = text.contains(odd);
    let lines = text.lines().filter(|line| !line.contains(odd));
    (clean(lines), damaged)
}

/// `words` as the file can hold them: one a line, without space around it,
/// each once.
fn clean<'a>(words: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    words
        .flat_map(|w| w.split(|c: char| c.is_control() || c == '\u{feff}'))
        .map(str::trim)
        .filter(|w| !w.is_empty() && seen.insert(*w))
        .map(str::to_owned)
        .collect()
}
