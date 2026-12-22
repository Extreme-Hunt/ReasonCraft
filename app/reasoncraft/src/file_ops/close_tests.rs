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
