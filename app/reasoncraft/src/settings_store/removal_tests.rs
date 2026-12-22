//! A word removed from the personal dictionary stays removed, whatever
//! still lists it; one added again stays.

use super::tests::{Copy, dictionary, folder, words_in_settings, write_old};

impl Copy {
    /// What the settings page's Remove does.
    fn remove_now(&mut self, word: &str) {
        let words = [word.to_owned()];
        self.store.remove_words(&mut self.settings, &words);
    }

    /// What Add to dictionary does.
    fn add_now(&mut self, word: &str) {
        self.store.word_added(word);
        self.add(word);
    }
}

#[test]
fn a_removal_survives_a_crash_before_the_settings_are_saved() {
    let (dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut copy = Copy::start(&file);
    copy.remove_now("alpha");
    assert_eq!(copy.words(), ["beta"]);
    assert_eq!(dictionary(&file), "beta\n", "on disk at once");
    drop(copy);
    assert_eq!(words_in_settings(&file), ["alpha", "beta"], "not saved");
    // As often as it starts without saving.
    for _ in 0..2 {
        assert_eq!(Copy::start(&file).words(), ["beta"]);
    }
    let mut copy = Copy::start(&file);
    copy.save();
    assert_eq!(copy.words(), ["beta"]);
    // Nothing lists it now, so the next start forgets the removal, and an
    // older version can add the word again.
    let removed = dir.path().join("dictionary.removed.txt");
    assert!(removed.exists());
    assert_eq!(Copy::start(&file).words(), ["beta"]);
    assert!(!removed.exists());
    write_old(&file, &["alpha"]);
    assert_eq!(Copy::start(&file).words(), ["beta", "alpha"]);
}

/// The list of removals says nothing about the dictionary's own file: a
/// word there was typed back, by hand while the app was closed.
#[test]
fn a_removed_word_typed_back_into_the_file_counts() {
    let (dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    Copy::start(&file).remove_now("alpha");
    let path = dir.path().join("dictionary.txt");
    std::fs::write(&path, "beta\nalpha\n").unwrap();
    assert_eq!(Copy::start(&file).words(), ["beta", "alpha"]);
    // It is no longer removed, also when the file goes missing.
    assert!(!dir.path().join("dictionary.removed.txt").exists());
    std::fs::remove_file(&path).unwrap();
    assert_eq!(Copy::start(&file).words(), ["alpha", "beta"]);
}

#[test]
fn the_backup_does_not_bring_a_removed_word_back() {
    let (dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let blocked = dir.path().join("dictionary.txt");
    std::fs::create_dir(&blocked).unwrap();
    let mut stale = Copy::start(&file);
    let mut copy = Copy::start(&file);
    copy.remove_now("alpha");
    assert_eq!(copy.words(), ["beta"]);
    // Another copy that still has the word writes its backup last.
    stale.add("gamma");
    let backup = dir.path().join("dictionary.backup.txt");
    std::fs::write(&backup, "alpha\nbeta\n").unwrap();
    std::fs::remove_dir(&blocked).unwrap();
    drop(copy);
    assert_eq!(Copy::start(&file).words(), ["beta"]);
    // It had never seen the dictionary's file, so its words look new.
    stale.save();
    assert_eq!(stale.words(), ["beta", "gamma"]);
    assert_eq!(dictionary(&file), "beta\ngamma\n");
}

#[test]
fn another_running_copy_does_not_bring_a_removed_word_back() {
    let (_dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut a = Copy::start(&file);
    let mut b = Copy::start(&file);
    a.remove_now("alpha");
    b.add_now("gamma");
    b.save();
    assert_eq!(b.words(), ["beta", "gamma"]);
    a.save();
    assert_eq!(a.words(), ["beta", "gamma"]);
    // An older version still running writes the word into the settings.
    write_old(&file, &["alpha"]);
    a.save();
    assert_eq!(a.words(), ["beta", "gamma"]);
    assert_eq!(Copy::start(&file).words(), ["beta", "gamma"]);
}

#[test]
fn a_removed_word_can_be_added_again() {
    let (_dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut a = Copy::start(&file);
    let mut b = Copy::start(&file);
    a.remove_now("alpha");
    a.add_now("alpha");
    a.save();
    assert_eq!(Copy::start(&file).words(), ["beta", "alpha"]);
    // Also in another copy than the one that removed it.
    a.remove_now("beta");
    b.save();
    assert_eq!(b.words(), ["alpha"]);
    b.add_now("beta");
    b.save();
    a.save();
    for words in [a.words(), b.words(), Copy::start(&file).words()] {
        assert_eq!(words, ["alpha", "beta"]);
    }
}

/// Without a way to write the removal down, no other word is lost and the
/// user is told.
#[test]
fn a_removal_that_cannot_be_written_down_costs_no_other_word() {
    let (dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut copy = Copy::start(&file);
    copy.save();
    let blocked = dir.path().join("dictionary.removed.txt");
    std::fs::create_dir(&blocked).unwrap();
    copy.remove_now("alpha");
    copy.add_now("gamma");
    copy.save();
    assert_eq!(copy.words(), ["beta", "gamma"]);
    assert_eq!(copy.notes(), ["settings.dictionary_failed"]);
    assert_eq!(words_in_settings(&file), ["beta", "gamma"]);
    std::fs::remove_dir(&blocked).unwrap();
    copy.save();
    assert_eq!(Copy::start(&file).words(), ["beta", "gamma"]);
}

/// Nothing that keeps the removals from being rewritten costs a word added
/// again: a start brings it back, whatever the last run could not write.
#[test]
fn a_word_added_again_survives_an_exit_that_could_not_write_it() {
    for blocker in [
        "dictionary.lock",
        "dictionary.removed.txt",
        "dictionary.txt",
    ] {
        for unblock_first in [true, false] {
            let (dir, file) = folder();
            write_old(&file, &["alpha", "beta"]);
            let mut copy = Copy::start(&file);
            copy.remove_now("alpha");
            let path = dir.path().join(blocker);
            let was = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            std::fs::create_dir(&path).unwrap();
            copy.add_now("alpha");
            copy.save();
            assert_eq!(copy.notes(), ["settings.dictionary_failed"], "{blocker}");
            drop(copy);
            if !unblock_first {
                let has = Copy::start(&file).words().contains(&"alpha".to_owned());
                assert!(has, "{blocker}: while blocked");
            }
            std::fs::remove_dir(&path).unwrap();
            std::fs::write(&path, was).unwrap();
            let mut copy = Copy::start(&file);
            let mut words = copy.words().to_vec();
            words.sort();
            assert_eq!(words, ["alpha", "beta"], "{blocker}");
            copy.save();
            assert!(dictionary(&file).contains("alpha"));
            assert!(!dir.path().join("dictionary.added.txt").exists());
            // Removing it for good works as before.
            copy.remove_now("alpha");
            assert_eq!(Copy::start(&file).words(), ["beta"]);
        }
    }
}

/// The copy that can write takes over what another could not, and the
/// last thing the user did with a word counts.
#[test]
fn a_word_added_again_reaches_the_other_copies() {
    let (dir, file) = folder();
    write_old(&file, &["alpha", "beta"]);
    let mut a = Copy::start(&file);
    let mut b = Copy::start(&file);
    a.remove_now("alpha");
    let lock = dir.path().join("dictionary.lock");
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap();
    a.add_now("alpha");
    a.add_now("gamma");
    a.save();
    a.remove_now("gamma");
    // An exit saves; after a crash here "gamma" would come back, as its
    // removal could not be written.
    a.save();
    std::fs::remove_dir(&lock).unwrap();
    drop(a);
    b.save();
    assert_eq!(b.words(), ["beta", "alpha"]);
    assert_eq!(dictionary(&file), "beta\nalpha\n");
}
