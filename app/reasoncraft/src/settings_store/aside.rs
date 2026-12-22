//! Keeping a damaged file beside its replacement, as `<name>.bad`, or with
//! a number after it when that exists. The name is taken by making the
//! file, so neither an earlier one nor another copy's is ever replaced.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use reasoncraft_core::file::create_first_new;

/// The most files kept of one name; then none is kept any more.
pub(super) const MAX_KEPT: usize = 999;

/// Move the file `path` aside. `NotFound`: it is gone (another copy of the
/// app moved it). On an error it is where it was.
pub(super) fn move_aside(path: &Path) -> io::Result<PathBuf> {
    let (kept, _) = reserve(path)?;
    or_remove(&kept, std::fs::rename(path, &kept))
}

/// Keep `from`, what the file `path` holds, aside: all of it or nothing.
pub(super) fn copy_aside(path: &Path, mut from: impl Read) -> io::Result<PathBuf> {
    let (kept, mut file) = reserve(path)?;
    let copied = io::copy(&mut from, &mut file).and_then(|_| file.sync_all());
    drop(file);
    or_remove(&kept, copied)
}

fn reserve(path: &Path) -> io::Result<(PathBuf, File)> {
    let name = |n: usize| {
        let mut name = OsString::from(path);
        name.push(".bad");
        if n > 1 {
            name.push(n.to_string());
        }
        PathBuf::from(name)
    };
    create_first_new((1..=MAX_KEPT).map(name), true)
}

/// `kept`, unless filling it failed: then it goes.
fn or_remove(kept: &Path, filled: io::Result<()>) -> io::Result<PathBuf> {
    if filled.is_err() {
        let _ = std::fs::remove_file(kept);
    }
    filled.map(|()| kept.to_path_buf())
}
