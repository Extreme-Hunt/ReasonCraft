//! What is kept, and said, when a file cannot be written, read or locked.

use std::io::Read as _;

use eframe::Storage as _;

use super::tests::{Copy, dictionary, folder, words_in_settings, write_old};
use super::*;

/// How many files with `part` in their name `dir` holds.
fn files(dir: &Path, part: &str) -> usize {
    let named = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().contains(part);
    (std::fs::read_dir(dir).unwrap().flatten())
        .filter(named)
        .count()
}

/// The dictionary's file cannot be read or written: a folder has its name.
fn block(dir: &Path) -> PathBuf {
    let path = dir.join("dictionary.txt");
    std::fs::create_dir(&path).unwrap();
    path
}

/// Reads fail, as writes on a full disk would.
struct Broken;

impl io::Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the disk is full"))
    }
}

#[test]
fn a_copy_cut_short_does_not_stay() {
    let (dir, file) = folder();
    let cut_short = (&b"some of it"[..]).chain(Broken);
    assert!(aside::copy_aside(&file, cut_short).is_err());
    assert_eq!(files(dir.path(), ".bad"), 0);
}

#[test]
fn with_every_name_taken_nothing_is_replaced() {
    let (dir, file) = folder();
    let words = dir.path().join("dictionary.txt");
    for path in [&file, &words] {
        std::fs::write(path, b"\xff").unwrap();
        for n in 1..=aside::MAX_KEPT {
            let n = if n == 1 { String::new() } else { n.to_string() };
            let name = path.file_name().unwrap().to_string_lossy();
            std::fs::write(dir.path().join(format!("{name}.bad{n}")), b"kept").unwrap();
        }
    }
    let mut copy = Copy::start(&file);
    assert!(copy.store.locked());
    assert_eq!(
        copy.notes(),
        ["settings.locked", "settings.dictionary_failed"]
    );
    copy.store.save(&mut copy.settings, &mut copy.storage);
    for path in [&file, &words] {
        assert_eq!(std::fs::read(path).unwrap(), b"\xff", "left alone");
    }
    for name in ["app.ron.bad", "dictionary.txt.bad"] {
        assert_eq!(std::fs::read(dir.path().join(name)).unwrap(), b"kept");
    }
}

#[test]
fn copies_starting_on_one_damaged_file_keep_it_once() {
    for _ in 0..10 {
        let (dir, file) = folder();
        std::fs::write(&file, b"damaged").unwrap();
        let barrier = std::sync::Barrier::new(6);
        let locked = std::thread::scope(|scope| {
            let start = || {
                barrier.wait();
                Store::open(Some(file.clone())).locked()
            };
            let copies: Vec<_> = (0..6).map(|_| scope.spawn(start)).collect();
            copies.into_iter().any(|c| c.join().unwrap())
        });
        assert!(!locked, "a file another copy moved is just gone");
        assert_eq!(files(dir.path(), ".bad"), 1);
        let bad = dir.path().join("app.ron.bad");
        // Whichever name it got: a copy may have held the first for a moment.
        if bad.exists() {
            assert_eq!(std::fs::read(bad).unwrap(), b"damaged");
        }
    }
}

/// Neither file can be written: the user hears of it when the first word
/// is at stake, and once until it works again.
#[test]
fn a_dictionary_that_cannot_be_saved_is_said_once_per_run_of_failures() {
    let (dir, file) = folder();
    std::fs::create_dir(&file).unwrap();
    let mut copy = Copy::start(&file);
    assert!(copy.store.locked());
    copy.store.notes.clear();
    let blocked = block(dir.path());
    copy.add("alpha");
    let failed = [("settings.dictionary_failed", blocked.clone())];
    for _ in 0..2 {
        for expected in [&failed[..], &[]] {
            copy.store.save(&mut copy.settings, &mut copy.storage);
            assert_eq!(copy.store.notes, expected);
            copy.store.notes.clear();
        }
        std::fs::remove_dir(&blocked).unwrap();
        copy.store.save(&mut copy.settings, &mut copy.storage);
        assert!(copy.notes().is_empty());
        assert_eq!(dictionary(&file), "alpha\n");
        std::fs::remove_file(&blocked).unwrap();
        std::fs::create_dir(&blocked).unwrap();
    }
}

/// eframe writes the settings in place, so a crash can cut them short: the
/// words they hold for the dictionary are in a backup too.
#[test]
fn words_the_dictionary_cannot_take_survive_a_cut_settings_file() {
    let (dir, file) = folder();
    write_old(&file, &["alpha"]);
    let blocked = block(dir.path());
    let mut copy = Copy::start(&file);
    copy.add("beta");
    copy.save();
    copy.remove("alpha");
    copy.save();
    std::fs::write(&file, b"{\"sett").unwrap();
    let mut next = Copy::start(&file);
    assert_eq!(next.words(), ["beta"]);
    std::fs::remove_dir(&blocked).unwrap();
    next.save();
    assert_eq!(dictionary(&file), "beta\n");
    assert_eq!(files(dir.path(), "backup"), 0, "no longer needed");
}

/// eframe takes a file it cannot read for an empty one. What was read
/// before it counts then, or defaults would be saved over a good file.
#[test]
fn settings_eframe_failed_to_read_are_not_lost() {
    let (_dir, file) = folder();
    write_old(&file, &[]);
    let mut store = Store::open(Some(file));
    let mut storage = Stored::default();
    let mut settings = store.load(Some(&storage));
    assert_eq!(settings.author, "Ann");
    store.save(&mut settings, &mut storage);
    let saved = storage.get_string(SETTINGS_KEY).unwrap();
    assert_eq!(parse(&saved).unwrap().author, "Ann");
}

/// Without the lock another copy's write could undo this one's, and the
/// missing word would then read as removed.
#[test]
fn without_the_lock_the_settings_keep_the_words() {
    let (dir, file) = folder();
    write_old(&file, &[]);
    let mut copy = Copy::start(&file);
    copy.add("alpha");
    let lock = std::fs::File::create(dir.path().join("dictionary.lock")).unwrap();
    lock.lock().unwrap();
    copy.save();
    assert_eq!(copy.notes(), ["settings.dictionary_failed"]);
    assert_eq!(words_in_settings(&file), ["alpha"]);
    assert!(!dir.path().join("dictionary.txt").exists());
    drop(lock);
    copy.save();
    assert_eq!(dictionary(&file), "alpha\n");
    assert_eq!(words_in_settings(&file), [""; 0]);
}
