//! How the recent files spell their paths.

use std::path::{Path, PathBuf};

/// How the recent files store `path`: resolved (links and `..` followed)
/// when the file exists, else made absolute. On Windows the resolved form
/// keeps the spelling people know (`C:\`, `\\server\share`), not the
/// `\\?\` one.
pub(super) fn recent_form(path: &Path) -> PathBuf {
    match path.canonicalize() {
        Ok(resolved) => plain(&resolved),
        Err(_) => std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()),
    }
}

/// `path` without the Windows verbatim prefix (`\\?\C:\`, `\\?\UNC\`)
/// where the plain form means the same.
///
/// A `\\?\UNC\` path is always rewritten to the plain `\\server\share`
/// form, however long or odd its names (`dunce` leaves it alone; std adds
/// the verbatim prefix again when the file is opened). Any other path goes
/// to `dunce`, which keeps the verbatim form where the plain one would be
/// invalid (a reserved name, over 260 characters). Other platforms have no
/// such prefix.
pub(super) fn plain(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if let Some(rest) = path.to_str().and_then(|p| p.strip_prefix(r"\\?\UNC\")) {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    dunce::simplified(path).to_path_buf()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn unc_paths_lose_the_verbatim_prefix() {
        assert_eq!(
            plain(Path::new(r"\\?\UNC\srv\share\m\a.rcraft")),
            PathBuf::from(r"\\srv\share\m\a.rcraft")
        );
        assert_eq!(plain(Path::new(r"\\?\C:\x")), PathBuf::from(r"C:\x"));
    }

    #[test]
    fn a_stored_verbatim_entry_is_replaced_not_duplicated() {
        let mut s = Settings::default();
        s.recent_files
            .push(PathBuf::from(r"\\?\UNC\srv\share\m\a.rcraft"));
        s.push_recent(Path::new(r"\\srv\share\m\a.rcraft"));
        assert_eq!(s.recent_files, [PathBuf::from(r"\\srv\share\m\a.rcraft")]);
    }
}
