//! Restoring a document whose file is open already, and how a restored map
//! first shows.

use crate::common::{harness, settle};
use reasoncraft::actions::{self, Action};
use reasoncraft::file_ops::{open_into_app, open_paths, wait_for_opens};
use reasoncraft::recovery::RecoveryChoice;

use super::*;

#[test]
fn restore_takes_the_place_of_its_open_file() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    let path = docs.path().join("robots.rcraft");
    crash_with_edited_file(rec.path(), &path);
    let mut app = app_with_recovery(rec.path());
    // Opened from the command line (the prompt waits until it landed),
    // then a new tab, then the prompt shows.
    open_paths(&mut app, [path.clone().into_os_string()]);
    wait_for_opens(&mut app);
    actions::apply(&mut app, Action::New);
    recovery::tick(&mut app, 0.0);
    assert_eq!(app.tabs.len(), 2);
    actions::apply(
        &mut app,
        Action::ResolveRecovery(RecoveryChoice::RestoreAll),
    );
    wait(&mut app);
    assert_eq!(app.tabs.len(), 2, "no second tab for the same file");
    assert_eq!(app.active, 0);
    let tab = app.active_tab();
    assert_eq!(tab.path.as_deref(), Some(path.as_path()));
    assert_eq!(tab.doc.boxes[&tab.doc.root].text, "Edited");
    assert!(tab.recovered_from.is_some());
}

#[test]
fn a_restored_copy_that_was_cut_opens_as_an_unsaved_copy() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    let path = docs.path().join("long.rcraft");
    file::save(&reasoncraft_core::Document::new("Saved"), &path).unwrap();
    let mut app = app_with_recovery(rec.path());
    open_into_app(&mut app, &path);
    wait_for_opens(&mut app);
    assert_eq!(app.tabs[0].path.as_deref(), Some(path.as_path()));
    // More text than opening keeps: the map cannot be saved, but its
    // recovery copy is written all the same.
    let big = "word ".repeat(10_000);
    app.tabs[0]
        .edit(|d| {
            for _ in 0..161 {
                d.add_snippet(&big);
            }
            Ok::<_, reasoncraft_core::EditError>(())
        })
        .unwrap();
    autosave(&mut app, 0.0);
    drop(app);

    let mut app = app_with_recovery(rec.path());
    actions::apply(
        &mut app,
        Action::ResolveRecovery(RecoveryChoice::RestoreAll),
    );
    wait(&mut app);
    let tab = app.active_tab();
    assert_eq!(tab.path, None, "a save never overwrites the file unasked");
    assert!(tab.is_dirty());
    let notes: Vec<_> = app.lasting_notes.iter().map(|n| n.text.clone()).collect();
    let cut = reasoncraft::i18n::t("status.open_cut");
    assert_eq!(notes, [format!("long: {cut}")]);
    assert_eq!(super::root_text(&path), "Saved");
}

#[test]
fn a_restored_copy_is_not_replaced_by_a_late_open() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    let path = docs.path().join("robots.rcraft");
    crash_with_edited_file(rec.path(), &path);
    let mut app = app_with_recovery(rec.path());
    // The file is still being read when its copy is restored.
    let hold = reasoncraft::jobs::Hold::default();
    app.opens.hold = Some(hold.clone());
    open_into_app(&mut app, &path);
    actions::apply(
        &mut app,
        Action::ResolveRecovery(RecoveryChoice::RestoreAll),
    );
    wait(&mut app);
    hold.release();
    wait_for_opens(&mut app);
    assert!(!app.opens.pending());
    assert_eq!(app.tabs.len(), 1, "the open shows the restored tab");
    let tab = app.active_tab();
    assert_eq!(tab.doc.boxes[&tab.doc.root].text, "Edited");
    assert!(tab.recovered_from.is_some());
    assert!(tab.has_unsaved_work());
}

#[test]
fn the_recovery_prompt_waits_for_command_line_opens() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    crash_with_edited_file(rec.path(), &docs.path().join("robots.rcraft"));
    let other = docs.path().join("other.rcraft");
    file::save(&reasoncraft_core::Document::new("Other"), &other).unwrap();
    let mut app = app_with_recovery(rec.path());
    let hold = reasoncraft::jobs::Hold::default();
    app.opens.hold = Some(hold.clone());
    open_paths(&mut app, [other.clone().into_os_string()]);
    recovery::tick(&mut app, 0.0);
    assert!(
        app.modal.is_none(),
        "the prompt waits while the file is read"
    );
    hold.release();
    wait_for_opens(&mut app);
    assert_eq!(app.active_tab().path.as_deref(), Some(other.as_path()));
    recovery::tick(&mut app, 0.0);
    assert_eq!(offered(&app).len(), 1);
}

/// A note shown at start (the recovery folder, the profile variable) is
/// not wiped by what opening a file says: the open's note follows it.
#[test]
fn an_open_note_follows_the_startup_note() {
    let docs = tempfile::tempdir().unwrap();
    let path = docs.path().join("huge.rcraft");
    let mut doc = reasoncraft_core::Document::new("");
    // Saved unchecked, as a hostile file would hold it: opening cuts it.
    doc.boxes[&doc.root].text = "x".repeat(reasoncraft_core::MAX_BOX_CHARS + 1);
    file::save(&doc, &path).unwrap();
    let mut app = reasoncraft::ReasonCraftApp::new_for_test();
    app.status_note = Some("Startup note.".into());
    let taken = docs.path().join("taken");
    std::fs::write(&taken, "").unwrap();
    app.lasting_notes = app_with_recovery(&taken).lasting_notes;
    open_paths(&mut app, [path.into_os_string()]);
    wait_for_opens(&mut app);
    let notes: Vec<_> = app.lasting_notes.iter().map(|n| n.text.clone()).collect();
    let off = reasoncraft::i18n::t("recovery.unavailable");
    let cut = reasoncraft::i18n::t("status.open_cut");
    assert_eq!(notes, [off, format!("huge.rcraft: {cut}")]);
    assert_eq!(app.status_note.as_deref(), Some("Startup note."));
}

/// Restoring reads the copy and resolves its file's path on a worker, as
/// either may be on a disk that does not answer; the tab lands later.
#[test]
fn restoring_happens_off_the_ui_thread() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    let path = docs.path().join("robots.rcraft");
    crash_with_edited_file(rec.path(), &path);
    let mut app = app_with_recovery(rec.path());
    let orphan = offered(&app)[0].package.clone();
    actions::apply(
        &mut app,
        Action::ResolveRecovery(RecoveryChoice::RestoreAll),
    );
    assert!(app.background_busy());
    assert_eq!(app.active_tab().path, None, "nothing landed yet");
    // Another start meanwhile is not offered the copy.
    assert!(app_with_recovery(rec.path()).modal.is_none());
    assert!(orphan.is_file());
    recovery::wait_for_restore(&mut app);
    let tab = app.active_tab();
    assert_eq!(tab.path.as_deref(), Some(path.as_path()));
    assert_eq!(tab.resolved_path, path.canonicalize().ok());
}

/// Quitting before the restored maps landed loses nothing: the next start
/// offers them again.
#[test]
fn a_close_during_a_restore_leaves_the_copies() {
    let rec = tempfile::tempdir().unwrap();
    let docs = tempfile::tempdir().unwrap();
    crash_with_edited_file(rec.path(), &docs.path().join("robots.rcraft"));
    let mut app = app_with_recovery(rec.path());
    actions::apply(
        &mut app,
        Action::ResolveRecovery(RecoveryChoice::RestoreAll),
    );
    actions::apply(&mut app, Action::CloseWindow);
    assert!(app.close_confirmed());
    recovery::wait_for_restore(&mut app);
    drop(app);
    assert_eq!(offered(&app_with_recovery(rec.path())).len(), 1);
}

/// A restored map opens as any other: a large one readable, at its claim.
#[test]
fn a_large_restored_map_opens_readable() {
    let rec = tempfile::tempdir().unwrap();
    let mut app = app_with_recovery(rec.path());
    let doc = reasoncraft_core::fixtures::sample_iot_like(60);
    app.tabs[0] = reasoncraft::doc_tab::DocTab::from_document(doc);
    set_claim(&mut app, "Edited");
    autosave(&mut app, 0.0);
    drop(app);
    let mut h = harness(app_with_recovery(rec.path()));
    h.state_mut()
        .push(Action::ResolveRecovery(RecoveryChoice::RestoreAll));
    h.run_steps(2);
    settle(&mut h);
    let tab = h.state().active_tab();
    assert_eq!(tab.doc.boxes[&tab.doc.root].text, "Edited");
    assert_eq!(tab.camera.zoom, 0.75);
}
