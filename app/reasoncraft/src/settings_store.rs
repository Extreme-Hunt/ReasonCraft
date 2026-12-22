//! The settings on disk: the settings file, which eframe reads once at the
//! start and writes whole, and the personal dictionary in a file of its
//! own beside it (see [`dictionary`]).
//!
//! The settings file is looked at before eframe reads it ([`Store::open`]):
//! eframe takes an unreadable file for an empty one and later writes over
//! it, so such a file is moved aside first.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::app::ReasonCraftApp;
use crate::settings::{SETTINGS_KEY, Settings};

mod aside;
mod dictionary;
mod salvage;
use dictionary::Dictionary;
pub use salvage::parse;

/// The app ID (the window's on Linux; also eframe's settings folder name).
pub const APP_ID: &str = "io.github.Extreme_Hunt.ReasonCraft";

/// eframe's key for the window's place and size.
const WINDOW_KEY: &str = "window";

/// The settings file eframe uses: `profile_file` when a profile folder
/// gives one, else eframe's per-user default for [`APP_ID`].
pub fn settings_file(profile_file: Option<PathBuf>) -> Option<PathBuf> {
    profile_file.or_else(|| eframe::storage_dir(APP_ID).map(|dir| dir.join("app.ron")))
}

/// The settings file's entries (eframe's format: RON text values by key).
#[derive(Default)]
struct Stored(HashMap<String, String>);

impl Stored {
    /// What `path` holds now; `None` when it is missing. A file that is
    /// not eframe's, or whose settings cannot be read, is `InvalidData`.
    fn read(path: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            text => text?,
        };
        let invalid = |why: String| io::Error::new(io::ErrorKind::InvalidData, why);
        let stored = Self(ron::from_str(&text).map_err(|e| invalid(e.to_string()))?);
        match stored.0.get(SETTINGS_KEY).map(|text| parse(text)) {
            Some(None) => Err(invalid("the settings are damaged".to_owned())),
            _ => Ok(Some(stored)),
        }
    }

    /// [`Self::read`], looking again for a moment when that fails: another
    /// copy of the app may be writing the file.
    fn read_settled(path: &Path) -> io::Result<Option<Self>> {
        for _ in 0..3 {
            if let Ok(stored) = Self::read(path) {
                return Ok(stored);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Self::read(path)
    }
}

impl eframe::Storage for Stored {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// The settings `storage` holds, if it has any that can be read.
fn settings_in(storage: &dyn eframe::Storage) -> Option<Settings> {
    parse(&storage.get_string(SETTINGS_KEY)?)
}

/// Where the settings and the personal dictionary are kept, for as long as
/// the app runs. Without a file (tests) the settings go to eframe's
/// storage alone, words included.
#[derive(Default)]
pub struct Store {
    file: Option<PathBuf>,
    dictionary: Option<Dictionary>,
    /// The words the settings file was seen to hold. One there that is not
    /// among them was added since, by another copy of an older version.
    seen: HashSet<String>,
    /// The settings [`Self::open`] read, until they are loaded.
    at_start: Option<Settings>,
    has_window: bool,
    /// The settings file could not be read or moved aside: it stays as it
    /// is, so this run saves no settings.
    locked: bool,
    /// The last write of the dictionary failed, and the user was told.
    words_failed: bool,
    /// What the user must be told: a message, and the file it names.
    notes: Vec<(&'static str, PathBuf)>,
}

impl Store {
    /// Look at the settings file `file`, before eframe reads it. One whose
    /// content cannot be read is moved to `<name>.bad`.
    pub fn open(file: Option<PathBuf>) -> Self {
        let mut store = Self {
            dictionary: file.as_deref().map(Dictionary::beside),
            ..Self::default()
        };
        if let Some(path) = &file {
            // Twice at most: a file another copy of the app moved aside
            // meanwhile is gone, or a new one.
            if !store.look_at(path) && !store.look_at(path) {
                store.lock(path);
            }
        }
        store.file = file;
        store
    }

    /// Read the settings file `path`, or move it aside; whether that says
    /// what this run starts from. Not when it was gone before it was moved.
    fn look_at(&mut self, path: &Path) -> bool {
        let err = match Stored::read_settled(path) {
            Ok(stored) => {
                let stored = stored.unwrap_or_default();
                self.has_window = stored.0.contains_key(WINDOW_KEY);
                self.at_start = settings_in(&stored);
                return true;
            }
            Err(err) => err,
        };
        eprintln!("warning: settings file: {err}");
        // Damaged, not merely out of reach just now.
        if err.kind() == io::ErrorKind::InvalidData {
            match aside::move_aside(path) {
                Ok(kept) => {
                    self.notes.push(("settings.unreadable", kept));
                    return true;
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => return false,
                Err(err) => eprintln!("warning: settings file not moved: {err}"),
            }
        }
        self.lock(path);
        true
    }

    fn lock(&mut self, path: &Path) {
        self.locked = true;
        self.notes.push(("settings.locked", path.to_path_buf()));
    }

    /// Whether this is the first run: no window place was kept yet.
    pub fn first_run(&self) -> bool {
        !self.has_window
    }

    /// Whether the settings file must stay as it is (see [`Self::open`]):
    /// nothing may go into eframe's storage, which it would then write.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// The settings eframe read into `storage`, with the words of the
    /// personal dictionary. Words an older version kept in the settings
    /// move to the dictionary's file: they are on disk there before a
    /// save leaves them out of the settings (see [`Self::save`]), and
    /// words in both places count once, so stopping halfway loses none.
    pub fn load(&mut self, storage: Option<&dyn eframe::Storage>) -> Settings {
        let stored = storage.and_then(settings_in);
        if stored.is_some() && self.locked {
            // It was out of reach for a moment only: eframe did read it.
            self.locked = false;
            self.notes.clear();
        }
        // eframe takes a file it cannot read for an empty one, and writes
        // the window's place over it whatever this app stores. So what was
        // read just before counts then, and is written back.
        let at_start = self.at_start.take();
        let mut settings = stored.or(at_start).unwrap_or_default();
        let listed = settings.spell_words.clone();
        self.seen.extend(listed.iter().cloned());
        self.add_unseen(&mut settings, Vec::new());
        if !self.locked
            && let Some(dictionary) = &mut self.dictionary
        {
            dictionary.in_settings = Some(listed);
        }
        self.sync_words(&mut settings);
        settings
    }

    /// Take `words` out of the personal dictionary, on disk at once. What
    /// still lists one of them (the settings file until it is saved, the
    /// dictionary's backup, another copy of the app) does not bring it back.
    pub fn remove_words(&mut self, settings: &mut Settings, words: &[String]) {
        if words.is_empty() {
            return;
        }
        settings.spell_words.retain(|w| !words.contains(w));
        self.seen.extend(words.iter().cloned());
        if let Some(dictionary) = &mut self.dictionary {
            dictionary.remove(words);
        }
        self.sync_words(settings);
    }

    /// The user added `word` to the settings' words: it counts again if it
    /// was removed before.
    pub fn word_added(&mut self, word: &str) {
        if let Some(dictionary) = &mut self.dictionary {
            dictionary.restore(word);
        }
    }

    /// Store `settings` in eframe's `storage` (which writes them to the
    /// settings file), and the personal dictionary's words in their own
    /// file; the settings, and a backup, hold the words only while that
    /// file cannot be written. Takes over what other copies of the app changed in the
    /// dictionary since. eframe calls this at most every 30 seconds and on
    /// exit; the files are small.
    pub fn save(&mut self, settings: &mut Settings, storage: &mut dyn eframe::Storage) {
        let on_disk = (self.file.as_deref())
            .and_then(|file| Stored::read(file).ok().flatten())
            .and_then(|stored| settings_in(&stored));
        self.add_unseen(settings, on_disk.map(|s| s.spell_words).unwrap_or_default());
        let in_dictionary = self.sync_words(settings);
        if self.locked {
            return;
        }
        let mut kept = settings.clone();
        if in_dictionary {
            kept.spell_words.clear();
        }
        eframe::set_value(storage, SETTINGS_KEY, &kept);
    }

    /// Add to `settings` those of `words`, and of the dictionary's backup,
    /// that were not there before.
    fn add_unseen(&mut self, settings: &mut Settings, mut words: Vec<String>) {
        words.extend(self.dictionary.iter().flat_map(Dictionary::backup));
        for word in words {
            if self.seen.insert(word.clone()) && !settings.spell_words.contains(&word) {
                settings.spell_words.push(word);
            }
        }
    }

    /// Bring `settings`' words and the dictionary's file together; whether
    /// the file holds them all now. If not, a backup does where that can be
    /// written, as eframe may leave the settings file cut short. The first
    /// failure after a success is told.
    fn sync_words(&mut self, settings: &mut Settings) -> bool {
        let Some(dictionary) = &mut self.dictionary else {
            return false;
        };
        let words = &mut settings.spell_words;
        let result = dictionary.sync(words);
        if let Some(kept) = dictionary.kept_aside.take() {
            self.notes.push(("settings.dictionary_damaged", kept));
        }
        match &result {
            Ok(()) => {}
            Err(err) => {
                eprintln!("warning: personal dictionary: {err}");
                self.seen.extend(words.iter().cloned());
                if let Err(err) = dictionary.write_added() {
                    eprintln!("warning: words added to the personal dictionary: {err}");
                }
                if let Err(err) = dictionary.write_backup(words) {
                    eprintln!("warning: personal dictionary's backup: {err}");
                }
                if !self.words_failed {
                    let path = dictionary.path().to_path_buf();
                    self.notes.push(("settings.dictionary_failed", path));
                }
            }
        }
        self.words_failed = result.is_err();
        result.is_ok()
    }
}

/// Tell the user above the status bar what [`Store`] found since the last
/// call.
pub(crate) fn announce(app: &mut ReasonCraftApp) {
    for (key, path) in std::mem::take(&mut app.store.notes) {
        let mut args = crate::i18n::FluentArgs::new();
        args.set("file", path.display().to_string());
        let note = crate::i18n::t_args(key, &args);
        crate::shell::statusbar::add_lasting_note(&mut app.lasting_notes, key, note);
    }
}

/// Whether eframe's storage `storage` has the window's place and size.
pub fn storage_has_window(storage: Option<&dyn eframe::Storage>) -> bool {
    storage.is_some_and(|s| s.get_string(WINDOW_KEY).is_some())
}

#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod removal_tests;
#[cfg(test)]
mod tests;
