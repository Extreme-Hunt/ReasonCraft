use std::path::Path;

use super::clean::{backtrace, error_text, source_path, without_home};
use super::*;
use crate::app::ReasonCraftApp;
use crate::i18n::{t, t_args};

fn a_record(n: usize, filler: usize) -> String {
    format!("{HEAD}\nEntry {n}\n{}\n\n", "x".repeat(filler))
}

#[test]
fn a_record_holds_what_a_report_needs() {
    let trace = "   0: 0x7ff6 - reasoncraft::main\n             at C:\\Users\\Ann\\.cargo\\registry\\src\\index-1f\\egui-0.37.0\\src\\ui.rs:10:5\n";
    let text = record(
        &Event::Panic {
            thread: "main",
            location: "app/reasoncraft/src/app.rs:3:4".into(),
            message: Some("A static fault"),
        },
        &trace,
        None,
    );
    assert!(text.starts_with(HEAD), "{text}");
    for part in [
        format!("Version: {}", env!("CARGO_PKG_VERSION")),
        format!(
            "System: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        "Thread: main".into(),
        "Location: app/reasoncraft/src/app.rs:3:4".into(),
        "Message: A static fault".into(),
        "0: 0x7ff6 - reasoncraft::main".into(),
        "at egui-0.37.0/src/ui.rs:10:5".into(),
    ] {
        assert!(text.contains(&part), "no {part:?} in {text}");
    }
    assert!(!text.contains("Ann"), "{text}");
}

/// A cut in the middle of a path would leave a folder's name as its last
/// part, so a cut backtrace ends at a whole line.
#[test]
fn a_long_backtrace_is_cut_at_a_line() {
    let line = "      at C:\\Users\\Ann\\some\\folder\\file.c:1\n";
    for extra in 0..line.len() {
        let trace = format!("{}\n{}", "x".repeat(extra), line.repeat(4000));
        let event = Event::Renderer {
            error: String::new(),
        };
        let text = record(&event, &trace, None);
        assert!(text.len() <= RECORD_CAP, "{}", text.len());
        assert!(!text.contains("Users") && !text.contains("Ann"));
        assert!(text.contains(CUT), "says that it was cut");
    }
}

#[test]
fn source_paths_lose_the_building_machine() {
    for (path, kept) in [
        (
            r"C:\Users\Ann Lee\.cargo\registry\src\index.crates.io-19\egui-0.37.0\src\ui.rs:1:2",
            "egui-0.37.0/src/ui.rs:1:2",
        ),
        (
            "/rustc/58cf8f9c3/library/core/src/option.rs:9:1",
            "library/core/src/option.rs:9:1",
        ),
        (
            r"C:\Users\Ann\.rustup\toolchains\x\lib/rustlib/src/rust\library\std\src\rt.rs:5",
            "library/std/src/rt.rs:5",
        ),
        (
            "/home/ann/app/reasoncraft/work/app/reasoncraft/src/jobs.rs:3:4",
            "app/reasoncraft/src/jobs.rs:3:4",
        ),
        (
            r"app\reasoncraft\src\jobs.rs",
            "app/reasoncraft/src/jobs.rs",
        ),
        ("/home/ann/src/thing/build.rs:7", "build.rs:7"),
        (
            r"D:\a\_work\1\s\crt\exe_common.inl:288",
            "exe_common.inl:288",
        ),
        ("", ""),
        ("/rustc/", ""),
        ("/registry/src/", ""),
    ] {
        assert_eq!(source_path(path), kept, "{path}");
    }
}

#[test]
fn backtrace_lines_keep_their_symbols() {
    let raw = "   0: 0x1 - core::panicking::panic\n             at /home/ann/x/y.rs:1:2\n   1: 0x2 - <unknown>\n";
    assert_eq!(
        backtrace(raw),
        "   0: 0x1 - core::panicking::panic\n             at y.rs:1:2\n   1: 0x2 - <unknown>\n"
    );
}

#[test]
fn the_home_folder_is_stripped() {
    let strip = |text, home| without_home(text, Some(home));
    assert_eq!(strip("in /home/ann/maps, or", "/home/ann"), "in ~/maps, or");
    assert_eq!(strip("/home/ann", "/home/ann/"), "~");
    assert_eq!(strip("/home/anna/x", "/home/ann"), "/home/anna/x");
    assert_eq!(strip("C:/Users/Zoë/x", r"C:\Users\Zoë"), "~/x");
    // Not a folder of a person: nothing would be left.
    assert_eq!(strip("a/b", "/"), "a/b");
    assert_eq!(strip(r"C:\x", r"C:\"), r"C:\x");
    assert_eq!(without_home("/a", None), "/a");
    #[cfg(windows)]
    assert_eq!(strip(r"c:\users\ZOË\x", r"C:\Users\Zoë"), r"~\x");
}

#[test]
fn an_error_text_loses_every_path() {
    for (text, kept) in [
        ("failed:\n/media/bob/x.so", "failed:\n<path>"),
        ("failed:\t/media/bob/x.so", "failed:\t<path>"),
        ("failed: path=/media/bob/x", "failed: <path>"),
        ("see file:///media/bob/x", "see <path>"),
        ("no C:/Users/Bob/x.dll", "no <path>"),
        (r"no C:\Users\Bob\x.dll", "no <path>"),
        (r"no \\server\bob\x.dll", "no <path>"),
        ("no ~/bob/x", "no <path>"),
        // A space in the path: nothing after it can be told apart.
        ("no /media/bob lee/x.so here", "no <path>"),
        ("no /media/bob lee/x.so\nnext line", "no <path>\nnext line"),
        // Quotes end it, but not an apostrophe in a name.
        ("no '/media/bob lee/x.so' here", "no '<path>' here"),
        ("no \"/media/bob's lee/x.so\" here", "no \"<path>\" here"),
        ("no '/media/bobs' lee/x.so' here", "no '<path>' here"),
        ("can't open /media/bob's lee/x.so", "can't open <path>"),
        (r"no 'bob lee\x.so' here", "no '<path>' here"),
        // A source path keeps its crate; what follows is looked at too.
        (
            r"os error at C:\Users\Bob Lee\.cargo\registry\src\i-1\winit-0.30.1\src\w.rs:5: access denied",
            "os error at winit-0.30.1/src/w.rs:5: access denied",
        ),
        (
            "at /home/bob/.cargo/registry/src/i-1/winit-0.30.1/src/w.rs:5: no /media/bob/x",
            "at winit-0.30.1/src/w.rs:5: no <path>",
        ),
        ("at /home/bob/app/reasoncraft/bob lee/x", "at <path>"),
    ] {
        assert_eq!(error_text(text), kept, "{text:?}");
    }
}

#[test]
fn an_ordinary_error_text_stays_as_it_is() {
    for text in [
        "OpenGL 3.3/ES is not supported: 0x3003 (EGL_BAD_ALLOC)",
        "4.6.0 on GeForce RTX 3060/PCIe/SSE2, driver 535.1",
        "Couldn't make a \"swap chain\": I/O error - device lost / removed",
        "",
        "two\nlines\n",
    ] {
        assert_eq!(error_text(text), text);
    }
}

/// The mark is only ever made new: a file or link that is there already
/// is not written to.
#[test]
fn the_mark_never_writes_to_a_file_that_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join(DOWN_FILE);
    std::fs::write(&mark, "mine").unwrap();
    mark_down(&dir.path().join(LOG_FILE), true);
    assert_eq!(std::fs::read_to_string(&mark).unwrap(), "mine");
}

#[test]
fn the_log_keeps_the_newest_entries_within_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("not made yet").join(LOG_FILE);
    for n in 0..40 {
        append(&path, &a_record(n, 20_000)).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() <= CAP as u64);
    }
    let log = std::fs::read_to_string(&path).unwrap();
    assert!(log.starts_with(HEAD), "begins with a whole entry");
    assert!(log.contains("Entry 39\n"), "the newest is there");
    assert!(!log.contains("Entry 0\n"), "the oldest went");
    let entries = log.matches(HEAD).count();
    assert!(entries >= 12, "only {entries} kept");
    let left: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().collect();
    assert_eq!(left.len(), 1, "no temporary files stay: {left:?}");
}

/// A file something else filled (not text, too large) neither stops the
/// log nor is read whole.
#[test]
fn a_foreign_file_is_cut_down() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(LOG_FILE);
    std::fs::write(&path, vec![0xFF; 3 * CAP]).unwrap();
    append(&path, &a_record(1, 10)).unwrap();
    let log = std::fs::read(&path).unwrap();
    assert_eq!(log, a_record(1, 10).into_bytes());
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_log() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new").join(LOG_FILE);
    append(&path, "x").unwrap();
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
}

/// An app started on the profile `dir`.
fn started(dir: &Path) -> ReasonCraftApp {
    let mut app = ReasonCraftApp::new_for_test();
    attach(&mut app, Some(dir.join(LOG_FILE)));
    app
}

fn note(dir: &Path) -> String {
    let mut args = crate::i18n::FluentArgs::new();
    args.set("path", dir.join(LOG_FILE).display().to_string());
    t_args("crash.last_time", &args)
}

#[test]
fn the_start_after_a_crash_says_where_the_log_is_once() {
    let dir = tempfile::tempdir().unwrap();
    append(&dir.path().join(LOG_FILE), &a_record(1, 1)).unwrap();
    // Only a caught panic in the log: the app never went down.
    let mut app = started(dir.path());
    tell(&mut app);
    assert_eq!(app.status_note, None);

    mark_down(&dir.path().join(LOG_FILE), true);
    let mut app = started(dir.path());
    app.status_note = Some("First.".into());
    tell(&mut app);
    let said = app.status_note.clone().unwrap();
    assert_eq!(said, format!("First. {}", note(dir.path())));
    assert!(said.contains(&dir.path().display().to_string()));
    tell(&mut app);
    assert_eq!(app.status_note, Some(said));

    let mut app = started(dir.path());
    tell(&mut app);
    assert_eq!(app.status_note, None, "the start after that says nothing");
}

/// The crash's own entry may be missing while older ones are there.
#[test]
fn a_crash_that_was_not_logged_is_told_without_the_log() {
    for old_entry in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join(LOG_FILE);
        if old_entry {
            append(&log, &a_record(1, 1)).unwrap();
        }
        mark_down(&log, false);
        let mut app = started(dir.path());
        tell(&mut app);
        assert_eq!(app.status_note, Some(t("crash.last_time_no_log")));
    }
}

/// The note goes by itself after some seconds: it waits until the user has
/// answered the recovery prompt, which covers the window.
#[test]
fn the_note_waits_for_an_open_dialog() {
    let dir = tempfile::tempdir().unwrap();
    append(&dir.path().join(LOG_FILE), &a_record(1, 1)).unwrap();
    mark_down(&dir.path().join(LOG_FILE), true);
    let mut app = started(dir.path());
    app.modal = Some(crate::file_ops::Modal::Error {
        title: "Title".into(),
        message: "Message".into(),
    });
    tell(&mut app);
    assert_eq!(app.status_note, None);
    app.modal = None;
    tell(&mut app);
    assert_eq!(app.status_note, Some(note(dir.path())));
}

#[test]
fn open_log_folder_opens_it_or_says_why_not() {
    use crate::actions::{Action, FakeOpener, apply};
    let dir = tempfile::tempdir().unwrap();
    let mut app = started(dir.path());
    let opener = FakeOpener::default();
    app.link_opener = Box::new(opener.clone());
    apply(&mut app, Action::OpenLogFolder);
    let folder = dir.path().to_string_lossy().into_owned();
    assert_eq!(*opener.opened.borrow(), [folder]);
    assert!(app.modal.is_none());

    *opener.fail.borrow_mut() = Some("no such folder".into());
    apply(&mut app, Action::OpenLogFolder);
    let Some(crate::file_ops::Modal::Error { title, message }) = &app.modal else {
        panic!("{:?}", app.modal);
    };
    assert_eq!(*title, t("crash.folder_error.title"));
    assert!(message.contains("no such folder"), "{message}");
}
