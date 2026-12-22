//! Exports: the export and page setup dialogs, export jobs, Copy as image
//! and Print.
//!
//! What an export draws from is taken here, on the UI thread: the scene
//! (text is measured with egui) or a copy of the document, with a copy of
//! the assets. The rest runs on a worker (see [`crate::export::ExportJobs`]).

use std::path::PathBuf;

use eframe::egui;
use reasoncraft_core::{Item, layout};

use crate::app::ReasonCraftApp;
use crate::canvas::measure::{EguiMeasure, MeasureCache};
use crate::export::{
    ExportError, ExportFormat, ExportOptions, ExportRequest, ExportScope, ExportTheme, ExportWork,
    FormatKind, Make, Notice, Outcome, PageSetup, Picture,
};
use crate::file_ops::{Modal, with_extension};
use crate::i18n::{FluentArgs, language_of, t, t_args};
use crate::scene::{Scene, SceneOptions, build_scene};
use crate::shell::export_dialog::ExportDialog;
use crate::theme::Tokens;

/// Open the export dialog for an image format; a text format asks for a
/// file right away.
pub(super) fn open(app: &mut ReasonCraftApp, format: ExportFormat) {
    if format.is_image() {
        let mut options = app.settings.export;
        if app.active_tab().selection.is_none() {
            options.scope = ExportScope::Map;
        }
        let dialog = ExportDialog::export(format, options, app.settings.page_setup);
        app.export_dialog = Some(dialog);
    } else {
        let request = ExportRequest {
            format,
            options: app.settings.export,
            page: app.settings.page_setup,
        };
        run(app, request);
    }
}

/// Remember the request's options, ask where to save and start the export.
pub(super) fn run_request(app: &mut ReasonCraftApp, request: ExportRequest) {
    app.export_dialog = None;
    app.settings.export = request.options;
    if request.format == ExportFormat::Pdf {
        app.settings.page_setup = request.page;
    }
    run(app, request);
}

pub(super) fn open_page_setup(app: &mut ReasonCraftApp) {
    app.export_dialog = Some(ExportDialog::page_setup(app.settings.page_setup));
}

pub(super) fn set_page_setup(app: &mut ReasonCraftApp, page: PageSetup) {
    app.settings.page_setup = page;
    app.export_dialog = None;
}

/// Put the map on the clipboard as an image (2x, in the export scope and
/// theme).
pub(super) fn copy_as_image(app: &mut ReasonCraftApp) {
    let tokens = tokens_for(app, app.settings.export.theme);
    let only = scope_item(app, app.settings.export.scope);
    let picture = picture(app, only, tokens);
    let sink = app.export.clipboard.clone();
    let options = ExportOptions {
        png_scale: 2,
        transparent: false,
        ..ExportOptions::default()
    };
    start(app, options, Make::Copy { picture, sink });
}

/// Make a PDF with the saved page setup and open it to print.
pub(super) fn print(app: &mut ReasonCraftApp) {
    let options = app.settings.export;
    let tokens = tokens_for(app, options.theme);
    let picture = picture(app, None, tokens);
    let dir = app.export.print_dir.clone();
    start(app, options, Make::Print { picture, dir });
}

/// The answer to "replace the existing file?" for an export.
pub(super) fn resolve_replace(app: &mut ReasonCraftApp, replace: bool) {
    let Some(Modal::ConfirmExportReplace { path, request }) = app.modal.take() else {
        return;
    };
    if replace {
        export_to(app, request, path);
    }
}

/// The answer to "finishing exports" while the window closes: true quits
/// now, false keeps the window open.
pub(super) fn resolve_closing(app: &mut ReasonCraftApp, quit: bool) {
    if app.modal != Some(Modal::ExportsRunning) {
        return;
    }
    app.modal = None;
    if quit && let_go(app) {
        app.export.stop();
    }
}

/// Show the folder of the last exported file.
pub(super) fn open_folder(app: &mut ReasonCraftApp) {
    let Some(Notice::Saved(path)) = &app.export.notice else {
        return;
    };
    let Some(dir) = path.parent() else { return };
    if let Err(e) = app.link_opener.open(&dir.to_string_lossy()) {
        show_error(app, ExportError::Open(e));
    }
}

/// Ask where `request` goes and start it. A cancelled dialog does nothing.
/// When the extension had to be added and that file exists, ask before
/// replacing it: the dialog only checked the name without it.
fn run(app: &mut ReasonCraftApp, request: ExportRequest) {
    let format = request.format;
    let suggested = format!("{}.{}", app.active_tab().file_stem(), format.extension());
    let Some(chosen) = app.dialogs.pick_export(format, &suggested) else {
        return;
    };
    let path = with_extension(chosen.clone(), format.extension());
    if path != chosen && path.exists() {
        app.modal = Some(Modal::ConfirmExportReplace { path, request });
        return;
    }
    export_to(app, request, path);
}

/// Start `request`, written to `path`.
fn export_to(app: &mut ReasonCraftApp, request: ExportRequest, path: PathBuf) {
    let ExportRequest {
        format,
        options,
        page,
    } = request;
    let make = match format.kind() {
        FormatKind::Image(format) => {
            let only = scope_item(app, options.scope);
            let picture = picture(app, only, tokens_for(app, options.theme));
            Make::Image {
                format,
                picture,
                path,
            }
        }
        FormatKind::Text(format) => Make::Text {
            format,
            doc: Box::new(app.active_tab().doc.clone()),
            outline: app.settings.outline,
            path,
        },
    };
    app.export.start(ExportWork {
        options,
        page,
        make,
    });
}

/// Start `make` with the saved page setup.
fn start(app: &mut ReasonCraftApp, options: ExportOptions, make: Make) {
    let page = app.settings.page_setup;
    app.export.start(ExportWork {
        options,
        page,
        make,
    });
}

/// The item an image export in `scope` shows with what is under it:
/// `None` (the whole map) for the map scope or when nothing is selected.
fn scope_item(app: &ReasonCraftApp, scope: ExportScope) -> Option<Item> {
    match scope {
        ExportScope::Map => None,
        ExportScope::Selection => app.active_tab().selection,
    }
}

/// The colours an export in `theme` uses.
fn tokens_for(app: &ReasonCraftApp, theme: ExportTheme) -> Tokens {
    match theme {
        ExportTheme::Light => Tokens::light(),
        ExportTheme::Current => app.tokens,
    }
}

/// The active map (or `only` and what is under it) as the canvas shows
/// it, at zoom 1 in the colours of `tokens`, with a copy of its images.
fn picture(app: &mut ReasonCraftApp, only: Option<Item>, tokens: Tokens) -> Picture {
    let ReasonCraftApp {
        tabs,
        active,
        settings,
        export_measure: (ctx, cache),
        egui_ctx,
        ..
    } = app;
    let tab = &tabs[*active];
    let params = settings.layout_params();
    let opts = SceneOptions {
        show_markers: settings.show_markers,
        numbers: settings.show_numbers,
        eval_shading: settings.eval_shading,
        connector_style: settings.connector_style,
        only,
        ..SceneOptions::export(tokens, language_of(&tab.doc.meta.language))
    };
    let build = |ctx: &egui::Context, cache: &mut MeasureCache| -> Scene {
        let measure = EguiMeasure::new(ctx, cache);
        let lay = layout(&tab.doc, &measure, &params);
        build_scene(&tab.doc, &lay, &opts, &measure)
    };
    // Measured in a context of the export's own (same fonts) at the
    // display's own pixels per point: the window's context rounds text to
    // its pixels, which also follow the UI scale, and an export must not.
    // So at 100 % the export matches the screen on any display.
    let native = egui_ctx
        .as_ref()
        .and_then(|c| c.input(|i| i.viewport().native_pixels_per_point))
        .unwrap_or(1.0);
    let mut input = egui::RawInput::default();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(native);
    let mut scene = None;
    let mut output = ctx.run_ui(input, |ui| {
        scene = Some(build(ui.ctx(), cache));
    });
    // Nothing is drawn: the font atlas this frame made is not needed.
    output.textures_delta.clear();
    let scene = scene.unwrap_or(Scene {
        shapes: Vec::new(),
        bounds: egui::Rect::ZERO,
    });
    Picture {
        scene,
        assets: tab.assets.clone(),
        tokens,
    }
}

/// The window is closing and every tab is resolved: close now, or keep
/// the window open with a waiting prompt until the running exports finish.
/// An export error not shown yet (it failed behind another prompt) stops
/// the close: the next [`poll_exports`] shows it.
pub(crate) fn close_after_exports(app: &mut ReasonCraftApp) {
    if app.export.busy() {
        app.modal = Some(Modal::ExportsRunning);
        return;
    }
    app.modal = None;
    if app.export.waiting_errors.is_empty() {
        let_go(app);
    } else {
        app.close_needs_user();
    }
}

/// Let the window go, unless files were handed to it that are not open
/// yet: they were accepted for a window that stays, so the close stops
/// (they open now, the dialogs being cleared) and the status bar says why.
/// Whether the window was let go.
fn let_go(app: &mut ReasonCraftApp) -> bool {
    if crate::instance::files_to_open(app) {
        app.modal = None;
        let paths = crate::instance::take_waiting(app);
        crate::file_ops::open_handed_over(app, paths);
        crate::shell::statusbar::add_note(app, t("instance.close_stopped"));
        app.close_needs_user();
        false
    } else {
        app.confirm_close();
        true
    }
}

/// Picks up the exports that ended: a notice for a written file or a
/// copied image, the PDF viewer for a print, an error message otherwise.
/// A close waiting for the exports goes ahead once they are done, unless
/// one failed: then its message shows and the window stays open.
pub fn poll_exports(app: &mut ReasonCraftApp) {
    for result in app.export.finished() {
        match result {
            Ok(Outcome::Saved(path)) => app.export.notice = Some(Notice::Saved(path)),
            Ok(Outcome::SavedWithNote(path, key)) => {
                app.export.notice = Some(Notice::Saved(path));
                app.status_note = Some(t(key));
            }
            Ok(Outcome::Copied) => app.export.notice = Some(Notice::Copied),
            Ok(Outcome::ReadyToPrint(path)) => {
                if let Err(e) = app.link_opener.open(&path.to_string_lossy()) {
                    show_error(app, ExportError::Open(e));
                }
            }
            Err(e) => show_error(app, e),
        }
    }
    if app.modal == Some(Modal::ExportsRunning) && !app.export.busy() {
        app.modal = None;
        if app.export.waiting_errors.is_empty() {
            let_go(app);
            return;
        }
        app.close_needs_user();
    }
    if !app.dialog_open()
        && let Some(err) = app.export.waiting_errors.pop_front()
    {
        show_error(app, err);
    }
}

/// Shows `err`, or keeps it for later while a dialog is open (a message,
/// the export dialog or the link editor, whose work a message would end).
fn show_error(app: &mut ReasonCraftApp, err: ExportError) {
    if app.dialog_open() {
        app.export.waiting_errors.push_back(err);
        return;
    }
    let mut args = FluentArgs::new();
    args.set("detail", err.detail());
    app.modal = Some(Modal::Error {
        title: t("export.error.title"),
        message: t_args(err.key(), &args),
    });
}
