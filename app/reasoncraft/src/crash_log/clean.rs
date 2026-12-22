//! Takes what names a person or a machine out of the crash log. Source
//! paths in a panic's location and backtrace start with a folder of the
//! machine that built the app; the same machine, when someone builds the
//! app for themselves.

/// The parts of a source path (with `/` separators) after which nothing
/// names a machine: `(marker, how many folders to skip after it)`.
const SOURCES: [(&str, usize); 4] = [
    // The standard library: `/rustc/<commit>/library/…`.
    ("/rustc/", 1),
    ("/rustlib/src/rust/", 0),
    // What the standard library is built with.
    ("/rust/deps/", 0),
    // Crates: `~/.cargo/registry/src/<index>/<crate>-<version>/…`.
    ("/registry/src/", 1),
];

/// This repository's own folders, kept from here on.
const OWN: [&str; 2] = ["app/reasoncraft/", "crates/reasoncraft_"];

/// The part of the source path `path` that names no machine or person, with
/// `/` separators: from the crate's folder on. `None` for any other path.
fn known_source(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    for (marker, skip) in SOURCES {
        let Some(at) = path.rfind(marker) else {
            continue;
        };
        let mut rest = &path[at + marker.len()..];
        for _ in 0..skip {
            rest = rest.split_once('/')?.1;
        }
        return Some(rest.to_owned());
    }
    OWN.iter()
        .filter_map(|own| path.rfind(own))
        .max()
        .map(|at| path[at..].to_owned())
}

/// `path` (a `:line:column` after it is fine) without the folders of the
/// machine it was built on; only the file's name when its folders are not
/// known to be harmless.
pub(super) fn source_path(path: &str) -> String {
    known_source(path).unwrap_or_else(|| {
        let name = path.rsplit(['/', '\\']).next();
        name.unwrap_or_default().to_owned()
    })
}

/// A backtrace as std prints it, with each `at <path>` line shortened.
pub(super) fn backtrace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let symbol = line.trim_start();
        match symbol.strip_prefix("at ") {
            Some(path) => {
                out.push_str(&line[..line.len() - symbol.len()]);
                out.push_str("at ");
                out.push_str(&source_path(path));
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// An error's text (the renderer's or the system's) without paths: a
/// source path is shortened, any other becomes `<path>`.
pub(super) fn error_text(text: &str, home: Option<&str>) -> String {
    let text = without_home(text, home);
    let words = text.split(' ').map(|word| {
        let bare = word.trim_start_matches(['"', '\'', '(', '`']);
        match known_source(word) {
            Some(known) => known,
            None if bare.starts_with(['/', '~']) || bare.contains('\\') => "<path>".to_owned(),
            None => word.to_owned(),
        }
    });
    words.collect::<Vec<_>>().join(" ")
}

/// `text` with the folder `home` written as `~`, whichever separators it
/// has there (and, on Windows, whichever case).
pub(super) fn without_home(text: &str, home: Option<&str>) -> String {
    let home = home.unwrap_or_default().trim_end_matches(['/', '\\']);
    // Not a folder of its own (`/`, `C:\`, unset): nothing to hide.
    if !home.contains(['/', '\\']) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if let Some(after) = strip_folder(rest, home) {
            out.push('~');
            rest = after;
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

/// What follows `folder` at the start of `text`, if it is there as a whole
/// (`/home/ann` is not at the start of `/home/anna`).
fn strip_folder<'a>(text: &'a str, folder: &str) -> Option<&'a str> {
    let mut rest = text.chars();
    for want in folder.chars() {
        if !same_in_path(rest.next()?, want) {
            return None;
        }
    }
    let rest = rest.as_str();
    let ends = |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    rest.chars().next().is_none_or(ends).then_some(rest)
}

fn same_in_path(a: char, b: char) -> bool {
    let separator = |c| c == '/' || c == '\\';
    a == b
        || (separator(a) && separator(b))
        || (cfg!(windows) && a.to_lowercase().eq(b.to_lowercase()))
}
