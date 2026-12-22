//! Recovery copies whose metadata is odd, damaged or gone, and a worker
//! that panics or is gone: no map is left out of autosave or the offer.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use reasoncraft_core::{Document, Package, Uuid};

use super::tests::{entries, meta, write};
use super::{RecoveryMeta, RecoveryStore};

fn open(dir: &tempfile::TempDir) -> RecoveryStore {
    RecoveryStore::open(dir.path().to_path_buf()).unwrap()
}

/// An absolute path that is not valid Unicode.
fn odd_path() -> PathBuf {
    #[cfg(windows)]
    let name = {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x62])
    };
    #[cfg(unix)]
    let name = {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(vec![0x61, 0xFF, 0x62])
    };
    std::env::temp_dir().join(name)
}

#[test]
fn an_odd_path_and_an_old_time_are_kept_exactly() {
    let before_1970 = SystemTime::UNIX_EPOCH - Duration::from_millis(86_400_500);
    let after = SystemTime::UNIX_EPOCH + Duration::from_millis(1_500);
    let plain = std::env::temp_dir().join("a.rcraft");
    for (original, original_mtime) in [
        (odd_path(), before_1970),
        (odd_path(), after),
        (plain.clone(), before_1970),
        (plain, after),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let meta = RecoveryMeta {
            original: Some(original),
            original_mtime: Some(original_mtime),
            ..meta("Robots")
        };
        let a = open(&dir);
        let pkg = Package::new(Document::new("Robots"));
        a.write(Uuid::new_v4(), pkg, meta.clone());
        a.wait_idle();
        assert_eq!(a.failed_writes(), []);
        drop(a);
        let found = open(&dir).orphaned();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].meta, meta);
    }
}

#[test]
fn a_copy_without_readable_metadata_is_offered_under_a_fallback_title() {
    for damage in [None, Some(&b"{\"title\": \"Rob"[..]), Some(&b""[..])] {
        let dir = tempfile::tempdir().unwrap();
        let a = open(&dir);
        let key = write(&a, "Robots");
        let json = a.session_dir().join(format!("{key}.json"));
        drop(a);
        match damage {
            Some(bytes) => std::fs::write(&json, bytes).unwrap(),
            None => std::fs::remove_file(&json).unwrap(),
        }
        let b = open(&dir);
        let found = b.orphaned();
        assert_eq!(found.len(), 1, "{damage:?}");
        assert_eq!(found[0].tab_key, key);
        assert_eq!(found[0].meta.title, crate::i18n::t("recovery.no_title"));
        assert!(found[0].meta_lost);
        assert_eq!(found[0].meta.original, None);
        // When it was written comes from the copy itself.
        let age = jiff::Timestamp::now().duration_since(found[0].meta.saved_at);
        assert!(age.as_secs().abs() < 600, "{age:?}");
        // Discarded, it goes for good.
        b.discard(&found[0]);
        b.release(found);
        b.wait_idle();
        assert_eq!(entries(dir.path()), 1, "only B's own session");
    }
}

/// A crash between removing the two files of a copy leaves its metadata:
/// that offers nothing, and does not keep the folder either.
#[test]
fn metadata_without_a_copy_is_tidied() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(&dir);
    let key = write(&a, "Robots");
    let folder = a.session_dir();
    drop(a);
    std::fs::remove_file(folder.join(format!("{key}.rcraft"))).unwrap();
    let b = open(&dir);
    assert!(b.orphaned().is_empty());
    assert!(!folder.exists());
}

#[test]
fn a_panic_in_a_write_is_reported_and_autosave_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    let key = Uuid::new_v4();
    let pkg = || Package::new(Document::new("Robots"));
    store.set_panic_writes(true);
    store.write(key, pkg(), meta("Robots"));
    store.wait_idle();
    assert!(!store.busy(), "nothing is left pending");
    let failures = store.failed_writes();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].tab_key, key);
    assert!(store.failing());
    store.set_panic_writes(false);
    store.write(key, pkg(), meta("Robots"));
    store.wait_idle();
    assert!(store.failed_writes().is_empty());
    assert!(!store.failing());
    assert_eq!(entries(&store.session_dir()), 3, "lock, copy and meta");
}

#[test]
fn a_write_that_cannot_be_sent_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir);
    store.lose_worker();
    let key = Uuid::new_v4();
    store.write(key, Package::new(Document::new("Robots")), meta("Robots"));
    assert!(!store.busy());
    let failures = store.failed_writes();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].tab_key, key);
    assert!(store.failing());
}

/// An exit removes each copy before its metadata, so one cut short leaves
/// no copy without metadata, which would be offered. Here the copy cannot
/// be deleted (it is a folder): its metadata must still be there.
#[test]
fn an_exit_removes_the_copies_before_their_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let store = open(&dir);
    let key = write(&store, "Robots");
    let folder = store.session_dir();
    let copy = folder.join(format!("{key}.rcraft"));
    std::fs::remove_file(&copy).unwrap();
    std::fs::create_dir(&copy).unwrap();
    store.shutdown(&[]);
    assert!(folder.join(format!("{key}.json")).is_file());
    assert!(folder.join("session.lock").is_file());
}
