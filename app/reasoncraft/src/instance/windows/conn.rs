//! One connection over the pipe, whose reads end in time.

use std::cell::Cell;
use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle as _;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Pipes::PeekNamedPipe;

/// A connection: the client's or the server's end of the pipe. A pipe
/// opened without overlapped I/O has no read timeout, so a read first
/// looks whether something arrived, until the deadline.
pub(in crate::instance) struct Conn {
    pipe: File,
    deadline: Cell<Option<Instant>>,
}

/// How often a waiting end looks at the pipe.
const LOOK_EVERY: Duration = Duration::from_millis(5);

/// How long the server waits for the client to take the answer.
const FINISH_TIMEOUT: Duration = Duration::from_secs(2);

impl Conn {
    pub(super) fn new(pipe: File) -> Self {
        Self {
            pipe,
            deadline: Cell::new(None),
        }
    }

    /// How many bytes are there to read; an error once the other end is
    /// gone and everything was read.
    fn arrived(&self) -> io::Result<u32> {
        let mut bytes = 0;
        // SAFETY: a valid pipe handle; writes one u32, copies no data.
        let ok = unsafe {
            PeekNamedPipe(
                self.pipe.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                &raw mut bytes,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(bytes)
    }
}

impl io::Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // On an error the read itself says how the pipe ended.
        while matches!(self.arrived(), Ok(0)) {
            if self.deadline.get().is_some_and(|d| Instant::now() >= d) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(LOOK_EVERY);
        }
        self.pipe.read(buf)
    }
}

impl io::Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pipe.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads on `conn` give up `timeout` from now, however the other end
/// spreads what it sends. Writes have no timeout: the server's one byte
/// fits the pipe's buffer, and a launch's thread is left behind when it
/// takes too long.
pub(in crate::instance) fn set_timeouts(conn: &Conn, timeout: Duration) {
    conn.deadline.set(Some(Instant::now() + timeout));
}

/// Give the client time to read the answer before the pipe closes, which
/// drops what was not read: it is done once it closed its end. (Flushing
/// the pipe would wait for ever on a client that never reads.)
pub(in crate::instance) fn finish(conn: &Conn) {
    let deadline = Instant::now() + FINISH_TIMEOUT;
    while conn.arrived().is_ok() && Instant::now() < deadline {
        std::thread::sleep(LOOK_EVERY);
    }
}
