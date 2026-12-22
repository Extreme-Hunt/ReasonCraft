//! Closing the window with several tabs: whatever changes while a later
//! tab is saved or asked about, no tab's unsaved work goes unasked.

use super::*;
use crate::actions::{Action, apply};
use crate::jobs::Hold;

/// Tabs A and B, both with unsaved work, and a folder B can be saved in,
/// its save held back.
fn two_tabs(dir: &std::path::Path) -> (ReasonCraftApp, Hold) {
    let fake = FakeDialogs::default();
    fake.set_save(dir.join("b.rcraft"));
    let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake));
    let hold = Hold::default();
    app.saves.hold = Some(hold.clone());
    app.tabs = vec![DocTab::new(), DocTab::new()];
    edit(&mut app, 0, "A");
    edit(&mut app, 1, "B");
    (app, hold)
}

fn edit(app: &mut ReasonCraftApp, i: usize, text: &str) {
    app.tabs[i].edit(|d| d.set_text(d.root, text)).unwrap();
}

/// The tab the window close asks about, if it asks.
fn asked(app: &ReasonCraftApp) -> Option<usize> {
    match app.modal {
        Some(Modal::Unsaved {
            tab, window: true, ..
        }) => tab_index(app, tab),
        None | Some(Modal::WorkRunning) => None,
        ref other => panic!("not a close prompt: {other:?}"),
    }
}

fn answer(app: &mut ReasonCraftApp, choice: UnsavedChoice) {
    apply(app, Action::ResolveUnsaved(choice));
}

#[test]
fn an_earlier_tab_edited_while_a_later_one_is_saved_is_asked_about() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, hold) = two_tabs(dir.path());
    app.tabs[0].history.mark_saved();
    apply(&mut app, Action::CloseWindow);
    assert_eq!(asked(&app), Some(1));
    answer(&mut app, UnsavedChoice::Save);
    // Changed while B is being written.
    edit(&mut app, 0, "A, later");
    hold.release();
    wait_for_saves(&mut app);
    assert!(!app.close_confirmed(), "the edit would be lost");
    assert_eq!(asked(&app), Some(0));
    answer(&mut app, UnsavedChoice::Discard);
    assert!(app.close_confirmed());
}

#[test]
fn a_discarded_tab_is_asked_about_again_only_when_it_changed() {
    for changed in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, hold) = two_tabs(dir.path());
        apply(&mut app, Action::CloseWindow);
        assert_eq!(asked(&app), Some(0));
        answer(&mut app, UnsavedChoice::Discard);
        assert_eq!(asked(&app), Some(1));
        answer(&mut app, UnsavedChoice::Save);
        if changed {
            edit(&mut app, 0, "A, later");
        }
        hold.release();
        wait_for_saves(&mut app);
        assert_eq!(app.close_confirmed(), !changed);
        assert_eq!(asked(&app), changed.then_some(0));
    }
}

/// Discarding answers for one close: after a cancel, the next close asks
/// about the tab again.
#[test]
fn a_cancelled_close_forgets_what_was_discarded() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _hold) = two_tabs(dir.path());
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Discard);
    assert_eq!(asked(&app), Some(1));
    answer(&mut app, UnsavedChoice::Cancel);
    assert_eq!(asked(&app), None);
    apply(&mut app, Action::CloseWindow);
    assert_eq!(asked(&app), Some(0));
}

/// Two tabs of which the window close is saving B, held back; saves
/// started later are held by the second hold. The close waits.
fn saving_b(dir: &std::path::Path) -> (ReasonCraftApp, FakeDialogs, Hold, Hold) {
    let (mut app, hold_b) = two_tabs(dir);
    let fake = FakeDialogs::default();
    fake.set_save(dir.join("b.rcraft"));
    app.dialogs = Box::new(fake.clone());
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Discard);
    answer(&mut app, UnsavedChoice::Save);
    assert_eq!(app.modal, Some(Modal::WorkRunning));
    let hold_a = Hold::default();
    app.saves.hold = Some(hold_a.clone());
    apply(&mut app, Action::ActivateTab(0));
    (app, fake, hold_b, hold_a)
}

/// Let B's save end and be picked up, while A's is still held.
fn finish_b(app: &mut ReasonCraftApp, hold_b: &Hold) {
    hold_b.release();
    let start = std::time::Instant::now();
    while app.tabs[1].has_unsaved_work() {
        assert!(start.elapsed().as_secs() < 60, "B's save hangs");
        poll_saves(app);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn a_close_waits_for_a_save_of_a_discarded_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, fake, hold_b, hold_a) = saving_b(dir.path());
    let a = dir.path().join("a.rcraft");
    fake.set_save(a.clone());
    apply(&mut app, Action::Save);
    finish_b(&mut app, &hold_b);
    assert!(!app.close_confirmed(), "A is still being written");
    assert!(window_closing(&app));
    assert_eq!(asked(&app), None);
    hold_a.release();
    wait_for_saves(&mut app);
    assert!(app.close_confirmed());
    assert!(a.is_file());
}

#[test]
fn a_close_waits_for_a_save_as_of_a_clean_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, fake, hold_b, hold_a) = saving_b(dir.path());
    app.tabs[0].history.mark_saved();
    let copy = dir.path().join("copy.rcraft");
    fake.set_save(copy.clone());
    apply(&mut app, Action::SaveAs);
    finish_b(&mut app, &hold_b);
    assert!(!app.close_confirmed(), "the copy is still being written");
    hold_a.release();
    wait_for_saves(&mut app);
    assert!(app.close_confirmed());
    assert!(copy.is_file());
}

/// A save that fails ends the close and shows its error in place of the
/// waiting dialog, whether it fails after the close's own save or with it.
#[test]
fn a_failed_save_stops_the_close_and_shows_its_error() {
    for together in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, fake, hold_b, hold_a) = saving_b(dir.path());
        fake.set_save(dir.path().join("missing").join("a.rcraft"));
        apply(&mut app, Action::Save);
        if !together {
            finish_b(&mut app, &hold_b);
        }
        hold_b.release();
        hold_a.release();
        wait_for_saves(&mut app);
        assert_the_error_ended_the_close(&mut app);
    }
}

/// The same for a save that fails while the close asks its next question.
#[test]
fn a_save_that_fails_behind_a_question_stops_the_close() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeDialogs::default();
    fake.set_save(dir.path().join("missing").join("a.rcraft"));
    let (mut app, hold) = two_tabs(dir.path());
    app.dialogs = Box::new(fake);
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Save);
    assert_eq!(asked(&app), Some(1), "no need to wait for A to ask about B");
    hold.release();
    wait_for_saves(&mut app);
    answer(&mut app, UnsavedChoice::Discard);
    poll_saves(&mut app);
    assert_the_error_ended_the_close(&mut app);
}

fn assert_the_error_ended_the_close(app: &mut ReasonCraftApp) {
    assert!(!app.close_confirmed());
    assert!(
        matches!(app.modal, Some(Modal::Error { .. })),
        "{:?}",
        app.modal
    );
    apply(app, Action::DismissModal);
    poll_saves(app);
    assert!(!app.close_confirmed(), "the close is over");
    assert!(!window_closing(app));
}

/// One tab whose save, started before the close was asked for, outlasts
/// the time the close waits for it on the UI thread.
fn closing_over_a_save(dir: &std::path::Path) -> (ReasonCraftApp, Hold) {
    let (mut app, hold) = two_tabs(dir);
    app.start_recovery(Some(dir.join("recovery")));
    app.tabs[1].history.mark_saved();
    apply(&mut app, Action::Save);
    apply(&mut app, Action::CloseWindow);
    assert_eq!(app.modal, Some(Modal::WorkRunning));
    assert!(!app.close_confirmed());
    (app, hold)
}

#[test]
fn a_close_over_a_running_save_waits_in_a_dialog_and_goes_on_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, hold) = closing_over_a_save(dir.path());
    hold.release();
    wait_for_saves(&mut app);
    assert!(app.close_confirmed());
    assert!(dir.path().join("b.rcraft").is_file());
}

#[test]
fn cancelling_the_wait_keeps_the_window_and_the_save() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, hold) = closing_over_a_save(dir.path());
    apply(&mut app, Action::ResolveClosingWork(false));
    assert_eq!(app.modal, None);
    assert!(app.saves.busy());
    hold.release();
    wait_for_saves(&mut app);
    assert!(!app.close_confirmed());
    assert!(!app.tabs[0].is_dirty(), "the save went on");
}

#[test]
fn quitting_over_a_running_save_leaves_its_recovery_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, hold) = closing_over_a_save(dir.path());
    // Another tab's copy goes, as at any normal exit.
    app.tabs[1].edit(|d| d.set_text(d.root, "Gone")).unwrap();
    app.tabs[1].discarded_revision = Some(app.tabs[1].revision());
    let store = app.recovery.as_ref().unwrap();
    crate::recovery::autosave_tab(store, &mut app.tabs[1], None);
    apply(&mut app, Action::ResolveClosingWork(true));
    assert!(app.close_confirmed());
    // The next start offers what was not written yet.
    let next = ReasonCraftApp::new_for_test_with_recovery(dir.path().join("recovery"));
    let Some(Modal::Recover(docs)) = &next.modal else {
        panic!("nothing offered: {:?}", next.modal);
    };
    assert_eq!(docs.len(), 1);
    let pkg = reasoncraft_core::file::open_package(&docs[0].package).unwrap();
    assert_eq!(pkg.doc.boxes[&pkg.doc.root].text, "A");
    hold.release();
}

/// A second close request changes nothing about the close under way.
#[test]
fn a_second_close_request_keeps_what_was_discarded() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _hold) = two_tabs(dir.path());
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Discard);
    assert_eq!(asked(&app), Some(1));
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Discard);
    assert!(app.close_confirmed(), "{:?}", app.modal);
}

/// The tab the window close starts from can close in the same moment: its
/// own close, by Save, waited for a dialog that the window close clears.
#[test]
fn a_window_close_outlives_the_close_of_its_first_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, hold) = two_tabs(dir.path());
    apply(&mut app, Action::CloseTab(0));
    answer(&mut app, UnsavedChoice::Save);
    apply(&mut app, Action::OpenPageSetup);
    assert!(app.export_dialog.is_some());
    hold.release();
    app.saves.window_close_wait = Some(std::time::Duration::from_secs(60));
    apply(&mut app, Action::CloseWindow);
    assert_eq!(app.tabs.len(), 1, "the first tab was saved and closed");
    assert_eq!(asked(&app), Some(0), "the close goes on with the other");
    answer(&mut app, UnsavedChoice::Discard);
    assert!(app.close_confirmed());
}
