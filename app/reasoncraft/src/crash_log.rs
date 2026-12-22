//! The crash log: `crash.log`, beside the recovery folder. A panic on any
//! thread, and a renderer that fails after the window opened, add an entry
//! with technical details for a bug report. Release builds have no console,
//! so without it a crash leaves no trace.
//!
//! An entry never holds text from a map, a file name or a folder of the
//! user's: a panic's message is written only when it is fixed text of the
//! program, and source paths lose the folders of the machine that built
//! them (see [`clean`]). The app sends the log nowhere.
//!
//! A panic on a worker thread costs that piece of work, not the app (see
//! [`crate::jobs`]). Only one on the thread that runs the window, or a
//! failed renderer, leaves a mark that the next start tells the user about.

mod clean;

use std::backtrace::Backtrace;
use std::fmt::{self, Display, Write as _};
use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::thread::ThreadId;
use std::time::Duration;

use reasoncraft_core::file::atomic_write;

use crate::app::ReasonCraftApp;
use crate::i18n::{FluentArgs, t, t_args};

/// The log's file name.
pub const LOG_FILE: &str = "crash.log";
/// The file beside the log that says the app went down and the user was
/// not told yet; empty when the log could not be written.
const DOWN_FILE: &str = "crash.unseen";
/// The most the log holds: the oldest entries go.
pub const CAP: usize = 256 * 1024;
/// The most one entry takes, so the log always holds the last few.
const RECORD_CAP: usize = 64 * 1024;
/// The most of a renderer's error that is kept.
const ERROR_CAP: usize = 2000;
/// The first line of each entry.
const HEAD: &str = "==== ReasonCraft crash log entry ====";
const CUT: &str = "(the rest is left out)";

/// Where this process logs, set once by [`install`].
struct Target {
    log: PathBuf,
    /// The thread that runs the window: a panic there ends the app.
    main: ThreadId,
    home: Option<String>,
}

static TARGET: OnceLock<Target> = OnceLock::new();

/// Whether this process has a window of its own (see [`window_is_ours`]).
static OWN_WINDOW: AtomicBool = AtomicBool::new(false);

/// What an entry is about.
enum Event<'a> {
    Panic {
        thread: &'a str,
        location: String,
        /// `None` when the message was made while running.
        message: Option<&'static str>,
    },
    Renderer {
        error: String,
    },
}

/// From now on, log panics on every thread to `log`; the hook that was
/// there runs after it. Call it from the thread that runs the window. A
/// second call does nothing.
pub fn install(log: PathBuf) {
    let home = std::env::home_dir().map(|dir| dir.to_string_lossy().into_owned());
    let target = Target {
        log,
        main: std::thread::current().id(),
        home,
    };
    if TARGET.set(target).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_panic(info);
        previous(info);
    }));
}

/// This process runs a window of its own, and does not only hand files to
/// a running copy: from now on, its going down is a crash to tell of.
pub fn window_is_ours() {
    OWN_WINDOW.store(true, Ordering::SeqCst);
}

/// Log a renderer that failed with `error` after the window opened, which
/// ends the app. The log, when that was written.
pub fn renderer_failed(error: &dyn Display) -> Option<PathBuf> {
    let target = TARGET.get()?;
    let mut text = Capped::new(ERROR_CAP);
    let _ = write!(text, "{error}");
    let event = Event::Renderer {
        error: clean::error_text(&text.text),
    };
    log_event(target, &event, true).then(|| target.log.clone())
}

/// Runs inside the panic hook, where a panic of its own would end the
/// process: nothing here may panic, or wait for a lock without end.
fn log_panic(info: &PanicHookInfo<'_>) {
    let Some(target) = TARGET.get() else { return };
    let thread = std::thread::current();
    let location = info.location().map(|at| {
        let file = clean::source_path(at.file());
        format!("{file}:{}:{}", at.line(), at.column())
    });
    let event = Event::Panic {
        thread: thread.name().unwrap_or("(no name)"),
        location: location.unwrap_or_default(),
        // A message made while running (a `String`) may hold a map's text.
        message: info.payload().downcast_ref::<&'static str>().copied(),
    };
    log_event(target, &event, thread.id() == target.main);
}

/// Add `event`, with a backtrace from here, to the log; `down`: the app
/// ends with it. Whether the entry was written.
fn log_event(target: &Target, event: &Event<'_>, down: bool) -> bool {
    let trace = Backtrace::force_capture();
    // The long form (`#`) has the addresses: a release build has no names.
    let text = record(event, &format_args!("{trace:#}"), target.home.as_deref());
    let turn = writer();
    let written = turn.is_some() && append(&target.log, &text).is_ok();
    if down && OWN_WINDOW.load(Ordering::SeqCst) {
        mark_down(&target.log, written);
    }
    written
}

/// The turn to write, as several threads may panic at once. Given up after
/// two seconds, so no thread waits for ever behind another one's write. The
/// write itself has no limit: a disk that hangs holds up that thread.
fn writer() -> Option<MutexGuard<'static, ()>> {
    static WRITER: Mutex<()> = Mutex::new(());
    for _ in 0..200 {
        match WRITER.try_lock() {
            Ok(turn) => return Some(turn),
            Err(TryLockError::Poisoned(turn)) => return Some(turn.into_inner()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    None
}

/// The entry for `event`, at most [`RECORD_CAP`] bytes.
fn record(event: &Event<'_>, trace: &dyn Display, home: Option<&str>) -> String {
    let mut out = format!(
        "{HEAD}\nTime: {:.0}\nVersion: {}\nSystem: {} {}\n",
        jiff::Timestamp::now(),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    // Writing to a string cannot fail.
    let _ = match event {
        Event::Panic {
            thread,
            location,
            message,
        } => writeln!(
            out,
            "Event: panic\nThread: {thread}\nLocation: {location}\nMessage: {}",
            message.unwrap_or("(left out: it may hold text from a map)")
        ),
        Event::Renderer { error } => writeln!(out, "Event: renderer failure\nError: {error}"),
    };
    // The system loads the app at a random address: with one known
    // function, the others can be found from theirs.
    let known = install as fn(PathBuf) as usize;
    let _ = writeln!(out, "Reference: crash_log::install at {known:#x}");
    out.push_str("Backtrace:\n");
    let room = RECORD_CAP.saturating_sub(out.len() + CUT.len() + 2);
    let mut raw = Capped::new(room);
    let _ = write!(raw, "{trace}");
    if raw.cut {
        // A path cut short could end in the name of a folder.
        raw.text
            .truncate(raw.text.rfind('\n').map_or(0, |at| at + 1));
    }
    out.push_str(&clean::backtrace(&raw.text));
    if raw.cut {
        out.push_str(CUT);
        out.push('\n');
    }
    out.push('\n');
    clean::without_home(&out, home)
}

/// Text that stops growing at `cap` bytes, and ends the writing there.
struct Capped {
    text: String,
    cap: usize,
    cut: bool,
}

impl Capped {
    fn new(cap: usize) -> Self {
        Self {
            text: String::new(),
            cap,
            cut: false,
        }
    }
}

impl fmt::Write for Capped {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let room = self.cap.saturating_sub(self.text.len());
        let fits = s.floor_char_boundary(room);
        self.text.push_str(&s[..fits]);
        if fits < s.len() {
            self.cut = true;
            return Err(fmt::Error);
        }
        Ok(())
    }
}

/// Add `text` to the end of `log`, letting the oldest entries go. The file
/// is replaced whole, readable by the user only.
fn append(log: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = log.parent() {
        crate::recovery::create_private_dir(dir)?;
    }
    let mut all = tail(log)?;
    all.extend_from_slice(text.as_bytes());
    atomic_write(log, true, |file| file.write_all(newest(&all)))
}

/// The last [`CAP`] bytes of `log`; nothing when there is none yet.
fn tail(log: &Path) -> io::Result<Vec<u8>> {
    let mut file = match File::open(log) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        file => file?,
    };
    let from = file.metadata()?.len().saturating_sub(CAP as u64);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(CAP as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The newest whole entries of `log` that fit in [`CAP`] bytes.
fn newest(log: &[u8]) -> &[u8] {
    if log.len() <= CAP {
        return log;
    }
    let log = &log[log.len() - CAP..];
    let head = HEAD.as_bytes();
    let first = log.windows(head.len()).position(|at| at == head);
    &log[first.unwrap_or(0)..]
}

/// Leave the mark that the app went down; `logged`: with an entry in
/// `log`. A mark that is there already stays as it is; only a new file is
/// written, never one a link points to.
fn mark_down(log: &Path, logged: bool) {
    if let Ok(mut mark) = File::create_new(log.with_file_name(DOWN_FILE))
        && logged
    {
        let _ = mark.write_all(b"logged");
    }
}

/// What the running app knows of the log.
#[derive(Debug, Default)]
pub struct CrashLog {
    /// The log, whether or not there is one yet; `None` without a data
    /// folder (and in tests, unless asked for).
    pub path: Option<PathBuf>,
    /// The app went down last time and the user was not told yet; whether
    /// that is in the log.
    untold: Option<bool>,
}

/// Give `app` the log at `path`, and see whether the app went down last
/// time: told once, by [`tell`].
pub fn attach(app: &mut ReasonCraftApp, path: Option<PathBuf>) {
    let untold = path.as_ref().and_then(|log| {
        let mark = log.with_file_name(DOWN_FILE);
        let logged = fs::symlink_metadata(&mark).ok()?.len() > 0 && log.is_file();
        fs::remove_file(&mark).ok().map(|()| logged)
    });
    app.crash_log = CrashLog { path, untold };
}

/// Say in the status bar that the app went down last time and where the
/// log is. The note goes by itself after some seconds, so it waits until
/// no dialog covers the window and the restored maps are there.
pub(crate) fn tell(app: &mut ReasonCraftApp) {
    let busy = app.dialog_open() || app.recovery_offer.is_some() || app.restoring.is_some();
    if busy {
        return;
    }
    let Some(logged) = app.crash_log.untold.take() else {
        return;
    };
    let note = match &app.crash_log.path {
        Some(log) if logged => {
            let mut args = FluentArgs::new();
            args.set("path", log.display().to_string());
            t_args("crash.last_time", &args)
        }
        _ => t("crash.last_time_no_log"),
    };
    crate::shell::statusbar::add_note(app, note);
}

/// The environment variable that makes a debug build panic at its start,
/// for the test of the crash log in the real app: before the `claim` on the
/// window, or once the `window` is its own.
pub const PANIC_VAR: &str = "REASONCRAFT_DEBUG_PANIC";

/// Panic if a test asked for it `at` this point (debug builds, see
/// [`PANIC_VAR`]).
pub fn panic_if_asked(at: &str) {
    #[cfg(debug_assertions)]
    if std::env::var_os(PANIC_VAR).is_some_and(|asked| asked == at) {
        panic!("asked to panic (test)");
    }
    #[cfg(not(debug_assertions))]
    let _ = at;
}

#[cfg(test)]
mod tests;
