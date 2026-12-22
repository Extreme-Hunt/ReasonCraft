//! Reading `.rcraft` files.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use zip::result::ZipError;

use super::{
    DOCUMENT_ENTRY, FileError, GENERATOR_FIELD, IMAGES_DIR, MAX_ASSET_BYTES, MAX_DOCUMENT_BYTES,
    MAX_JSON_VALUES, MAX_TOTAL_BYTES, REPAIRED_FIELD, sanitize, zip_to_io,
};
use crate::essay::EssaySlot;
use crate::ids::Item;
use crate::model::{Document, SCHEMA_VERSION};
use crate::package::{Assets, Package, asset_key};

/// Reads only the schema version, so newer files are recognised even when
/// the rest of their structure is unknown.
#[derive(Deserialize)]
struct Probe {
    schema_version: u32,
}

pub fn open(path: &Path) -> Result<Document, FileError> {
    open_package(path).map(|p| p.doc)
}

/// Open a `.rcraft` file. A damaged file whose JSON parses but whose
/// structure is inconsistent is refused as [`FileError::Malformed`].
///
/// What a hostile or damaged file holds is bounded, and
/// [`Package::cut_on_open`] says when something had to give: texts are cut
/// to their caps ([`crate::caps`]); branches nested deeper than
/// [`crate::MAX_DEPTH`] levels are moved to the parking area; links that are too long, unknown JSON
/// fields past [`super::MAX_EXTRA_BYTES`] in all, entries with unsafe names,
/// all but the first of entries with one name, and image entries whose name
/// is not the content key of their bytes are left out, and so is any entry
/// but the document whose bytes are damaged (the image shows as missing).
pub fn open_package(path: &Path) -> Result<Package, FileError> {
    open_package_file(File::open(path)?)
}

/// [`open_package`] of a file the caller opened (to read its modification
/// time first, say).
pub fn open_package_file(file: File) -> Result<Package, FileError> {
    read_with_limits(file, MAX_DOCUMENT_BYTES, MAX_ASSET_BYTES, MAX_TOTAL_BYTES)
}

/// Why an entry was not read.
enum EntryError {
    /// Its bytes are damaged (a wrong checksum, broken compression): only
    /// the document is required, any other such entry is left out.
    Damaged(String),
    /// Past a size limit: the whole file is refused.
    TooLarge(String),
}

impl From<EntryError> for FileError {
    fn from(e: EntryError) -> Self {
        match e {
            EntryError::Damaged(why) | EntryError::TooLarge(why) => FileError::Malformed(why),
        }
    }
}

/// Reads all of `entry`. Too large when it exceeds `limit` bytes or
/// would push the running `total` past `total_limit`.
fn read_capped(
    entry: impl Read,
    what: &str,
    limit: u64,
    total: &mut u64,
    total_limit: u64,
) -> Result<Vec<u8>, EntryError> {
    let mut buf = Vec::new();
    // Never read past what the total still allows, nor one byte past the
    // entry limit (that byte tells "exactly at" from "over").
    let allowed = limit.min(total_limit.saturating_sub(*total));
    let read = entry
        .take(allowed.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| EntryError::Damaged(format!("{what}: {e}")))? as u64;
    if read > limit {
        return Err(EntryError::TooLarge(format!(
            "{what} is larger than {limit} bytes"
        )));
    }
    if read > allowed {
        return Err(EntryError::TooLarge(format!(
            "the file holds more than {total_limit} bytes"
        )));
    }
    *total += read;
    Ok(buf)
}

/// An upper bound on the JSON values in `json`, without parsing it: one,
/// plus one for each `,`, `[` and `{` outside strings (every value but the
/// first in an array or object follows one of them; `:` pairs a key with
/// its value). Malformed JSON is left for the parser to refuse.
fn json_values(json: &str) -> usize {
    let (mut n, mut in_string, mut escaped) = (1, false, false);
    for b in json.bytes() {
        match (in_string, escaped, b) {
            (true, true, _) => escaped = false,
            (true, false, b'\\') => escaped = true,
            (true, false, b'"') => in_string = false,
            (true, false, _) => {}
            (false, _, b'"') => in_string = true,
            (false, _, b',' | b'[' | b'{') => n += 1,
            (false, _, _) => {}
        }
    }
    n
}

/// Whether `key` is `"<sha256 of bytes>.<ext>"`.
fn key_matches(key: &str, bytes: &[u8]) -> bool {
    key.split_once('.')
        .is_some_and(|(_, ext)| asset_key(ext, bytes) == key)
}

/// [`open_package_file`] with explicit caps on the uncompressed document,
/// each image asset and the total.
pub(super) fn read_with_limits(
    file: File,
    doc_limit: u64,
    asset_limit: u64,
    total_limit: u64,
) -> Result<Package, FileError> {
    let mut zip = zip::ZipArchive::new(file).map_err(|e| match e {
        ZipError::Io(e) => FileError::Io(e),
        _ => FileError::NotAReasonCraftFile,
    })?;
    let mut total = 0;
    let bytes = match zip.by_name(DOCUMENT_ENTRY) {
        Ok(entry) => read_capped(entry, "the document", doc_limit, &mut total, total_limit)
            .map_err(FileError::from)?,
        Err(ZipError::FileNotFound) => return Err(FileError::MissingDocument),
        Err(e) => return Err(zip_to_io(e)),
    };
    let text = String::from_utf8(bytes).map_err(|e| FileError::Malformed(e.to_string()))?;
    if json_values(&text) > MAX_JSON_VALUES {
        return Err(FileError::Malformed(format!(
            "the document holds more than {MAX_JSON_VALUES} values"
        )));
    }
    let probe: Probe =
        serde_json::from_str(&text).map_err(|e| FileError::Malformed(e.to_string()))?;
    if probe.schema_version > SCHEMA_VERSION {
        return Err(FileError::NewerVersion {
            found: probe.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    let mut doc: Document =
        serde_json::from_str(&text).map_err(|e| FileError::Malformed(e.to_string()))?;
    doc.validate().map_err(FileError::Malformed)?;
    // Not part of the document: saving writes this build's.
    let generator = match doc.extra.remove(GENERATOR_FIELD) {
        Some(serde_json::Value::String(name)) => {
            Some(crate::caps::capped(&name, crate::caps::MAX_META_CHARS).to_owned())
        }
        _ => None,
    };
    let repaired = doc.extra.remove(REPAIRED_FIELD) == Some(true.into());
    let (boxes, cards) = (&doc.boxes, &doc.cards);
    doc.essay.salvage_orphans(|slot| match slot {
        EssaySlot::Item(Item::Box(b)) => boxes.contains_key(b),
        EssaySlot::Item(Item::Card(c)) => cards.contains_key(c),
        EssaySlot::Intro | EssaySlot::Conclusion => true,
    });
    let parked_on_open = doc.park_too_deep();
    let mut cut_on_open = doc.cap_texts();
    cut_on_open |= sanitize::drop_large_extras(&mut doc);

    let mut assets = Assets::default();
    let mut other_entries = Vec::new();
    let mut names = HashSet::new();
    for i in 0..zip.len() {
        let entry = match zip.by_index(i) {
            Ok(entry) => entry,
            Err(ZipError::Io(e)) => return Err(FileError::Io(e)),
            // An entry this zip reader cannot open (an unknown compression
            // method, a broken header): left out like a damaged one.
            Err(_) => {
                cut_on_open = true;
                continue;
            }
        };
        let name = entry
            .name()
            .map_err(|e| FileError::Malformed(e.to_string()))?
            .into_owned();
        if name == DOCUMENT_ENTRY || name == IMAGES_DIR {
            continue;
        }
        // Names are written back on save: a path that could leave the
        // folder it is unpacked in (`../x`, `/x`, `C:\x`) is left out.
        if !sanitize::safe_entry_name(&name) {
            cut_on_open = true;
            continue;
        }
        if let Some(key) = name.strip_prefix(IMAGES_DIR) {
            if entry.is_dir() {
                continue;
            }
            let bytes = match read_capped(entry, &name, asset_limit, &mut total, total_limit) {
                Ok(bytes) => bytes,
                Err(EntryError::Damaged(_)) => {
                    cut_on_open = true;
                    continue;
                }
                Err(too_large) => return Err(too_large.into()),
            };
            // Keys are content hashes and the image cache is shared by all
            // tabs: an entry whose bytes do not match its key is dropped
            // (shown as missing) so it cannot stand in for another image.
            if !sanitize::valid_asset_key(key) {
                cut_on_open = true;
            } else if key_matches(key, &bytes) {
                assets.insert_raw(key.to_string(), bytes);
            } else {
                cut_on_open = true;
            }
        } else if names.contains(&name) {
            // Names in different encodings can read the same; a file with
            // two such entries cannot be written: only the first is kept.
            cut_on_open = true;
        } else if entry.is_dir() {
            names.insert(name.clone());
            other_entries.push((name, Vec::new().into()));
        } else {
            match read_capped(entry, &name, total_limit, &mut total, total_limit) {
                Ok(bytes) => {
                    names.insert(name.clone());
                    other_entries.push((name, bytes.into()));
                }
                Err(EntryError::Damaged(_)) => cut_on_open = true,
                Err(too_large) => return Err(too_large.into()),
            }
        }
    }
    assets.mark_unclaimed(&doc);
    Ok(Package {
        doc,
        assets,
        other_entries,
        cut_on_open,
        parked_on_open,
        repaired,
        generator,
    })
}
