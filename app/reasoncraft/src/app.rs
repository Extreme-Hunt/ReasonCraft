//! The application: open tabs, settings and the per-frame loop.

use std::time::Duration;

mod clock;
mod logic;
#[cfg(test)]
pub(crate) mod logic_tests;
mod start;
mod testing;
mod window;
pub use clock::Clock;
pub(crate) use logic::bring_to_front;
pub use window::{FIRST_SIZE, MIN_WINDOW, min_window_size};

use crate::actions::{self, Action, LinkOpener};
use crate::canvas::images::{ImageCache, ImageJobs};
use crate::canvas::input::Os;
use crate::canvas::measure::MeasureCache;
use crate::doc_tab::DocTab;
use crate::export::ExportJobs;
use crate::file_ops::{FileDialogs, Modal, OpenJobs, SaveJobs};
use crate::fonts::FontService;
use crate::link::LinkEdit;
pub use crate::settings::{SETTINGS_KEY, Settings};
use crate::settings_store::{self, Store};
use crate::shell;
use crate::shell::export_dialog::ExportDialog;
use crate::spell::SpellService;
use crate::theme::{self, Tokens};
use eframe::egui;

/// Which ribbon tab is showing. `File` shows the backstage instead of the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RibbonTab {
    File,
    #[default]
    Home,
    Insert,
    Evaluate,
    View,
    Export,
    Help,
}

pub struct ReasonCraftApp {
    pub tabs: Vec<DocTab>,
    pub active: usize,
    /// Personal preferences (theme, author, evaluation display).
    pub settings: Settings,
    /// Reads the OS locale, for a UI language that follows the OS: the
    /// platform's own in the app; none in tests, which then read English.
    pub os_locale: fn() -> Option<String>,
    /// The platform whose keys apply: this one; Windows in tests, unless a
    /// test picks another.
    pub os: Os,
    pub left_panel: bool,
    /// Whether the Building panel's start is still to be settled.
    pub(crate) panel_start: shell::PanelStart,
    pub right_panel: bool,
    /// Actions queued by widgets this frame, applied at the end of the frame.
    pub pending: Vec<Action>,
    pub ribbon_tab: RibbonTab,
    /// The tokens for the current theme, resolved at the start of each frame.
    pub tokens: Tokens,
    /// Text heights measured by the canvas, shared by all tabs.
    pub measure_cache: MeasureCache,
    /// Fonts of the computer for scripts egui's fonts lack.
    pub fonts: FontService,
    /// Textures of box images, shared by all tabs.
    pub images: ImageCache,
    /// File pickers: the platform's own, or fakes in tests.
    pub dialogs: Box<dyn FileDialogs>,
    /// The error message or unsaved-changes prompt being shown.
    pub modal: Option<Modal>,
    /// The link editor, when open.
    pub link_edit: Option<LinkEdit>,
    /// What Copy and Cut kept, shared by every tab.
    pub clipboard: Option<actions::Copied>,
    /// Opens links in the browser: the platform's handler, or a fake in tests.
    pub link_opener: Box<dyn LinkOpener>,
    /// Exports running in the background, and the last one's notice.
    pub export: ExportJobs,
    /// Inserted images being prepared in the background.
    pub image_jobs: ImageJobs,
    /// Saves being written (Save, Save As, a save before a close).
    pub saves: SaveJobs,
    /// Files being read to open (the dialog, recent files, the command
    /// line, files handed over).
    pub opens: OpenJobs,
    /// Spelling dictionaries (loaded in the background) and the
    /// misspellings found, shared by all tabs.
    pub spell: SpellService,
    /// A short message in the status bar (an inserted image that was
    /// discarded, say). It and the export notice go after
    /// [`shell::statusbar::NOTE_SECS`] or with the next action.
    pub status_note: Option<String>,
    /// Notes about the safety of the user's work (autosave off, a map cut
    /// on open), above the status bar until the user dismisses them.
    pub lasting_notes: Vec<shell::statusbar::LastingNote>,
    /// The status note and export notice on show, and since when (egui
    /// time), so they can expire.
    pub(crate) notes_shown: Option<(f64, Option<String>, Option<crate::export::Notice>)>,
    /// The recovery folder session autosave writes to; `None` when autosave
    /// is unavailable (and in tests, unless asked for).
    pub recovery: Option<crate::recovery::RecoveryStore>,
    /// The time autosave goes by.
    pub clock: Clock,
    /// When the last autosave ran (by [`Self::clock`]), or `None` before
    /// the first tick.
    pub(crate) autosave_clock: Option<f64>,
    /// The recovery prompt, waiting for another message to be closed first.
    pub(crate) recovery_offer: Option<crate::recovery::Orphans>,
    /// The maps being restored after a crash.
    pub(crate) restoring: Option<crate::recovery::Restoring>,
    /// The export or page setup dialog, when open.
    pub export_dialog: Option<ExportDialog>,
    /// The page the Text panel's Help tab shows.
    pub help: crate::help::HelpState,
    /// Where the panes are this frame, and an F6 move asked for.
    pub(crate) panes: shell::panes::Panes,
    /// The context exports measure text in (at the display's pixels per
    /// point, so they match the screen at 100 % but not the UI scale), and
    /// its cache.
    pub(crate) export_measure: (egui::Context, MeasureCache),
    /// The egui context of the running frame.
    pub(crate) egui_ctx: Option<egui::Context>,
    applied: Option<Tokens>,
    pub(super) window_title: String,
    /// Every unsaved-changes question was answered: let the window close.
    close_confirmed: bool,
    /// Send the close command (see [`Self::send_close`]).
    close_now: bool,
    /// The first run: maximise the window if it does not fit (see
    /// [`window`]).
    fit_window: bool,
    /// Files later launches handed over (see [`crate::instance`]).
    pub(crate) incoming: crate::instance::Incoming,
    /// Where the settings and the personal dictionary are kept.
    pub(crate) store: Store,
    /// Where crashes are logged.
    pub crash_log: crate::crash_log::CrashLog,
    /// Show the source icon preview window.
    #[cfg(debug_assertions)]
    pub show_source_icons: bool,
}

impl ReasonCraftApp {
    /// Show the interface in the language the settings ask for. The OS
    /// locale is read only when they follow the OS.
    pub(crate) fn apply_ui_language(&self) {
        crate::i18n::set_ui_language(self.settings.resolved_ui_language(self.os_locale));
    }

    /// Whether a dialog is open: a message or prompt, the export dialog
    /// or the link editor. Keys go to it, and what a finished save was
    /// part of waits until it is closed.
    pub fn dialog_open(&self) -> bool {
        self.modal.is_some() || self.link_edit.is_some() || self.export_dialog.is_some()
    }

    /// True once the user has answered every unsaved-changes question of a
    /// window close; the window then closes.
    pub fn close_confirmed(&self) -> bool {
        self.close_confirmed
    }

    /// Let the window close (at the end of this frame). This is a normal
    /// exit: the recovery session ends with it.
    pub(crate) fn confirm_close(&mut self) {
        crate::recovery::shutdown(self);
        self.close_confirmed = true;
        self.close_now = true;
    }

    /// Where `pane` was shown in the last frame, if it was.
    pub fn pane_rect(&self, pane: shell::panes::Pane) -> Option<egui::Rect> {
        self.panes.rect(pane)
    }

    pub fn active_tab(&self) -> &DocTab {
        &self.tabs[self.active]
    }

    /// Whether work runs in the background whose result a later frame
    /// picks up: exports, images being prepared or decoded, saves, files
    /// being read to open, spelling dictionaries and suggestions, fonts
    /// looked for, and autosave writes. The frame loop keeps looking; tests step frames
    /// until it is done.
    pub fn background_busy(&self) -> bool {
        self.jobs_busy() || self.images.busy()
    }

    /// The background work a frame picks up without drawing: all but the
    /// decoded images, so these do not keep a hidden window awake.
    fn jobs_busy(&self) -> bool {
        self.export.busy()
            || self.image_jobs.busy()
            || self.saves.busy()
            || self.opens.busy()
            || self.spell.busy()
            || self.fonts.busy()
            || self.restoring.as_ref().is_some_and(|r| r.busy())
            || self.recovery.as_ref().is_some_and(|r| r.busy())
    }

    pub fn push(&mut self, action: Action) {
        self.pending.push(action);
    }

    /// Draw one frame and apply the actions it produced. The work that
    /// goes on without drawing is not done here: see [`logic`].
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        shell::statusbar::expire_notes(&ctx, self);
        self.sync_theme(&ctx);
        self.sync_ui_scale(&ctx);
        self.fit_first_window(&ctx);
        self.sync_window_title(&ctx);
        if self.quit_key(&ctx) {
            self.pending.push(Action::CloseWindow);
        }
        // Shortcuts are taken out first, so no widget sees (or moves focus
        // with) them, but run after the widgets' own actions (see `handle_keys`).
        // A modal takes all keys (Esc closes it). In the backstage only the
        // file keys work, and Esc goes back to the map (see
        // `backstage::keys`).
        let keys = if self.dialog_open() {
            Vec::new()
        } else if self.ribbon_tab == RibbonTab::File {
            shell::backstage::keys(&ctx, self)
        } else {
            crate::canvas::input::handle_keys(&ctx, self)
        };

        self.panes.start_frame();
        shell::titlebar::show(ui, self);
        shell::tabs::show(ui, self);
        shell::ribbon::show(ui, self);
        shell::statusbar::show(ui, self);
        shell::show_side_panels(ui, self);
        shell::show_central(ui, self);
        self.panes.finish_frame(&ctx);
        shell::link_modal::show(&ctx, self);
        shell::export_dialog::show(&ctx, self);
        shell::modal::show(&ctx, self);
        #[cfg(debug_assertions)]
        shell::source_icons::preview(&ctx, self);
        shell::resize::show(&ctx);
        crate::a11y::paint_focus_ring(&ctx, self.tokens.accent);
        shell::spelling_panel::note_focus(&ctx);
        self.pending.extend(keys);

        let actions = std::mem::take(&mut self.pending);
        if !actions.is_empty() {
            for action in actions {
                actions::apply(self, action);
            }
            ctx.request_repaint();
        }
        // For what this frame changed or started.
        self.wake_for_work(&ctx);
        if self.images.busy() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        if crate::spell::walking(self) {
            ctx.request_repaint();
        }
        self.send_close(&ctx);
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let os_dark = theme::os_dark(ctx.system_theme());
        self.tokens = theme::resolve(self.settings.theme, os_dark);
        if self.applied != Some(self.tokens) {
            // Ctrl+=/-/0 zoom the map, not the whole interface.
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            theme::apply(ctx, &self.tokens);
            self.applied = Some(self.tokens);
        }
    }
}

impl eframe::App for ReasonCraftApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.run_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.store.save(&mut self.settings, storage);
        // Other copies of the app may have changed the words.
        self.spell.set_personal(&self.settings.spell_words);
        settings_store::announce(self);
    }

    fn persist_egui_memory(&self) -> bool {
        !self.store.locked()
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.tokens.bg.to_normalized_gamma_f32()
    }
}
