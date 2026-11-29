//! Opening reads the file on a worker: the window keeps drawing and says
//! "Opening…", and the file lands in a tab only while no dialog is open
//! (a dialog acts on the active tab, which landing a file changes).

use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::Action;
use reasoncraft::export::ExportFormat;
use reasoncraft::file_ops::{FakeDialogs, Modal, open_into_app};
use reasoncraft::i18n::t;
use reasoncraft::jobs::Hold;
use reasoncraft_core::{Document, file};

use crate::common::{self, H};

/// A saved map at `dir/name` whose claim is `text`.
fn saved(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    file::save(&Document::new(text), &path).unwrap();
    path
}

/// A harness whose opens wait for the returned hold.
fn held(fake: &FakeDialogs) -> (H, Hold) {
    let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake.clone()));
    let hold = Hold::default();
    app.opens.hold = Some(hold.clone());
    (common::harness(app), hold)
}

fn root_text(app: &ReasonCraftApp, i: usize) -> &str {
    let doc = &app.tabs[i].doc;
    &doc.boxes[&doc.root].text
}

fn error_title(app: &ReasonCraftApp) -> String {
    match &app.modal {
        Some(Modal::Error { title, .. }) => title.clone(),
        other => panic!("expected an error, got {other:?}"),
    }
}

#[test]
fn opening_shows_status_and_keeps_the_window_live() {
    let dir = tempfile::tempdir().unwrap();
    let path = saved(dir.path(), "slow.rcraft", "Slow");
    let fake = FakeDialogs::default();
    let (mut h, hold) = held(&fake);
    fake.set_open(path.clone());
    h.state_mut().push(Action::Open);
    // Frames go on while the file is read (none waits for it).
    for _ in 0..3 {
        let frame = std::time::Instant::now();
        h.step();
        assert!(frame.elapsed() < common::FRAME_LIMIT, "a frame blocked");
    }
    assert!(h.state().opens.busy());
    assert!(h.state().background_busy());
    assert_eq!(h.state().tabs[0].path, None, "not landed yet");
    h.get_by_label(&t("status.opening"));
    hold.release();
    common::settle(&mut h);
    assert_eq!(h.state().tabs.len(), 1, "the untouched tab is reused");
    assert_eq!(h.state().tabs[0].path.as_deref(), Some(path.as_path()));
    assert_eq!(root_text(h.state(), 0), "Slow");
    assert!(!h.state().opens.pending());
    assert!(h.query_by_label(&t("status.opening")).is_none());
}

#[test]
fn opening_the_same_file_twice_gives_one_tab() {
    let dir = tempfile::tempdir().unwrap();
    let path = saved(dir.path(), "twice.rcraft", "Twice");
    let fake = FakeDialogs::default();
    let (mut h, hold) = held(&fake);
    // The same path twice while it is read, then another spelling of it.
    for p in [
        path.clone(),
        path.clone(),
        dir.path().join(".").join("twice.rcraft"),
    ] {
        fake.set_open(p);
        h.state_mut().push(Action::Open);
        h.step();
    }
    hold.release();
    common::settle(&mut h);
    assert_eq!(h.state().tabs.len(), 1);
    assert_eq!(h.state().tabs[0].path.as_deref(), Some(path.as_path()));
    assert!(h.state().modal.is_none());
    assert!(!h.state().opens.pending());
}

#[test]
fn an_open_error_waits_behind_a_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeDialogs::default();
    let mut h = common::harness(ReasonCraftApp::new_for_test_with(Box::new(fake.clone())));
    fake.set_open(dir.path().join("first.rcraft"));
    h.state_mut().push(Action::Open);
    common::settle(&mut h);
    assert!(error_title(h.state()).contains("first.rcraft"));
    // Another open fails while the first error shows: it does not replace it.
    open_into_app(h.state_mut(), &dir.path().join("second.rcraft"));
    common::step_until(&mut h, |app| !app.opens.busy(), "the second read");
    h.run();
    assert!(error_title(h.state()).contains("first.rcraft"));
    h.state_mut().push(Action::DismissModal);
    let second = |app: &ReasonCraftApp| matches!(&app.modal, Some(Modal::Error { title, .. }) if title.contains("second.rcraft"));
    common::step_until(&mut h, second, "the second error");
    assert_eq!(h.state().tabs.len(), 1);
}

#[test]
fn a_file_landing_while_the_export_dialog_is_open_waits() {
    let dir = tempfile::tempdir().unwrap();
    let path = saved(dir.path(), "late.rcraft", "Late");
    let fake = FakeDialogs::default();
    let (mut h, hold) = held(&fake);
    h.state_mut().tabs[0]
        .edit(|d| d.set_text(d.root, "Mine"))
        .unwrap();
    fake.set_open(path.clone());
    h.state_mut().push(Action::Open);
    h.step();
    h.state_mut().push(Action::OpenExport(ExportFormat::Png));
    h.step();
    assert!(h.state().export_dialog.is_some());
    hold.release();
    common::step_until(&mut h, |app| !app.opens.busy(), "the read");
    h.run();
    // Read, but waiting: the dialog still acts on the tab it opened over.
    assert!(h.state().opens.pending());
    assert_eq!(h.state().tabs.len(), 1);
    assert_eq!(h.state().active, 0);
    assert!(h.state().export_dialog.is_some());
    h.state_mut().push(Action::CloseExportDialog);
    common::settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(h.state().active, 1);
    assert_eq!(h.state().tabs[1].path.as_deref(), Some(path.as_path()));
    assert_eq!(root_text(h.state(), 0), "Mine");
    assert!(!h.state().opens.pending());
}
