//! The crash log's panic hook. A hook is one per process, so each test
//! runs this binary again as a child that installs it (see [`child`]) and
//! reads the log the child leaves in a temporary folder.

use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use reasoncraft::crash_log::{self, LOG_FILE};
use reasoncraft::jobs::{Job, JobState, Queue};
use reasoncraft::profile::PROFILE_DIR_VAR;

/// Names what the child does.
const DO_VAR: &str = "RC_CRASH_TEST_DO";
/// The child's folder.
const DIR_VAR: &str = "RC_CRASH_TEST_DIR";
const ENTRY: &str = "==== ReasonCraft crash log entry ====";
/// Stands for text of the user's.
const SECRET: &str = "my-secret-claim";

/// Waits for `command` to end; stops it, and fails, after a minute.
fn finish(command: &mut Command) -> ExitStatus {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the child starts");
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if started.elapsed() > Duration::from_secs(60) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("the child did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Runs [`child`] doing `what`: how it ended, and the log it left.
fn run(what: &str, dir: &Path) -> (ExitStatus, String) {
    let status = finish(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child", "--test-threads=1"])
            .env(DO_VAR, what)
            .env(DIR_VAR, dir)
            .env(PROFILE_DIR_VAR, dir),
    );
    let log = std::fs::read_to_string(dir.join(LOG_FILE)).unwrap_or_default();
    (status, log)
}

/// Whether the next start will speak of a crash.
fn marked_down(dir: &Path) -> bool {
    dir.join("crash.unseen").is_file()
}

/// Not a test of its own: what a child process does. Its thread stands for
/// the one that runs the window.
#[test]
fn child() {
    let (Ok(what), Some(dir)) = (std::env::var(DO_VAR), std::env::var_os(DIR_VAR)) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let before = dir.join("previous.txt");
    std::panic::set_hook(Box::new(move |_| {
        let _ = std::fs::write(&before, "ran");
    }));
    crash_log::install(dir.join(LOG_FILE));
    crash_log::window_is_ours();
    match what.as_str() {
        "static" => panic!("A static fault"),
        "text" => panic!("cannot draw {}", std::hint::black_box(SECRET)),
        "worker" => worker_panics(),
        "threads" => {
            let start = std::sync::Barrier::new(8);
            std::thread::scope(|s| {
                let run = || {
                    start.wait();
                    panic!("Side by side")
                };
                let all: Vec<_> = (0..8).map(|_| s.spawn(run)).collect();
                for thread in all {
                    assert!(thread.join().is_err());
                }
            });
        }
        "deep" => {
            let deep = std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(|| descend(20_000));
            assert!(deep.unwrap().join().is_err());
        }
        "renderer" => {
            let home = std::env::home_dir().unwrap();
            let error = format!("device lost, see {}", home.join("gpu.txt").display());
            let log = crash_log::renderer_failed(&error);
            assert_eq!(log, Some(dir.join(LOG_FILE)));
        }
        other => unreachable!("{other}"),
    }
}

/// Panics `n` calls deep.
fn descend(n: u32) -> u32 {
    if n == 0 {
        panic!("Deep down");
    }
    std::hint::black_box(descend(n - 1)) + 1
}

/// A queue's job (caught) and a job on a thread of its own panic; the
/// queue goes on.
fn worker_panics() {
    fn lost<T: Send + 'static>(job: &Job<T>) -> bool {
        loop {
            match job.poll() {
                JobState::Running => std::thread::sleep(Duration::from_millis(1)),
                JobState::Done(_) => return false,
                JobState::Lost => return true,
            }
        }
    }
    let mut queue = Queue::default();
    assert!(lost(&queue.push(None, || -> u8 { panic!("In the queue") })));
    assert!(!lost(&queue.push(None, || 1_u8)));
    assert!(lost(&Job::spawn(None, || -> u8 { panic!("On its own") })));
}

#[test]
fn a_panic_that_ends_the_app_is_logged() {
    let dir = tempfile::tempdir().unwrap();
    let (status, log) = run("static", dir.path());
    assert!(!status.success());
    assert_eq!(log.matches(ENTRY).count(), 1, "{log}");
    for part in [
        format!("Version: {}", env!("CARGO_PKG_VERSION")),
        format!(
            "System: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        "Thread: child\n".into(),
        "Message: A static fault\n".into(),
        "Location: app/reasoncraft/tests/crash_log.rs:".into(),
        "Backtrace:\n".into(),
        "::child".into(),
    ] {
        assert!(log.contains(&part), "no {part:?} in {log}");
    }
    assert!(marked_down(dir.path()));
    assert!(dir.path().join("previous.txt").is_file(), "the hook before");
    // Nothing that names who runs it, or where it was built.
    let home = std::env::home_dir().unwrap();
    let name = home.file_name().unwrap().to_string_lossy().to_lowercase();
    let lower = log.to_lowercase();
    for path in [format!("/{name}"), format!("\\{name}")] {
        assert!(!lower.contains(&path), "{path} in {log}");
    }
    if std::env::var_os("RC_SHOW_LOG").is_some() {
        println!("{log}");
    }
}

#[test]
fn a_message_made_while_running_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let (_, log) = run("text", dir.path());
    assert!(log.contains("Message: (left out"), "{log}");
    assert!(!log.contains(SECRET), "{log}");
}

/// One entry for each panic, although the queue catches one of them, and
/// no word of a crash at the next start.
#[test]
fn a_workers_panic_is_logged_once_and_is_no_crash() {
    let dir = tempfile::tempdir().unwrap();
    let (status, log) = run("worker", dir.path());
    assert!(status.success(), "{log}");
    assert_eq!(log.matches(ENTRY).count(), 2, "{log}");
    assert_eq!(log.matches("Message: In the queue").count(), 1, "{log}");
    assert_eq!(log.matches("Message: On its own").count(), 1, "{log}");
    assert!(!marked_down(dir.path()));
}

#[test]
fn threads_that_panic_at_once_are_all_logged() {
    let dir = tempfile::tempdir().unwrap();
    let (status, log) = run("threads", dir.path());
    assert!(status.success(), "{log}");
    assert_eq!(log.matches("Message: Side by side").count(), 8, "{log}");
}

#[test]
fn a_very_deep_backtrace_is_cut() {
    let dir = tempfile::tempdir().unwrap();
    let (status, log) = run("deep", dir.path());
    assert!(status.success());
    assert!(log.contains("Message: Deep down"), "{log}");
    assert!(log.contains("(the rest is left out)"), "{}", log.len());
    assert!(log.len() <= 64 * 1024, "{}", log.len());
}

#[test]
fn a_failed_renderer_is_logged_as_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let (status, log) = run("renderer", dir.path());
    assert!(status.success(), "{log}");
    assert!(log.contains("Event: renderer failure\n"), "{log}");
    assert!(log.contains("Error: device lost, see <path>\n"), "{log}");
    assert!(log.contains("Backtrace:\n"), "{log}");
    assert!(marked_down(dir.path()));
}

/// Where the log cannot be written the next start still hears of the crash.
#[test]
fn a_crash_without_a_log_is_marked_too() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(LOG_FILE)).unwrap();
    let (status, _) = run("static", dir.path());
    assert!(!status.success());
    assert!(marked_down(dir.path()));
}

/// The app itself installs the hook before anything else can fail. Until
/// it has the window to itself (it may be handing files to a running
/// copy) its panic is logged, but is no crash of the window.
#[cfg(debug_assertions)]
#[test]
fn the_app_logs_its_own_crash_in_its_profile() {
    for (at, down) in [("claim", false), ("window", true)] {
        the_app_panics(at, down);
    }
}

#[cfg(debug_assertions)]
fn the_app_panics(at: &str, down: bool) {
    let dir = tempfile::tempdir().unwrap();
    let status = finish(
        Command::new(env!("CARGO_BIN_EXE_reasoncraft"))
            .env(PROFILE_DIR_VAR, dir.path())
            .env(crash_log::PANIC_VAR, at),
    );
    assert!(!status.success());
    let log = std::fs::read_to_string(dir.path().join(LOG_FILE)).expect("a log");
    assert!(log.contains("Thread: main\n"), "{log}");
    assert!(log.contains("Message: asked to panic (test)\n"), "{log}");
    assert_eq!(marked_down(dir.path()), down, "{at}");
}
