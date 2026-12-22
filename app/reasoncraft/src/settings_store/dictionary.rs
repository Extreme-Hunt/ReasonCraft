//! The personal dictionary's file: `dictionary.txt` beside the settings
//! file, one word a line. It is replaced whole or not at all, so unlike
//! the settings file it is never cut short.
//!
//! Several copies of the app may use it (see [`crate::instance`]). Each
//! remembers the words the file held when it last looked; what differs
//! from that, in the file or in memory, was added or removed since, and
//! both sides' changes count.
//!
//! A word the user removed may still be listed elsewhere: in a settings
//! file not saved since, in the backup, in another copy. So
//! `dictionary.removed.txt` names it until a start finds it listed nowhere.
//! That list never counts against the dictionary's own file: a word there
//! was not removed, or was typed back. A word added while nothing else
//! could be written goes to `dictionary.added.txt`, which needs no lock and
//! goes before the removals, so that a word added again is not lost.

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
    /// The words the user removed that no file tells yet, and the ones
    /// added that the dictionary does not hold yet.
    removed: HashSet<String>,
    restored: HashSet<String>,
    /// The words the settings file listed at the start, until the next
    /// [`Self::sync`]: it drops the removals that nothing lists any more.
    pub(super) in_settings: Option<Vec<String>>,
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

/// The words added and removed that the dictionary's file may not show.
struct Changes {
    added: Vec<String>,
    removed: HashSet<String>,
}

/// What a dictionary's file holds: its words, and whether some could not be
/// read. `None` when there is no file.
type Held = Option<(Vec<String>, bool)>;

impl Dictionary {
    /// The dictionary that goes with the settings file `settings_file`.
    pub(super) fn beside(settings_file: &Path) -> Self {
        Self {
            path: settings_file.with_file_name("dictionary.txt"),
            synced: HashSet::new(),
            removed: HashSet::new(),
            restored: HashSet::new(),
            in_settings: None,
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
        let at_start = self.in_settings.take();
        let (changes, held) = self.gather(words)?;
        // What to settle for when only the list of removals is outdated.
        let mut good_enough = None;
        if self.removed.is_empty() && changes.added.is_empty() {
            let merged = self.merge(words, held?, &HashSet::new(), &[]);
            let outdated = merged.words.iter().any(|w| changes.removed.contains(w))
                || (at_start.is_some() && !changes.removed.is_empty());
            if !merged.write {
                if !outdated {
                    self.finish(words, merged);
                    return Ok(());
                }
                good_enough = Some(merged);
            }
        }
        // Another copy may have written since: look again, and keep others
        // out until everything is written.
        let _lock = match (self.lock(), good_enough) {
            (Ok(lock), _) => lock,
            (Err(_), Some(merged)) => {
                self.finish(words, merged);
                return Ok(());
            }
            (Err(err), None) => return Err(err),
        };
        let (Changes { added, mut removed }, held) = self.gather(words)?;
        // The removals first, whatever becomes of the dictionary's file.
        if !self.removed.is_empty() {
            self.write_added()?;
        }
        write_list(&self.removed_path(), &removed)?;
        let gone = std::mem::take(&mut self.removed);
        let merged = self.merge(words, held?, &gone, &added);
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
        self.restored.clear();
        self.finish(words, merged);
        // The dictionary has the words. What fails now is tried again.
        // A copy without the lock may have added a word to the list since.
        if list(&self.added_path()).is_ok_and(|a| a.iter().all(|w| self.synced.contains(w))) {
            let _ = remove_if_there(&self.added_path());
        }
        removed.retain(|w| !self.synced.contains(w));
        if let Some(mut listed) = at_start {
            listed.extend(self.backup());
            removed.retain(|w| listed.contains(w));
        }
        if let Err(err) = write_list(&self.removed_path(), &removed) {
            eprintln!("warning: words removed from the personal dictionary: {err}");
        }
        Ok(())
    }

    /// The dictionary's file and `words` are `merged` now: no backup is
    /// needed.
    fn finish(&mut self, words: &mut Vec<String>, merged: Merged) {
        self.synced = merged.words.iter().cloned().collect();
        *words = merged.words;
        let _ = remove_if_there(&self.backup_path());
    }

    /// The user removed `words`; the next [`Self::sync`] writes that down.
    pub(super) fn remove(&mut self, words: &[String]) {
        for word in words {
            self.restored.remove(word);
            self.removed.insert(word.clone());
        }
    }

    /// The user added `word`, also if it was removed before.
    pub(super) fn restore(&mut self, word: &str) {
        self.removed.remove(word);
        self.restored.insert(word.to_owned());
    }

    fn removed_path(&self) -> PathBuf {
        self.path.with_extension("removed.txt")
    }

    fn added_path(&self) -> PathBuf {
        self.path.with_extension("added.txt")
    }

    /// Read what the files say, and make `words` hold the words added and
    /// not the removed ones. What the dictionary's file holds was not
    /// removed, but by this copy just now.
    fn gather(&self, words: &mut Vec<String>) -> io::Result<(Changes, io::Result<Held>)> {
        let held = read_if_there(&self.path).map(|b| b.map(|bytes| read_words(&bytes)));
        let mut added = self.added_words()?;
        added.retain(|w| !self.removed.contains(w));
        let mut removed: HashSet<String> = list(&self.removed_path())?.into_iter().collect();
        removed.extend(self.removed.iter().cloned());
        for word in &added {
            removed.remove(word);
            if !words.contains(word) {
                words.push(word.clone());
            }
        }
        let on_disk: HashSet<&String> = match &held {
            Ok(Some((on_disk, _))) => on_disk.iter().collect(),
            _ => HashSet::new(),
        };
        words
            .retain(|w| !removed.contains(w) || (on_disk.contains(w) && !self.removed.contains(w)));
        Ok((Changes { added, removed }, held))
    }

    /// The words added that the dictionary may not hold yet.
    fn added_words(&self) -> io::Result<Vec<String>> {
        let mut added = list(&self.added_path())?;
        let new: Vec<String> = (self.restored.iter())
            .filter(|w| !added.contains(w))
            .cloned()
            .collect();
        added.extend(new);
        Ok(added)
    }

    /// Write down the words added since the last [`Self::sync`] that worked,
    /// without the lock. New ones go at the end, so that copies doing this
    /// at once lose none; only a word removed since needs a new file.
    pub(super) fn write_added(&self) -> io::Result<()> {
        let path = self.added_path();
        let on_disk = list(&path)?;
        if on_disk.iter().any(|w| self.removed.contains(w)) {
            let mut words = self.added_words()?;
            words.retain(|w| !self.removed.contains(w));
            return write_list(&path, &words.into_iter().collect());
        }
        let new = self.restored.iter().filter(|w| !on_disk.contains(w));
        let text: String = new.flat_map(|w| ["\n", w, "\n"]).collect();
        if text.is_empty() {
            return Ok(());
        }
        let mut file = File::options().append(true).create(true).open(path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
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

    /// What `words` and the file, which holds `held`, make together: without
    /// the words `gone`, which `words` does not hold, and with those `added`.
    fn merge(
        &self,
        words: &[String],
        held: Held,
        gone: &HashSet<String>,
        added: &[String],
    ) -> Merged {
        // Not there yet, or lost: that removes no word.
        let Some((on_disk, damaged)) = held else {
            return Merged {
                words: words.to_vec(),
                write: !words.is_empty(),
                damaged: false,
            };
        };
        let mine: HashSet<&String> = words.iter().collect();
        let theirs: HashSet<&String> = on_disk.iter().collect();
        // A word only one side has now: added there when it is new, else
        // removed on the other side. What a damaged file lacks was not
        // removed.
        let new = |w: &String| damaged || !self.synced.contains(w) || added.contains(w);
        let kept = (on_disk.iter())
            .filter(|w| !gone.contains(*w))
            .filter(|w| mine.contains(w) || new(w));
        let more = words.iter().filter(|w| !theirs.contains(w) && new(w));
        let merged: Vec<String> = kept.chain(more).cloned().collect();
        Merged {
            write: damaged || merged != on_disk,
            words: merged,
            damaged,
        }
    }

    /// Keep other copies from writing the file until the result is
    /// dropped. The lock is on a file of its own, as a write replaces the
    /// dictionary's. Without it nothing may be written: another copy could
    /// write over it, and what is missing then would read as removed.
    fn lock(&self) -> io::Result<File> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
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

/// The bytes of the file `path`; `None` when there is none.
fn read_if_there(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        bytes => bytes.map(Some),
    }
}

/// Remove the file `path`, if there is one.
fn remove_if_there(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The words the file `path` lists; none when there is no file.
fn list(path: &Path) -> io::Result<Vec<String>> {
    Ok(read_words(&read_if_there(path)?.unwrap_or_default()).0)
}

/// Make the file `path` list `words`; none need no file.
fn write_list(path: &Path, words: &HashSet<String>) -> io::Result<()> {
    if words.is_empty() {
        return remove_if_there(path);
    }
    if &list(path)?.into_iter().collect::<HashSet<_>>() == words {
        return Ok(());
    }
    let mut words: Vec<String> = words.iter().cloned().collect();
    words.sort();
    write(path, &words)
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
