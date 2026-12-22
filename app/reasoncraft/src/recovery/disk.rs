//! The files of the recovery folder: making a session, writing and
//! removing copies, reading and tidying crashed sessions.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use reasoncraft_core::{Package, Uuid, file};

use super::{RecoveredDoc, RecoveryMeta};

pub(super) const LOCK_FILE: &str = "session.lock";

/// Make session `session`'s folder in `dir` with its lock file locked. The
/// lock file is made and locked under a temporary name, then renamed into
/// place: a folder without `session.lock` is never read as a session, so a
/// new session is never seen with its lock free.
pub(super) fn create_locked_session(dir: &Path, session: Uuid) -> io::Result<File> {
    let folder = dir.join(session.to_string());
    own_private_dir(dir)?;
    own_private_dir(&folder)?;
    let staging = folder.join("session.lock.tmp");
    let made = File::create(&staging).and_then(|lock| {
        lock.try_lock()?;
        fs::rename(&staging, folder.join(LOCK_FILE))?;
        Ok(lock)
    });
    if made.is_err() {
        let _ = fs::remove_dir_all(&folder);
    }
    made
}

/// Make `dir` and any missing parents, on Unix with mode 0700, so other
/// users cannot list or read what is in them. One that is there keeps its
/// mode.
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

/// [`create_private_dir`], and on Unix a `dir` that was there is set to
/// mode 0700 too: the recovery folder and its sessions are the app's own.
fn own_private_dir(dir: &Path) -> io::Result<()> {
    create_private_dir(dir)?;
    #[cfg(unix)]
    fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// Write `tab_key`'s document and meta into `folder`, each to a temp file
/// renamed into place, so a crash mid-write leaves the last copy intact.
/// Only the user may read them (mode 0600 on Unix).
/// A session folder that went missing is not made again: it would have no
/// lock, and its copies would look crashed.
pub(super) fn write_entry(
    folder: &Path,
    tab_key: Uuid,
    pkg: &Package,
    meta: &RecoveryMeta,
) -> io::Result<()> {
    if !folder.join(LOCK_FILE).is_file() {
        let gone = crate::i18n::t("recovery.session_gone");
        return Err(io::Error::new(io::ErrorKind::NotFound, gone));
    }
    let copy = folder.join(format!("{tab_key}.rcraft"));
    file::save_package_private(pkg, &copy).map_err(io::Error::other)?;
    let json = serde_json::to_vec_pretty(meta).map_err(io::Error::other)?;
    let meta = folder.join(format!("{tab_key}.json"));
    file::atomic_write(&meta, true, |f| f.write_all(&json))
}

/// Remove `tab_key`'s files from `folder`; `tidy`: then remove an orphan's
/// folder if it is empty and its lock can be taken. The copy goes first: on
/// its own it would be offered, its metadata alone is not.
pub(super) fn remove_entry(folder: &Path, tab_key: Uuid, tidy: bool) -> io::Result<()> {
    remove_file(&folder.join(format!("{tab_key}.rcraft")))?;
    remove_file(&folder.join(format!("{tab_key}.json")))?;
    if tidy && let Some(lock) = take_lock(folder) {
        remove_if_empty(folder, lock);
    }
    Ok(())
}

fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

pub(super) fn is_lock_file(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == LOCK_FILE)
}

/// `folder`'s session lock, when nobody holds it. A folder without a lock
/// file is not a crashed session (it is being removed): `None`.
pub(super) fn take_lock(folder: &Path) -> Option<File> {
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(folder.join(LOCK_FILE))
        .ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}

/// Delete the files of the session `folder` but for its lock and the
/// copies of the tabs `keep`; whether nothing else is left. Each is tried,
/// even after one fails. The copies go first, and metadata only once its
/// copy went (see [`remove_entry`]).
pub(super) fn clear_session(folder: &Path, keep: &[Uuid]) -> bool {
    let Ok(files) = fs::read_dir(folder) else {
        return false;
    };
    // An entry that cannot be read counts as one left.
    let mut all_read = true;
    let mut paths: Vec<PathBuf> = files
        .filter_map(|file| file.map_err(|_| all_read = false).ok())
        .map(|file| file.path())
        .filter(|path| !is_lock_file(path))
        .collect();
    let has_ext = |path: &Path, ext: &str| path.extension().is_some_and(|e| e == ext);
    paths.sort_by_key(|path| !has_ext(path, "rcraft"));
    let delete = |path: &PathBuf| {
        let stem = path.file_stem();
        let kept = (keep.iter()).any(|key| stem.is_some_and(|s| s == key.to_string().as_str()));
        let has_copy = has_ext(path, "json") && path.with_extension("rcraft").exists();
        !kept && !has_copy && fs::remove_file(path).is_ok()
    };
    let left = paths.iter().filter(|path| !delete(path)).count();
    all_read && left == 0
}

/// The autosaved documents in `folder`: each `<tab_key>.rcraft`, also one
/// whose metadata is gone or cannot be read (that gets a stand-in).
pub(super) fn entries(folder: &Path, session: Uuid) -> Vec<RecoveredDoc> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|file| {
            let package = file.path();
            if package.extension()? != "rcraft" || !package.is_file() {
                return None;
            }
            let tab_key = package.file_stem()?.to_str()?.parse().ok()?;
            let stored = fs::read(package.with_extension("json")).ok();
            let meta = stored.and_then(|m| serde_json::from_slice(&m).ok());
            Some(RecoveredDoc {
                session,
                tab_key,
                meta_lost: meta.is_none(),
                meta: meta.unwrap_or_else(|| stand_in(&package)),
                package,
            })
        })
        .collect()
}

/// Metadata for the copy `package`, whose own is lost: a general title,
/// no file (so it is restored untitled), and when the copy was written.
fn stand_in(package: &Path) -> RecoveryMeta {
    let written = super::file_mtime(package).and_then(|t| Timestamp::try_from(t).ok());
    RecoveryMeta {
        original: None,
        original_mtime: None,
        title: crate::i18n::t("recovery.no_title"),
        saved_at: written.unwrap_or_else(Timestamp::now),
    }
}

/// Remove an orphaned session folder, whose `lock` is held, when only its
/// lock file, leftover temp files and metadata without a copy are in it. The lock file goes last.
pub(super) fn remove_if_empty(folder: &Path, lock: File) {
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    let leftovers: Vec<PathBuf> = files.flatten().map(|f| f.path()).collect();
    let leftover = |p: &Path| match p.extension() {
        Some(e) if e == "json" => !p.with_extension("rcraft").exists(),
        e => is_lock_file(p) || e.is_some_and(|e| e == "tmp"),
    };
    let only_leftovers = leftovers.iter().all(|p| leftover(p));
    if !only_leftovers {
        return;
    }
    for path in leftovers.iter().filter(|p| !is_lock_file(p)) {
        let _ = fs::remove_file(path);
    }
    drop(lock);
    let _ = fs::remove_file(folder.join(LOCK_FILE));
    let _ = fs::remove_dir(folder);
}
