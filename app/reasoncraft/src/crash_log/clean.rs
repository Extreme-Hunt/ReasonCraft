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

/// The part of `path` after the last of [`SOURCES`] in it: a crate's own
/// path.
fn crate_source(path: &str) -> Option<&str> {
    for (marker, skip) in SOURCES {
        let Some(at) = path.rfind(marker) else {
            continue;
        };
        let mut rest = &path[at + marker.len()..];
        for _ in 0..skip {
            rest = rest.split_once('/')?.1;
        }
        return Some(rest);
    }
    None
}

/// The part of the source path `path` that names no machine or person, with
/// `/` separators: from the crate's folder on. `None` for any other path.
fn known_source(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    if SOURCES.iter().any(|(marker, _)| path.contains(marker)) {
        return crate_source(&path).map(str::to_owned);
    }
    let at = OWN.iter().filter_map(|own| path.rfind(own)).max()?;
    Some(path[at..].to_owned())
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

/// An error's text (the renderer's or the system's) without paths: that of
/// a crate's source file is shortened, any other becomes `<path>`. A path
/// may hold spaces, so what follows one goes too, up to its closing quote
/// or the end of the line: better too much than a name.
pub(super) fn error_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive(['\n', '\r']) {
        let words = line.trim_end_matches(['\n', '\r']);
        error_line(words, &mut out);
        out.push_str(&line[words.len()..]);
    }
    out
}

fn error_line(mut line: &str, out: &mut String) {
    while let Some((from, to)) = find_path(line) {
        out.push_str(&line[..from]);
        // Same length: a separator takes one byte either way.
        let path = line[from..to].replace('\\', "/");
        let source = crate_source(&path).and_then(|rest| {
            let file = rest.split(char::is_whitespace).next()?;
            let clean = file.contains(".rs") && find_path(file).is_none();
            clean.then_some((file, path.len() - rest.len() + file.len()))
        });
        let (kept, len) = source.unwrap_or(("<path>", path.len()));
        out.push_str(kept);
        line = &line[from + len..];
    }
    out.push_str(line);
}

const QUOTES: [char; 3] = ['"', '\'', '`'];

/// Whether `c` is part of a word: a `/` after one is no path by itself
/// (`3.3/ES`), and a `'` between two is an apostrophe.
fn in_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Where the first path in `line` starts (with the word or the quote it is
/// in) and where it may end.
fn find_path(line: &str) -> Option<(usize, usize)> {
    let (mut word, mut quote, mut before) = (0, None, None);
    for (at, c) in line.char_indices() {
        let after = at + c.len_utf8();
        let next = line[after..].chars().next();
        let root = c == '/' && !in_word(before) && next.is_some_and(|c| !c.is_whitespace());
        if c == '\\' || root {
            let Some((from, mark)) = quote else {
                return Some((word, line.len()));
            };
            // The last quote that can close it: a name may hold one too.
            let ends = |i: &usize| !in_word(line[i + 1..].chars().next());
            let closing = line[after..].rmatch_indices(mark);
            let to = closing.map(|(i, _)| after + i).find(ends);
            return Some((from, to.unwrap_or(line.len())));
        }
        if c.is_whitespace() {
            word = after;
        } else if QUOTES.contains(&c) {
            match quote {
                Some((_, mark)) if mark == c && !in_word(next) => quote = None,
                None if !in_word(before) => quote = Some((after, c)),
                _ => {}
            }
        }
        before = Some(c);
    }
    None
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
