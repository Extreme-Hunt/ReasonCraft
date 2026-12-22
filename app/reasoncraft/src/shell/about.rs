//! The backstage About page: the app's name, version and licence, credits
//! to the dictionary projects, the crash log's folder, the third-party
//! notices and the full licence texts (see [`licences`]).

use std::sync::LazyLock;

use eframe::egui::{self, Label, RichText};

use crate::actions::Action;
use crate::app::ReasonCraftApp;
use crate::help::render::{self, Block, parse};
use crate::i18n::{FluentArgs, t, t_args};

pub mod licences;

/// `THIRD-PARTY.md`, embedded as it is in the repository.
pub const THIRD_PARTY: &str = include_str!("../../../../THIRD-PARTY.md");

/// [`THIRD_PARTY`] as the page shows it, read into blocks, once.
static THIRD_PARTY_BLOCKS: LazyLock<Vec<Block>> = LazyLock::new(|| parse(&notices(THIRD_PARTY)));

/// `text` without its appendix: that holds licence texts, for whoever has
/// only the file, and the page shows them under Licences. The link to it
/// says where it is instead, as it leads nowhere on the page.
fn notices(text: &str) -> String {
    let main = text.split("\n## Appendix: ").next().unwrap_or_default();
    main.replace(
        "[appendix](#appendix-dictionary-licences)",
        "Licences below, and the appendix of THIRD-PARTY.md",
    )
}

/// The licence ReasonCraft is under.
pub const LICENCE: &str = "MIT OR Apache-2.0";

pub(super) fn page(ui: &mut egui::Ui, app: &mut ReasonCraftApp) {
    let tk = app.tokens;
    // At most 640 points wide, and never wider than the page it is on.
    ui.set_max_width(ui.max_rect().width().min(640.0));
    ui.spacing_mut().item_spacing.y = 8.0;
    let name = format!("{} {}", t("app.name"), env!("CARGO_PKG_VERSION"));
    let title = RichText::new(name).strong().size(18.0).color(tk.box_text);
    ui.add(Label::new(title).selectable(false));
    let body = |key: &str, args: Option<&FluentArgs>| {
        let text = args.map_or_else(|| t(key), |a| t_args(key, a));
        RichText::new(text).color(tk.box_text)
    };
    ui.add(Label::new(body("about.tagline", None)).wrap());
    let mut args = FluentArgs::new();
    args.set("licence", LICENCE);
    ui.add(Label::new(body("about.licence", Some(&args))).wrap());
    ui.add(Label::new(body("about.credits", None)).wrap());
    if app.crash_log.path.is_some() {
        ui.add(Label::new(body("about.log", None)).wrap());
        if ui.button(t("about.open_log_folder")).clicked() {
            app.push(Action::OpenLogFolder);
        }
    }
    ui.add_space(8.0);
    ui.separator();
    // The notices hold no topic links: nothing in them is clickable.
    render::show(ui, &THIRD_PARTY_BLOCKS, &tk);
    ui.add_space(8.0);
    ui.separator();
    licences::show(ui, &tk);
}
