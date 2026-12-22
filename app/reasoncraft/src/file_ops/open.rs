//! Opening maps: from the dialog, the recent files, the command line and
//! later launches; finding the tab that shows a file.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use reasoncraft_core::Uuid;

use super::open_job::{OpenFrom, start_all, start_open};
use super::{remove_tab, tab_index};
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;

/// Ask for a file and open it.
pub fn open_with_dialog(app: &mut ReasonCraftApp) {
    if let Some(path) = app.dialogs.pick_open() {
        open_into_app(app, &path);
    }
}

/// Open `path` in a tab, or show why it cannot be opened (no tab changes).
/// The file is read on a worker and lands in a later frame.
pub fn open_into_app(app: &mut ReasonCraftApp, path: &Path) {
    start_open(app, path, OpenFrom::Dialog);
}

/// Open `path` from the recent-files list. When it cannot be opened, say
/// why; when it is gone, it also leaves the list.
pub fn open_recent(app: &mut ReasonCraftApp, path: &Path) {
    start_open(app, path, OpenFrom::Recent);
}

/// Open the files named on the command line; the first one that fails to
/// open (also one that does not exist, or a folder) is shown.
pub fn open_paths(app: &mut ReasonCraftApp, args: impl IntoIterator<Item = OsString>) {
    let paths = args.into_iter().map(PathBuf::from);
    if start_all(app, paths, OpenFrom::CommandLine) {
        // The recovery prompt of this start shows once the files landed
        // and an error is closed.
        crate::recovery::defer_offer(app);
    }
}

/// Open the files a later launch handed over (see [`crate::instance`]),
/// leaving the backstage so they show; the first that fails is shown.
pub fn open_handed_over(app: &mut ReasonCraftApp, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    if app.ribbon_tab == crate::app::RibbonTab::File {
        app.ribbon_tab = crate::app::RibbonTab::Home;
    }
    start_all(app, paths, OpenFrom::HandedOver);
}

/// Whether `tab` shows the file `path`, whose resolved form is `resolved`
/// (links and short names followed; `None` when it cannot be resolved,
/// then only the path as given counts). The tab's own resolved path was
/// kept when it was opened, saved or restored; this never asks the disk,
/// so a tab whose path could not be resolved then is known by that path
/// only.
pub(crate) fn shows_file(tab: &DocTab, path: &Path, resolved: Option<&Path>) -> bool {
    let Some(own) = tab.path.as_deref() else {
        return false;
    };
    if own == path {
        return true;
    }
    resolved.is_some() && tab.resolved_path.as_deref() == resolved
}

/// Tab `key` was just saved: any other tab showing the same file would
/// show what is no longer in it (and Open would find that tab first). It
/// closes when it has no unsaved work, else it becomes an untitled,
/// unsaved copy, so its work stays and no save overwrites the file.
pub(crate) fn release_other_tabs(app: &mut ReasonCraftApp, key: Uuid) {
    let Some(saved) = tab_index(app, key) else {
        return;
    };
    let Some(path) = app.tabs[saved].path.clone() else {
        return;
    };
    let resolved = app.tabs[saved].resolved_path.clone();
    while let Some(j) = (app.tabs.iter())
        .position(|t| t.recovery_key != key && shows_file(t, &path, resolved.as_deref()))
    {
        if app.tabs[j].has_unsaved_work() {
            as_unsaved_copy(&mut app.tabs[j]);
        } else {
            remove_tab(app, j);
        }
    }
}

/// A blank tab nobody has worked in: untitled, with no history, no edit,
/// no image being prepared and only an empty claim (an example or
/// template opened clean is not blank, so it stays).
fn is_untouched(tab: &DocTab) -> bool {
    tab.path.is_none()
        && tab.history.undo.is_empty()
        && tab.history.redo.is_empty()
        && !tab.has_unsaved_work()
        && tab.doc.boxes.len() == 1
        && tab
            .doc
            .boxes
            .get(&tab.doc.root)
            .is_some_and(|b| b.text.is_empty())
}

/// Say above the status bar what opening `pkg` did to it: that something
/// was cut or left out, that it is a repaired recovery copy, that branches
/// were parked. The note stays while the user works in other maps, so it
/// names the file (`name`); `about` is the file it is about.
pub(crate) fn note_changes(
    app: &mut ReasonCraftApp,
    pkg: &reasoncraft_core::Package,
    about: &str,
    name: &str,
) {
    let mut notes = Vec::new();
    if pkg.cut_on_open {
        notes.push(crate::i18n::t("status.open_cut"));
    }
    if pkg.repaired {
        notes.push(crate::i18n::t("status.open_repaired"));
    }
    if pkg.parked_on_open {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("max", reasoncraft_core::MAX_DEPTH);
        notes.push(crate::i18n::t_args("status.open_too_deep", &args));
    }
    if !notes.is_empty() {
        let note = crate::a11y::in_group(name, &notes.join(" "));
        crate::shell::statusbar::add_lasting_note(&mut app.lasting_notes, about, note);
    }
}

/// A document that lost part of its file on opening, or was rearranged by a
/// repair, is an unsaved copy: untitled and dirty, so no save overwrites the
/// file (which still holds what was cut, or the last good map) without the
/// user choosing it in the save dialog.
pub(crate) fn as_unsaved_copy(tab: &mut DocTab) {
    tab.path = None;
    tab.resolved_path = None;
    tab.disk_mtime = None;
    tab.history.saved_marker = None;
}

/// Show a loaded `tab` in place of a tab showing its file without unsaved
/// work (a restored copy of a file open already), else in the active tab
/// when that one is untouched, else in a new tab; it becomes active.
/// Returns its index.
pub(crate) fn place_tab(app: &mut ReasonCraftApp, mut tab: DocTab) -> usize {
    let same_file_tab = tab.path.as_deref().and_then(|path| {
        let resolved = tab.resolved_path.as_deref();
        (app.tabs.iter()).position(|t| !t.has_unsaved_work() && shows_file(t, path, resolved))
    });
    let untouched = Some(app.active).filter(|&i| app.tabs.get(i).is_some_and(is_untouched));
    match same_file_tab.or(untouched) {
        Some(i) => {
            tab.mark_loaded(app.tabs[i].revision());
            app.tabs[i] = tab;
            app.active = i;
        }
        None => {
            app.tabs.push(tab);
            app.active = app.tabs.len() - 1;
        }
    }
    app.active
}
