//! Exports to the same place: the one asked for last wins, and nothing
//! waits for the others. Copy as image leaves the clipboard free while it
//! draws.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect, vec2};
use reasoncraft_core::argdown::MAX_IMPORT_BOXES;
use reasoncraft_core::{Assets, BoxKind, Document, ImageRef, Item, NodeId};

use super::gate::{Request, Target, WriteGate};
use super::*;
use crate::jobs::Hold;
use crate::scene::Scene;
use crate::theme::Tokens;

/// Longer than any write in these tests takes.
const PATIENT: Duration = Duration::from_secs(60);

fn work(make: Make) -> ExportWork {
    ExportWork {
        options: ExportOptions::default(),
        page: PageSetup::default(),
        make,
    }
}

fn text(claim: &str, path: &Path) -> ExportWork {
    work(Make::Text {
        format: TextFormat::OutlineMarkdown,
        doc: Box::new(Document::new(claim)),
        outline: Default::default(),
        path: path.to_owned(),
    })
}

fn copy(width: f32, assets: Assets, sink: SharedClipboard) -> ExportWork {
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(width, 10.0));
    work(Make::Copy {
        picture: Picture {
            scene: Scene {
                shapes: Vec::new(),
                bounds,
            },
            assets,
            tokens: Tokens::light(),
            fonts: ExportFonts::bundled(),
        },
        sink,
    })
}

fn jobs(sink: SharedClipboard) -> ExportJobs {
    ExportJobs::new(sink, PathBuf::new())
}

fn fake() -> (FakeClipboard, SharedClipboard) {
    let fake = FakeClipboard::default();
    (fake.clone(), Arc::new(Mutex::new(fake)))
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The results of every export left, in the order they ended.
fn finish(jobs: &mut ExportJobs) -> Vec<Result<Outcome, ExportError>> {
    let mut all = Vec::new();
    wait_until("the exports", || {
        all.extend(jobs.finished());
        !jobs.busy()
    });
    all
}

/// Starts two exports with the first held back, and returns that hold.
fn start_two(jobs: &mut ExportJobs, first: ExportWork, second: ExportWork) -> Hold {
    let hold = Hold::default();
    jobs.hold = Some(hold.clone());
    jobs.start(first);
    jobs.hold = None;
    jobs.start(second);
    hold
}

#[test]
fn the_export_asked_for_last_wins_and_nothing_waits_for_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.md");
    let mut jobs = jobs(fake().1);
    let hold = start_two(&mut jobs, text("First", &path), text("Second", &path));
    // The first one has not even started: the app is done all the same.
    let done = finish(&mut jobs);
    assert!(matches!(&done[..], [Ok(Outcome::Saved(p))] if *p == path));
    assert_eq!(std::fs::read(&path).unwrap(), b"# Second");
    hold.release();
}

/// What the first one finds when it gets to writing after all.
#[test]
fn an_earlier_request_does_not_write_over_a_later_one() {
    let gate = WriteGate::default();
    let request = |target: &Target, number| Request {
        target: target.clone(),
        number,
    };
    let file = Target::File("no-such-folder/map.md".into());
    for target in [&file, &Target::Clipboard] {
        let write = |n| gate.write(Some(&request(target, n)), || Ok(n));
        assert_eq!(write(1).unwrap(), Some(1));
        assert_eq!(write(3).unwrap(), Some(3));
        assert_eq!(write(2).unwrap(), None);
        assert_eq!(write(4).unwrap(), Some(4));
    }
    // A print has no target to compare; a closed gate lets nothing by.
    assert_eq!(gate.write(None, || Ok(5)).unwrap(), Some(5));
    gate.close(PATIENT);
    let late = gate.write(Some(&request(&file, 6)), || Ok(6));
    assert!(matches!(late, Err(ExportError::Stopped)));
}

/// Another spelling of the path is the same file: the first export runs to
/// its end, leaves the file alone and reports nothing.
#[test]
fn another_spelling_of_the_path_is_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let path = dir.path().join("map.md");
    let other = dir.path().join("sub").join("..").join("map.md");
    let mut jobs = jobs(fake().1);
    let hold = start_two(&mut jobs, text("First", &other), text("Second", &path));
    wait_until("the second export", || !jobs.finished().is_empty());
    assert!(jobs.busy());
    hold.release();
    assert!(finish(&mut jobs).is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), b"# Second");
}

/// When the later export fails, the earlier one still gives its file.
#[test]
fn a_failed_later_export_does_not_cost_the_earlier_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.png");
    let picture = |side: f32| {
        work(Make::Image {
            format: ImageFormat::Png,
            picture: Picture {
                scene: Scene {
                    shapes: Vec::new(),
                    bounds: Rect::from_min_size(Pos2::ZERO, vec2(side, 10.0)),
                },
                assets: Assets::default(),
                tokens: Tokens::light(),
                fonts: ExportFonts::bundled(),
            },
            path: path.clone(),
        })
    };
    let mut jobs = jobs(fake().1);
    let hold = start_two(&mut jobs, picture(10.0), picture(90_000.0));
    let mut failed = Vec::new();
    wait_until("the failure", || {
        failed.extend(jobs.finished());
        !failed.is_empty()
    });
    assert!(matches!(failed[..], [Err(ExportError::TooLarge { .. })]));
    assert!(jobs.busy(), "the first is still wanted");
    hold.release();
    let done = finish(&mut jobs);
    assert!(matches!(done[..], [Ok(Outcome::Saved(_))]), "{done:?}");
    assert!(path.exists());
}

/// Paste reads the clipboard on the UI thread, so its lock is free while
/// the image is drawn. The test holds the lock itself: the drawing must
/// get to its end (where it lets go of the map's images) all the same.
#[test]
fn copy_as_image_draws_without_the_clipboard() {
    let (board, sink) = fake();
    let mut assets = Assets::default();
    let key = assets.insert("png", vec![0; 16]);
    let image = assets.get(&key).unwrap();
    let mut jobs = jobs(sink.clone());
    let paste = sink.lock().unwrap();
    jobs.start(copy(10.0, assets, sink.clone()));
    wait_until("the drawing, while the clipboard is in use", || {
        Arc::strong_count(&image) == 1
    });
    assert!(board.images.lock().unwrap().is_empty());
    drop(paste);
    assert!(matches!(finish(&mut jobs)[..], [Ok(Outcome::Copied)]));
    assert_eq!(board.images.lock().unwrap().len(), 1);
}

#[test]
fn the_image_copied_last_stays_on_the_clipboard() {
    let (board, sink) = fake();
    let copy = |width| copy(width, Assets::default(), sink.clone());
    let mut jobs = jobs(sink.clone());
    let hold = start_two(&mut jobs, copy(10.0), copy(20.0));
    assert!(matches!(finish(&mut jobs)[..], [Ok(Outcome::Copied)]));
    let widths: Vec<u32> = (board.images.lock().unwrap().iter()).map(|i| i.0).collect();
    assert_eq!(widths, [2 * (20 + 48)]);
    hold.release();
}

#[test]
fn argdown_that_cannot_be_imported_again_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.argdown");
    let export = |doc: Document| {
        work(Make::Text {
            format: TextFormat::Argdown,
            doc: Box::new(doc),
            outline: Default::default(),
            path: path.clone(),
        })
        .run()
        .unwrap()
    };
    let mut doc = Document::new("Topic");
    let root = doc.root;
    for _ in 1..MAX_IMPORT_BOXES {
        let id = NodeId::new();
        let node = reasoncraft_core::BoxNode::new(id, BoxKind::Category, "c");
        doc.boxes.insert(id, node);
        doc.boxes[&root].children.push(Item::Box(id));
    }
    assert_eq!(export(doc.clone()), Outcome::Saved(path.clone()));
    let id = NodeId::new();
    let mut node = reasoncraft_core::BoxNode::new(id, BoxKind::Category, "one more");
    node.image = Some(ImageRef::new("gone.png".into(), 1.0));
    doc.boxes.insert(id, node);
    doc.boxes[&root].children.push(Item::Box(id));
    let notes = vec!["export.argdown_no_images", "export.argdown_not_importable"];
    assert_eq!(export(doc), Outcome::SavedWithNotes(path.clone(), notes));
}

fn file(name: &str) -> Option<Request> {
    Some(Request {
        target: Target::File(name.into()),
        number: 1,
    })
}

/// Starts a write to `name` that does not end until the hold is released,
/// and returns once it is under way.
fn hanging_write(gate: &WriteGate, name: &str) -> (Hold, std::thread::JoinHandle<bool>) {
    let (gate, request, hold) = (gate.clone(), file(name), Hold::default());
    let (held, (began, begun)) = (hold.clone(), std::sync::mpsc::channel());
    let write = move || {
        began.send(()).unwrap();
        held.wait();
        Ok(())
    };
    let worker = std::thread::spawn(move || gate.write(request.as_ref(), write).is_ok());
    begun.recv_timeout(PATIENT).unwrap();
    (hold, worker)
}

/// Whether `work` ends while something else hangs.
fn ends(work: impl FnOnce() + Send + 'static) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        work();
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(20)).is_ok()
}

#[test]
fn a_write_that_hangs_holds_back_no_other_file() {
    let gate = WriteGate::default();
    let (hold, worker) = hanging_write(&gate, "gone/a.png");
    let other = gate.clone();
    let done = ends(move || assert!(other.write(file("b.png").as_ref(), || Ok(())).is_ok()));
    hold.release();
    assert!(done, "the other export waits");
    assert!(worker.join().unwrap());
}

#[test]
fn quitting_does_not_wait_for_a_write_that_hangs() {
    let gate = WriteGate::default();
    let (hold, worker) = hanging_write(&gate, "gone/a.png");
    let closing = gate.clone();
    let done = ends(move || closing.close(Duration::from_millis(10)));
    let late = done.then(|| gate.write(file("b.png").as_ref(), || Ok(())));
    hold.release();
    assert!(done, "the window hangs");
    assert!(matches!(late, Some(Err(ExportError::Stopped))));
    assert!(worker.join().unwrap());
}

/// A write that is only slow gets the time to end, so it leaves no
/// temporary file.
#[test]
fn quitting_waits_for_a_write_in_progress() {
    let gate = WriteGate::default();
    let (hold, worker) = hanging_write(&gate, "a.png");
    let (closing, (tx, rx)) = (gate.clone(), std::sync::mpsc::channel());
    std::thread::spawn(move || {
        closing.close(PATIENT);
        let _ = tx.send(());
    });
    assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    hold.release();
    rx.recv_timeout(PATIENT).unwrap();
    assert!(worker.join().unwrap());
}
