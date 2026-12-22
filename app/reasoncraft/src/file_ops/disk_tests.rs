//! What the disk is asked, and when: a file changing while it is read is
//! noticed, and what the UI thread does asks nothing.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use reasoncraft_core::{Document, file};

use super::open_job::read_with;
use super::*;

/// Saves another map at `path`, a minute from now.
fn replace_later(path: &Path) {
    file::save(&Document::new("Theirs"), path).unwrap();
    let later = SystemTime::now() + Duration::from_secs(60);
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(later).unwrap();
}

/// The time a tab keeps is that of the content it read, or older: a file
/// changed while it was read counts as changed at the next save.
#[test]
fn a_file_changed_while_it_is_read_has_the_time_from_before() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rcraft");
    file::save(&Document::new("Mine"), &path).unwrap();
    let before = crate::recovery::file_mtime(&path);
    let (_, _, mtime) = read_with(&path, || replace_later(&path)).unwrap();
    assert!(mtime.is_some());
    assert_eq!(mtime, before);
    assert_ne!(mtime, crate::recovery::file_mtime(&path));
}

/// Activating an open file takes its resolved path from the tab. The tab
/// here names a file no disk has, so asking the disk would show.
#[test]
fn activating_an_open_file_asks_nothing_of_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rcraft");
    file::save(&Document::new("A"), &path).unwrap();
    let mut app = ReasonCraftApp::new_for_test();
    open_into_app(&mut app, &path);
    wait_for_opens(&mut app);
    app.tabs.push(DocTab::new());
    app.active = 1;
    let resolved = dir.path().join("elsewhere.rcraft");
    app.tabs[0].resolved_path = Some(resolved.clone());
    app.settings.recent_files.clear();
    open_into_app(&mut app, &path);
    assert_eq!(app.active, 0, "at once, without a read");
    assert_eq!(app.settings.recent_files, [resolved]);
}

/// A tab whose path was never resolved is known by that path only.
#[test]
fn a_tab_without_a_resolved_path_is_not_resolved_to_compare() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rcraft");
    file::save(&Document::new("A"), &path).unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let mut tab = DocTab::new();
    tab.path = Some(dir.path().join("sub").join("..").join("a.rcraft"));
    let resolved = path.canonicalize().unwrap();
    assert!(!open::shows_file(&tab, &path, Some(&resolved)));
    tab.resolved_path = Some(resolved.clone());
    assert!(open::shows_file(&tab, &path, Some(&resolved)));
}
