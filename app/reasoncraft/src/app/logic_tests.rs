//! The per-frame work eframe runs apart from drawing: alone while the
//! window is minimised or hidden, and just before `ui` otherwise. The
//! frames here are what eframe runs, without a window.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::App as _;
use eframe::egui::{self, RawInput, ViewportCommand, ViewportEvent, ViewportId};

use super::ReasonCraftApp;
use crate::actions::{Action, UnsavedChoice, apply};
use crate::doc_tab::DocTab;
use crate::file_ops::{FakeDialogs, Modal};
use crate::jobs::Hold;

/// The input of a frame of a `minimized` window, asked to `close`.
fn input(minimized: bool, close: bool) -> RawInput {
    let mut raw = RawInput::default();
    let viewport = raw.viewports.entry(ViewportId::ROOT).or_default();
    viewport.minimized = Some(minimized);
    if close {
        viewport.events.push(ViewportEvent::Close);
    }
    raw
}

/// What eframe runs for a minimised window: `logic` only, without an egui
/// pass. Returns the commands sent to the window; a close goes through
/// unless `CancelClose` is among them.
pub(crate) fn hidden_frame(
    app: &mut ReasonCraftApp,
    ctx: &egui::Context,
    close: bool,
) -> Vec<ViewportCommand> {
    let mut out = ctx.run_logic(&input(true, close), |ctx| {
        app.logic(ctx, &mut eframe::Frame::_new_kittest());
    });
    out.viewport_commands
        .remove(&ViewportId::ROOT)
        .unwrap_or_default()
}

/// What eframe runs for a window on screen, with only `run` of the app.
fn shown_frame_of(
    ctx: &egui::Context,
    close: bool,
    mut run: impl FnMut(&mut egui::Ui, &mut eframe::Frame),
) -> Vec<ViewportCommand> {
    let mut frame = eframe::Frame::_new_kittest();
    let mut out = ctx.run_ui(input(false, close), |ui| run(ui, &mut frame));
    out.textures_delta.clear();
    out.viewport_output[&ViewportId::ROOT].commands.clone()
}

/// What eframe runs for a window on screen: `logic`, then `ui`.
pub(crate) fn shown_frame(
    app: &mut ReasonCraftApp,
    ctx: &egui::Context,
    close: bool,
) -> Vec<ViewportCommand> {
    shown_frame_of(ctx, close, |ui, frame| {
        app.logic(ui.ctx(), frame);
        app.ui(ui, frame);
    })
}

fn edit(app: &mut ReasonCraftApp, text: &str) {
    app.tabs[0].edit(|d| d.set_text(d.root, text)).unwrap();
}

fn count(commands: &[ViewportCommand], command: &ViewportCommand) -> usize {
    commands.iter().filter(|c| *c == command).count()
}

/// The close was refused and the window asked to come to the front.
fn assert_brought_back(commands: &[ViewportCommand]) {
    for command in [
        ViewportCommand::CancelClose,
        ViewportCommand::Minimized(false),
        ViewportCommand::Focus,
    ] {
        assert_eq!(count(commands, &command), 1, "{command:?} in {commands:?}");
    }
}

fn asks_about_first_tab(app: &ReasonCraftApp) -> bool {
    let key = app.tabs[0].recovery_key;
    matches!(app.modal, Some(Modal::Unsaved { tab, window: true, .. }) if tab == key)
}

/// Frames of a minimised window until `done` (at most a minute); returns
/// every command they sent.
fn hidden_until(
    app: &mut ReasonCraftApp,
    ctx: &egui::Context,
    done: impl Fn(&ReasonCraftApp) -> bool,
) -> Vec<ViewportCommand> {
    let mut commands = Vec::new();
    for _ in 0..30_000 {
        commands.extend(hidden_frame(app, ctx, false));
        if done(app) {
            return commands;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("still waiting");
}

#[test]
fn closing_a_minimised_window_with_unsaved_work_shows_it_and_asks() {
    let ctx = egui::Context::default();
    let mut app = ReasonCraftApp::new_for_test();
    edit(&mut app, "Unsaved");
    shown_frame(&mut app, &ctx, false);
    assert_brought_back(&hidden_frame(&mut app, &ctx, true));
    assert!(!app.close_confirmed());
    // Asked for again before the window shows: still one question.
    hidden_frame(&mut app, &ctx, true);
    shown_frame(&mut app, &ctx, false);
    assert!(asks_about_first_tab(&app), "{:?}", app.modal);
    apply(&mut app, Action::ResolveUnsaved(UnsavedChoice::Cancel));
    shown_frame(&mut app, &ctx, false);
    assert_eq!(app.modal, None);
}

#[test]
fn closing_a_clean_minimised_window_goes_through_as_a_normal_exit() {
    let rec = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = ReasonCraftApp::new_for_test_with_recovery(rec.path().to_path_buf());
    let session = app.recovery.as_ref().unwrap().session_dir();
    assert!(session.is_dir());
    let commands = hidden_frame(&mut app, &ctx, true);
    assert_eq!(count(&commands, &ViewportCommand::CancelClose), 0);
    assert!(app.close_confirmed());
    assert!(!session.exists(), "the recovery session ended");
}

/// Work that is not in a tab's history stops the close of a minimised
/// window too.
#[test]
fn closing_a_minimised_window_waits_for_work_under_way() {
    type Setup = fn(&mut ReasonCraftApp, &FakeDialogs, &Path, &Hold);
    let cases: [(&str, Setup); 5] = [
        ("a save", |app, fake, dir, hold| {
            app.saves.hold = Some(hold.clone());
            fake.set_save(dir.join("map.rcraft"));
            apply(app, Action::SaveAs);
            assert!(app.saves.busy() && !app.tabs[0].has_unsaved_work());
        }),
        ("an export", |app, fake, dir, hold| {
            app.export.hold = Some(hold.clone());
            fake.set_export(dir.join("map.argdown"));
            apply(
                app,
                Action::OpenExport(crate::export::ExportFormat::Argdown),
            );
            assert!(app.export.busy());
        }),
        ("an image", |app, fake, dir, hold| {
            app.image_jobs.hold = Some(hold.clone());
            fake.set_image(dir.join("photo.png"));
            apply(app, Action::InsertImage);
            assert!(!app.tabs[0].pending_images.is_empty());
        }),
        ("text being typed", |app, _, _, _| {
            let node = app.tabs[0].doc.root;
            apply(app, Action::Edit);
            let text = "typed".into();
            apply(app, Action::EditText { node, text });
        }),
        ("a message", |app, _, _, _| {
            app.modal = Some(Modal::Error {
                title: "Oops".into(),
                message: "Failed".into(),
            });
        }),
    ];
    for (what, setup) in cases {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeDialogs::default();
        let ctx = egui::Context::default();
        let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake.clone()));
        let hold = Hold::default();
        setup(&mut app, &fake, dir.path(), &hold);
        let commands = hidden_frame(&mut app, &ctx, true);
        assert!(
            commands.contains(&ViewportCommand::CancelClose),
            "{what}: {commands:?}"
        );
        assert!(!app.close_confirmed(), "{what}");
        hold.release();
    }
}

/// Minimised after answering Save: the close goes on once the file is
/// written, without the window being shown again.
#[test]
fn a_close_waiting_for_its_save_goes_on_while_minimised() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.rcraft");
    let fake = FakeDialogs::default();
    fake.set_save(path.clone());
    let ctx = egui::Context::default();
    let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake));
    let hold = Hold::default();
    app.saves.hold = Some(hold.clone());
    edit(&mut app, "Saved");
    app.push(Action::CloseWindow);
    shown_frame(&mut app, &ctx, false);
    app.push(Action::ResolveUnsaved(UnsavedChoice::Save));
    shown_frame(&mut app, &ctx, false);
    assert!(app.saves.busy());
    hold.release();
    let commands = hidden_until(&mut app, &ctx, ReasonCraftApp::close_confirmed);
    assert!(path.is_file());
    assert_eq!(count(&commands, &ViewportCommand::Close), 1);
    // eframe hands the command back as a close request, which goes through.
    let commands = hidden_frame(&mut app, &ctx, true);
    assert_eq!(count(&commands, &ViewportCommand::CancelClose), 0);
}

/// A window minimised while its close waits for a save comes back when
/// the tab changed meanwhile and is asked about again, or the save fails.
#[test]
fn a_close_that_needs_an_answer_shows_a_minimised_window() {
    for fails in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeDialogs::default();
        let folder = if fails { "missing" } else { "." };
        fake.set_save(dir.path().join(folder).join("map.rcraft"));
        let ctx = egui::Context::default();
        let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake));
        let hold = Hold::default();
        app.saves.hold = Some(hold.clone());
        edit(&mut app, "Unsaved");
        app.push(Action::CloseWindow);
        shown_frame(&mut app, &ctx, false);
        app.push(Action::ResolveUnsaved(UnsavedChoice::Save));
        shown_frame(&mut app, &ctx, false);
        assert_eq!(app.modal, Some(Modal::WorkRunning));
        if !fails {
            edit(&mut app, "Changed");
        }
        // Asked to close again meanwhile: the window only comes forward.
        assert_brought_back(&hidden_frame(&mut app, &ctx, true));
        assert!(app.pending.is_empty(), "{:?}", app.pending);
        hold.release();
        let commands = hidden_until(&mut app, &ctx, |app| app.modal != Some(Modal::WorkRunning));
        assert!(!app.close_confirmed());
        assert_eq!(matches!(app.modal, Some(Modal::Error { .. })), fails);
        assert!(commands.contains(&ViewportCommand::Minimized(false)));
        assert!(commands.contains(&ViewportCommand::Focus));
    }
}

#[test]
fn autosave_goes_on_while_minimised() {
    let rec = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let wakes = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&wakes);
    ctx.set_request_repaint_callback(move |info| log.lock().unwrap().push(info.delay));
    let mut app = ReasonCraftApp::new_for_test_with_recovery(rec.path().to_path_buf());
    edit(&mut app, "Robots help");
    let store = app.recovery.as_ref().unwrap();
    let copy = store
        .session_dir()
        .join(format!("{}.rcraft", app.tabs[0].recovery_key));
    // egui asks for the first frames of a new context itself.
    for _ in 0..3 {
        hidden_frame(&mut app, &ctx, false);
    }
    app.recovery.as_ref().unwrap().wait_idle();
    assert!(!copy.exists(), "nothing before the interval");
    let interval = Duration::from_secs(45);
    let near = Duration::from_secs(30)..=interval;
    assert!(
        wakes.lock().unwrap().iter().any(|d| near.contains(d)),
        "nothing wakes the window for the autosave"
    );
    app.clock.skip(interval);
    hidden_frame(&mut app, &ctx, false);
    app.recovery.as_ref().unwrap().wait_idle();
    assert!(copy.is_file());
}

/// `ui` leaves the per-frame work to `logic`, so a frame that runs both
/// does it once.
#[test]
fn the_work_runs_once_in_a_frame_that_also_draws() {
    let rec = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.rcraft");
    let fake = FakeDialogs::default();
    fake.set_save(path.clone());
    let ctx = egui::Context::default();
    let mut app = ReasonCraftApp::new_for_test_with(Box::new(fake));
    app.start_recovery(Some(rec.path().to_path_buf()));
    app.tabs.push(DocTab::new());
    app.tabs[1].edit(|d| d.set_text(d.root, "Unsaved")).unwrap();
    shown_frame(&mut app, &ctx, false);
    // A save that ended, an autosave that is due and a close request.
    apply(&mut app, Action::SaveAs);
    let start = std::time::Instant::now();
    while !path.is_file() {
        assert!(start.elapsed() < Duration::from_secs(60), "the save hangs");
        std::thread::sleep(Duration::from_millis(1));
    }
    app.clock.skip(Duration::from_secs(46));

    let commands = shown_frame_of(&ctx, true, |ui, frame| app.ui(ui, frame));
    assert_eq!(count(&commands, &ViewportCommand::CancelClose), 0);
    assert_eq!(app.modal, None);
    assert!(app.saves.busy(), "the save is not picked up");
    assert_eq!(app.tabs[1].autosaved_revision, None);

    let commands = shown_frame(&mut app, &ctx, true);
    // The close waited for the save, so it has ended by now.
    assert_eq!(count(&commands, &ViewportCommand::CancelClose), 1);
    assert!(!app.saves.busy());
    assert!(app.tabs[1].autosaved_revision.is_some());
    assert!(matches!(
        app.modal,
        Some(Modal::Unsaved { window: true, .. })
    ));
}

/// A search for fonts that hangs does not keep the window open.
#[test]
fn a_close_does_not_wait_for_a_font_search() {
    let ctx = egui::Context::default();
    let mut app = ReasonCraftApp::new_for_test();
    let hold = Hold::default();
    app.fonts.hold = Some(hold.clone());
    app.fonts.missing().note("中");
    hidden_frame(&mut app, &ctx, false);
    assert!(app.fonts.busy());
    let sent = hidden_frame(&mut app, &ctx, true);
    assert!(!sent.contains(&ViewportCommand::CancelClose));
    assert!(app.close_confirmed);
    hold.release();
}
