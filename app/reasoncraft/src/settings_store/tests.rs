//! The settings file and the dictionary's, as starts, saves, crashes and
//! other copies of the app leave them.

use eframe::Storage as _;

use super::*;

/// A settings file in a new temporary folder.
pub(super) fn folder() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("app.ron");
    (dir, file)
}

/// `storage` written to `file` as eframe writes it.
fn write(file: &Path, storage: &Stored) {
    std::fs::write(file, ron::ser::to_string(&storage.0).unwrap()).unwrap();
}

/// A settings file as version 0.2.1 wrote it, with `words` in it.
pub(super) fn write_old(file: &Path, words: &[&str]) {
    let mut storage = Stored::default();
    let settings = Settings {
        author: "Ann".into(),
        spell_words: words.iter().map(|w| (*w).to_owned()).collect(),
        ..Settings::default()
    };
    eframe::set_value(&mut storage, SETTINGS_KEY, &settings);
    write(file, &storage);
}

/// A copy of the app: its store, eframe's storage and its settings.
pub(super) struct Copy {
    file: PathBuf,
    pub(super) store: Store,
    pub(super) storage: Stored,
    pub(super) settings: Settings,
}

impl Copy {
    /// Start as `main` does.
    pub(super) fn start(file: &Path) -> Self {
        let mut store = Store::open(Some(file.to_path_buf()));
        let storage = Stored::read(file).ok().flatten().unwrap_or_default();
        let settings = store.load(Some(&storage));
        Self {
            file: file.to_path_buf(),
            store,
            storage,
            settings,
        }
    }

    /// What eframe does now and then, and on exit.
    pub(super) fn save(&mut self) {
        self.store.save(&mut self.settings, &mut self.storage);
        write(&self.file, &self.storage);
    }

    pub(super) fn add(&mut self, word: &str) {
        self.settings.spell_words.push(word.to_owned());
    }

    pub(super) fn remove(&mut self, word: &str) {
        self.settings.spell_words.retain(|w| w != word);
    }

    pub(super) fn words(&self) -> &[String] {
        &self.settings.spell_words
    }

    pub(super) fn notes(&self) -> Vec<&'static str> {
        self.store.notes.iter().map(|n| n.0).collect()
    }
}

/// The words the settings file holds, read as an older version does.
pub(super) fn words_in_settings(file: &Path) -> Vec<String> {
    let stored = Stored::read(file).unwrap().unwrap();
    let settings: Settings = eframe::get_value(&stored, SETTINGS_KEY).expect("it reads");
    assert_eq!(settings.author, "Ann", "the rest is there");
    settings.spell_words
}

pub(super) fn dictionary(file: &Path) -> String {
    std::fs::read_to_string(file.with_file_name("dictionary.txt")).unwrap()
}

#[test]
fn reads_what_eframe_writes() {
    let (_dir, file) = folder();
    assert!(Store::open(Some(file.clone())).first_run());
    let mut kv = HashMap::new();
    kv.insert("window".to_owned(), "(inner_size: None)".to_owned());
    kv.insert("settings".to_owned(), "(author: \"Ann\")".to_owned());
    let text = ron::ser::to_string_pretty(&kv, ron::ser::PrettyConfig::default()).unwrap();
    std::fs::write(&file, text).unwrap();
    let copy = Copy::start(&file);
    assert!(!copy.store.first_run());
    assert_eq!(copy.settings.author, "Ann");
    assert!(copy.notes().is_empty());
}

#[test]
fn an_unreadable_settings_file_is_kept_aside() {
    let mut cut = Stored::default();
    cut.set_string(SETTINGS_KEY, "(author:\"An".to_owned());
    let cut = ron::ser::to_string(&cut.0).unwrap();
    for text in [
        &b"{\"settings\": \"(auth"[..],
        b"\xff\xfe\0",
        cut.as_bytes(),
    ] {
        let (dir, file) = folder();
        std::fs::write(&file, text).unwrap();
        let mut copy = Copy::start(&file);
        assert_eq!(copy.settings, Settings::default());
        assert_eq!(copy.notes(), ["settings.unreadable"]);
        copy.save();
        let bad = dir.path().join("app.ron.bad");
        assert_eq!(std::fs::read(&bad).unwrap(), text);
        // The next start is a normal one; another damaged file does not
        // replace the one kept.
        assert!(Copy::start(&file).notes().is_empty());
        std::fs::write(&file, b"(again").unwrap();
        let copy = Copy::start(&file);
        assert_eq!(std::fs::read(&bad).unwrap(), text);
        let second = dir.path().join("app.ron.bad2");
        assert_eq!(std::fs::read(&second).unwrap(), b"(again");
        assert_eq!(copy.store.notes, [("settings.unreadable", second)]);
    }
}

/// A file that cannot be read for another reason (here: a folder has its
/// name) may be fine: it is left alone, and nothing is saved over it.
#[test]
fn a_settings_file_out_of_reach_is_not_written() {
    let (_dir, file) = folder();
    std::fs::create_dir(&file).unwrap();
    let mut store = Store::open(Some(file.clone()));
    let mut storage = Stored::default();
    let mut settings = store.load(Some(&storage));
    assert!(store.locked());
    assert_eq!(store.notes, [("settings.locked", file.clone())]);
    settings.author = "Bob".into();
    settings.spell_words.push("alpha".into());
    store.save(&mut settings, &mut storage);
    assert!(storage.0.is_empty(), "eframe would write this");
    assert_eq!(dictionary(&file), "alpha\n", "words have their own file");
    // eframe read it a moment later after all: a normal run.
    write_old(&file.with_file_name("b.ron"), &[]);
    let storage = Stored::read(&file.with_file_name("b.ron")).unwrap();
    let settings = store.load(storage.as_ref().map(|s| s as &dyn eframe::Storage));
    assert_eq!(settings.author, "Ann");
    assert!(!store.locked() && store.notes.is_empty());
}

#[test]
fn the_user_is_told_in_the_status_bar() {
    let (dir, file) = folder();
    std::fs::write(&file, b"damaged").unwrap();
    let mut app = ReasonCraftApp::new_for_test();
    app.store = Store::open(Some(file));
    announce(&mut app);
    let notes = app.lasting_notes.clone();
    let [note] = notes.as_slice() else {
        panic!("one note: {notes:?}")
    };
    let note = &note.text;
    let bad = dir.path().join("app.ron.bad");
    assert!(note.contains(&*bad.to_string_lossy()), "{note}");
    announce(&mut app);
    assert_eq!(app.lasting_notes, notes, "said once");
    for key in ["locked", "dictionary_failed", "dictionary_damaged"] {
        let key = format!("settings.{key}");
        assert_ne!(crate::i18n::t(&key), key);
    }
}

#[test]
fn a_field_of_a_wrong_type_costs_that_field_only() {
    let good = "author:\"Ann\",autosave_secs:60";
    for bad in [
        "show_markers:5",
        "ui_scale:\"big\"",
        "spellcheck:Some((1,2))",
        "outline:7",
        "checks:[1]",
        "theme:Neon(3)",
        "page_setup:\"A4\"",
        "spell_words:5",
    ] {
        for text in [format!("({bad},{good})"), format!("({good},{bad})")] {
            let settings = parse(&text).unwrap_or_else(|| panic!("{text}"));
            let expected = Settings {
                author: "Ann".into(),
                autosave_secs: 60,
                ..Settings::default()
            };
            assert_eq!(settings, expected, "{text}");
        }
    }
    // Inside a group of settings too, and one bad word costs that word.
    let text = "(author:5,page_setup:(paper:Letter,margin_mm:\"wide\",fit:Tile(scale:2.0)),\
                export:(png_scale:-1,transparent:true),spell_words:[\"a\",5,\"b\"])";
    let settings = parse(text).unwrap();
    let default = Settings::default();
    assert_eq!(settings.author, "");
    assert_eq!(settings.page_setup.paper, crate::export::Paper::Letter);
    assert_eq!(settings.page_setup.margin_mm, default.page_setup.margin_mm);
    let tile = crate::export::Fit::Tile { scale: 2.0 };
    assert_eq!(settings.page_setup.fit, tile);
    assert!(settings.export.transparent);
    assert_eq!(settings.export.png_scale, default.export.png_scale);
    assert_eq!(settings.spell_words, ["a", "b"]);
    for text in ["", "(author:\"An", "5", "[1]"] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn words_move_from_the_settings_to_their_own_file_once() {
    let (_dir, file) = folder();
    write_old(&file, &["alpha", "één"]);
    // The words are in the new file before the old one loses them.
    let mut copy = Copy::start(&file);
    assert_eq!(copy.words(), ["alpha", "één"]);
    assert_eq!(dictionary(&file), "alpha\néén\n");
    assert_eq!(words_in_settings(&file), ["alpha", "één"]);
    // Stopped here, the next start finds them in both places.
    drop(copy);
    copy = Copy::start(&file);
    assert_eq!(copy.words(), ["alpha", "één"]);
    copy.save();
    assert_eq!(words_in_settings(&file), [""; 0]);
    assert_eq!(dictionary(&file), "alpha\néén\n");
    let mut next = Copy::start(&file);
    assert_eq!(next.words(), ["alpha", "één"]);
    // An older version adds one meanwhile, or in a later run.
    write_old(&file, &["beta"]);
    next.save();
    assert_eq!(next.words(), ["alpha", "één", "beta"]);
    write_old(&file, &["gamma"]);
    let last = Copy::start(&file);
    assert_eq!(last.words(), ["alpha", "één", "beta", "gamma"]);
    assert_eq!(dictionary(&file), "alpha\néén\nbeta\ngamma\n");
}

/// While the dictionary's file cannot be written (here: a folder has its
/// name) the settings keep the words.
#[test]
fn words_stay_in_the_settings_while_their_file_fails() {
    let (dir, file) = folder();
    write_old(&file, &["alpha"]);
    let blocked = dir.path().join("dictionary.txt");
    std::fs::create_dir(&blocked).unwrap();
    let mut copy = Copy::start(&file);
    assert_eq!(copy.notes(), ["settings.dictionary_failed"]);
    copy.add("beta");
    copy.save();
    assert_eq!(words_in_settings(&file), ["alpha", "beta"]);
    std::fs::remove_dir(&blocked).unwrap();
    copy.save();
    assert_eq!(dictionary(&file), "alpha\nbeta\n");
    assert_eq!(words_in_settings(&file), [""; 0]);
}

#[test]
fn a_damaged_settings_file_costs_no_words() {
    let (_dir, file) = folder();
    write_old(&file, &["alpha"]);
    Copy::start(&file).save();
    std::fs::write(&file, b"{").unwrap();
    assert_eq!(Copy::start(&file).words(), ["alpha"]);
}

/// Two copies that each started on their own: each takes over what the
/// other added and removed.
#[test]
fn copies_take_over_each_others_words_and_removals() {
    let (_dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut a = Copy::start(&file);
    let mut b = Copy::start(&file);
    a.add("gamma");
    a.save();
    b.add("delta");
    b.remove("alpha");
    b.save();
    assert_eq!(b.words(), ["beta", "gamma", "delta"]);
    a.save();
    assert_eq!(a.words(), ["beta", "gamma", "delta"]);
    assert_eq!(dictionary(&file), "beta\ngamma\ndelta\n");
    // Removed and added again counts as added.
    a.add("alpha");
    a.save();
    b.save();
    assert_eq!(b.words(), ["beta", "gamma", "delta", "alpha"]);
    // The file going missing removes nothing.
    std::fs::remove_file(file.with_file_name("dictionary.txt")).unwrap();
    a.save();
    assert_eq!(dictionary(&file), "beta\ngamma\ndelta\nalpha\n");
}

/// Copies saving at the same moment lose no word.
#[test]
fn copies_saving_at_once_lose_no_word() {
    let (_dir, file) = folder();
    let path = &file;
    std::thread::scope(|scope| {
        for copy in 0..4 {
            scope.spawn(move || {
                let mut dictionary = Dictionary::beside(path);
                let mut words = Vec::new();
                for n in 0..10 {
                    words.push(format!("w{copy}x{n}"));
                    // On a busy machine the lock may take longer: a sync
                    // that fails is tried again, as the next save does.
                    let saved = (0..40).any(|_| dictionary.sync(&mut words).is_ok());
                    assert!(saved);
                }
            });
        }
    });
    assert_eq!(dictionary(&file).lines().count(), 40);
}

#[test]
fn a_damaged_dictionary_is_kept_aside_and_its_good_lines_stay() {
    let (dir, file) = folder();
    let bytes = b"\xef\xbb\xbfalpha\r\n\r\nbad\xff\r\n beta \r\nbeta\r\n";
    std::fs::write(dir.path().join("dictionary.txt"), bytes).unwrap();
    let mut copy = Copy::start(&file);
    assert_eq!(copy.words(), ["alpha", "beta"]);
    assert_eq!(copy.notes(), ["settings.dictionary_damaged"]);
    let kept = std::fs::read(dir.path().join("dictionary.txt.bad")).unwrap();
    assert_eq!(kept, bytes);
    copy.save();
    assert_eq!(copy.notes().len(), 1, "repaired once");
    assert_eq!(dictionary(&file), "alpha\nbeta\n");
}
