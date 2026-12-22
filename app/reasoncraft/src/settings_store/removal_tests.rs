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

/// Stopped between writing the removal down and writing the dictionary
/// (or with a dictionary that cannot be written).
#[test]
fn a_removal_written_down_counts_for_the_dictionary_too() {
    let (dir, file) = folder();
    write_old(&file, &[]);
    std::fs::write(dir.path().join("dictionary.txt"), "alpha\nbeta\n").unwrap();
    std::fs::write(dir.path().join("dictionary.removed.txt"), "alpha\n").unwrap();
    assert_eq!(Copy::start(&file).words(), ["beta"]);
    assert_eq!(dictionary(&file), "beta\n");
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
