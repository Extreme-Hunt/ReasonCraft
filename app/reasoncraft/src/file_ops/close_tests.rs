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
        None => None,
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
    // B is being written; the window still takes edits.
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
/// started later are held by the second hold.
fn saving_b(dir: &std::path::Path) -> (ReasonCraftApp, FakeDialogs, Hold, Hold) {
    let (mut app, hold_b) = two_tabs(dir);
    let fake = FakeDialogs::default();
    fake.set_save(dir.join("b.rcraft"));
    app.dialogs = Box::new(fake.clone());
    apply(&mut app, Action::CloseWindow);
    answer(&mut app, UnsavedChoice::Discard);
    answer(&mut app, UnsavedChoice::Save);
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

/// A save that fails ends the close, whether it fails after the close's
/// own save, with it, or behind the close's next question.
#[test]
fn a_failed_save_stops_the_close_and_shows_its_error() {
    for case in ["after", "together", "behind a question"] {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, fake, hold_b, hold_a) = saving_b(dir.path());
        fake.set_save(dir.path().join("missing").join("a.rcraft"));
        apply(&mut app, Action::Save);
        match case {
            "after" => finish_b(&mut app, &hold_b),
            "together" => {}
            _ => {
                app.tabs.push(DocTab::new());
                edit(&mut app, 2, "C");
                finish_b(&mut app, &hold_b);
                assert_eq!(asked(&app), Some(2));
            }
        }
        hold_b.release();
        hold_a.release();
        wait_for_saves(&mut app);
        if case == "behind a question" {
            answer(&mut app, UnsavedChoice::Discard);
            poll_saves(&mut app);
        }
        assert!(!app.close_confirmed(), "{case}");
        assert!(
            matches!(app.modal, Some(Modal::Error { .. })),
            "{case}: {:?}",
            app.modal
        );
        apply(&mut app, Action::DismissModal);
        poll_saves(&mut app);
        assert!(!app.close_confirmed(), "{case}: the close is over");
        assert!(!window_closing(&app), "{case}");
    }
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
