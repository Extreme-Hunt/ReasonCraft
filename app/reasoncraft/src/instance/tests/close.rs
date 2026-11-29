//! A close never drops files handed to the window (ruling OI-5).

use super::*;
use super::{app_with_inbox, closing_with_unsaved_work, hand_over, saved};

/// Open what `poll` takes up, as the next frames would.
fn open_waiting(app: &mut ReasonCraftApp) {
    poll(app);
    for action in std::mem::take(&mut app.pending) {
        apply(app, action);
    }
    crate::file_ops::wait_for_opens(app);
}

/// The window stayed open, said why, and now shows `path`.
fn assert_close_stopped(app: &ReasonCraftApp, path: &Path) {
    assert!(!app.close_confirmed());
    assert_eq!(
        app.status_note,
        Some(crate::i18n::t("instance.close_stopped"))
    );
    assert!(app.tabs.iter().any(|t| t.path.as_deref() == Some(path)));
}

fn an_open_export_dialog() -> crate::shell::export_dialog::ExportDialog {
    crate::shell::export_dialog::ExportDialog::page_setup(Default::default())
}

#[test]
fn a_close_behind_an_error_opens_the_waiting_file_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let (mut app, tx) = app_with_inbox();
    app.modal = Some(crate::file_ops::Modal::Error {
        title: "Oops".into(),
        message: "Failed".into(),
    });
    assert!(hand_over(&mut app, &tx, vec![a.clone()]));
    apply(&mut app, Action::CloseWindow);
    assert!(!app.close_confirmed(), "the close waits behind the error");
    apply(&mut app, Action::DismissModal);
    crate::file_ops::poll_saves(&mut app);
    open_waiting(&mut app);
    assert_close_stopped(&app, &a);
}

#[test]
fn a_close_with_the_export_dialog_open_keeps_waiting_files() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let (mut app, tx) = app_with_inbox();
    app.export_dialog = Some(an_open_export_dialog());
    assert!(hand_over(&mut app, &tx, vec![a.clone()]));
    apply(&mut app, Action::CloseWindow);
    assert!(app.export_dialog.is_none());
    open_waiting(&mut app);
    assert_close_stopped(&app, &a);
}

#[test]
fn discarding_unsaved_work_does_not_close_over_waiting_files() {
    use crate::actions::UnsavedChoice;
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let (mut app, tx) = app_with_inbox();
    app.export_dialog = Some(an_open_export_dialog());
    assert!(hand_over(&mut app, &tx, vec![a.clone()]));
    closing_with_unsaved_work(&mut app);
    apply(&mut app, Action::ResolveUnsaved(UnsavedChoice::Discard));
    open_waiting(&mut app);
    assert_close_stopped(&app, &a);
}

#[test]
fn a_close_while_a_handed_over_file_is_read_stays() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let (mut app, tx) = app_with_inbox();
    let hold = crate::jobs::Hold::default();
    app.opens.hold = Some(hold.clone());
    let (taken, was_taken) = mpsc::sync_channel(1);
    tx.send(Handover {
        paths: vec![a.clone()],
        taken,
    })
    .unwrap();
    poll(&mut app);
    for action in std::mem::take(&mut app.pending) {
        apply(&mut app, action);
    }
    assert!(was_taken.try_recv().is_ok());
    assert!(app.opens.pending(), "the file is still being read");
    apply(&mut app, Action::CloseWindow);
    hold.release();
    open_waiting(&mut app);
    assert_close_stopped(&app, &a);
}

#[test]
fn a_close_during_another_open_still_closes() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let mut app = ReasonCraftApp::new_for_test();
    let hold = crate::jobs::Hold::default();
    app.opens.hold = Some(hold.clone());
    apply(&mut app, Action::OpenRecent(a));
    assert!(app.opens.pending());
    apply(&mut app, Action::CloseWindow);
    assert!(app.close_confirmed());
    hold.release();
    crate::file_ops::wait_for_opens(&mut app);
}

/// A window with a file taken and waiting, closing behind running exports.
fn closing_for_exports_with_a_waiting_file(a: &Path) -> ReasonCraftApp {
    let mut app = ReasonCraftApp::new_for_test();
    app.incoming.waiting.push(a.to_path_buf());
    app.modal = Some(crate::file_ops::Modal::ExportsRunning);
    app
}

#[test]
fn quitting_over_running_exports_stays_for_waiting_files() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let mut app = closing_for_exports_with_a_waiting_file(&a);
    apply(&mut app, Action::ResolveClosingExports(true));
    crate::file_ops::wait_for_opens(&mut app);
    assert_close_stopped(&app, &a);
}

#[test]
fn a_close_that_waited_for_exports_stays_for_waiting_files() {
    let dir = tempfile::tempdir().unwrap();
    let a = saved(dir.path(), "a.rcraft", "A");
    let mut app = closing_for_exports_with_a_waiting_file(&a);
    crate::actions::poll_exports(&mut app);
    crate::file_ops::wait_for_opens(&mut app);
    assert_close_stopped(&app, &a);
}
