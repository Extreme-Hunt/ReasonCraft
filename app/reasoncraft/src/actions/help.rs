//! Help pages in the Text panel, F1's topic, the About page and its log
//! folder.

use crate::app::{ReasonCraftApp, RibbonTab};
use crate::file_ops::Modal;
use crate::help::{HelpPage, START};
use crate::i18n::{FluentArgs, t, t_args};
use crate::settings::TextTab;
use crate::shell::panes::Pane;

/// The About page of the File backstage.
pub(super) fn show_about(app: &mut ReasonCraftApp) {
    app.ribbon_tab = RibbonTab::File;
    if let Some(ctx) = &app.egui_ctx {
        crate::shell::backstage::open_about(ctx);
    }
}

/// Show the folder the crash log is in.
pub(super) fn open_log_folder(app: &mut ReasonCraftApp) {
    let log = app.crash_log.path.as_ref();
    let Some(dir) = log.and_then(|log| log.parent()) else {
        return;
    };
    if let Err(err) = app.link_opener.open(&dir.to_string_lossy()) {
        let mut args = FluentArgs::new();
        args.set("detail", err);
        app.modal = Some(Modal::Error {
            title: t("crash.folder_error.title"),
            message: t_args("crash.folder_error.message", &args),
        });
    }
}

/// F1: the help topic for the part of the window with the keyboard focus.
pub(super) fn context(app: &mut ReasonCraftApp) {
    show(app, HelpPage::Topic(context_topic(app)));
}

/// Show `page` in the Help tab of the Text panel, opening the panel (and
/// leaving the backstage, which hides it).
pub(super) fn show(app: &mut ReasonCraftApp, page: HelpPage) {
    if app.ribbon_tab == RibbonTab::File {
        app.ribbon_tab = RibbonTab::Home;
    }
    app.right_panel = true;
    app.settings.text_tab = TextTab::Help;
    app.help.open(page);
}

/// The topic for the part of the window with the keyboard focus: the
/// topic of the Text panel tab shown, when the focus is in that panel;
/// otherwise Getting started.
fn context_topic(app: &ReasonCraftApp) -> &'static str {
    let focused = app.egui_ctx.as_ref().and_then(|ctx| app.panes.focused(ctx));
    if focused != Some(Pane::Text) {
        return START;
    }
    match app.settings.text_tab {
        TextTab::Check => "checks",
        TextTab::Outline | TextTab::Essay => "outline-and-essay",
        TextTab::Snippets => "snippets",
        TextTab::Help => START,
    }
}
