//! Building the app: its state at the start, and recovery.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;

use super::{Clock, ReasonCraftApp, RibbonTab, Settings};
use crate::actions::{LinkOpener, SystemOpener};
use crate::canvas::images::{ImageCache, ImageJobs};
use crate::canvas::input::Os;
use crate::canvas::measure::MeasureCache;
use crate::doc_tab::DocTab;
use crate::export::{ExportJobs, SharedClipboard, SystemClipboard};
use crate::file_ops::{FileDialogs, OpenJobs, RfdDialogs, SaveJobs};
use crate::fonts::{Finder, FontService};
use crate::settings_store::{self, Store};
use crate::shell;
use crate::spell::SpellService;
use crate::theme;

impl ReasonCraftApp {
    pub(super) fn with_settings(
        settings: Settings,
        os_locale: fn() -> Option<String>,
        dialogs: Box<dyn FileDialogs>,
        link_opener: Box<dyn LinkOpener>,
        clipboard: SharedClipboard,
        finder: Finder,
    ) -> Self {
        let fonts = FontService::new(finder);
        let app = Self {
            tabs: vec![DocTab::with_language(settings.new_doc_language(os_locale))],
            active: 0,
            // The first frame resolves System with the OS's theme.
            tokens: theme::resolve(settings.theme, theme::os_dark(None)),
            spell: SpellService::new(&settings.spell_words),
            settings,
            os_locale,
            os: Os::current(),
            left_panel: true,
            panel_start: shell::PanelStart::default(),
            right_panel: true,
            pending: Vec::new(),
            ribbon_tab: RibbonTab::default(),
            measure_cache: MeasureCache::reporting(fonts.missing()),
            fonts,
            images: ImageCache::default(),
            dialogs,
            modal: None,
            link_edit: None,
            clipboard: None,
            link_opener,
            export: ExportJobs::new(clipboard, std::env::temp_dir()),
            image_jobs: ImageJobs::default(),
            saves: SaveJobs::default(),
            opens: OpenJobs::default(),
            status_note: None,
            lasting_notes: Vec::new(),
            notes_shown: None,
            recovery: None,
            clock: Clock::default(),
            autosave_clock: None,
            recovery_offer: None,
            restoring: None,
            export_dialog: None,
            help: crate::help::HelpState::default(),
            panes: shell::panes::Panes::default(),
            export_measure: (egui::Context::default(), MeasureCache::default()),
            egui_ctx: None,
            applied: None,
            window_title: String::new(),
            close_confirmed: false,
            close_now: false,
            fit_window: false,
            incoming: crate::instance::Incoming::default(),
            store: Store::default(),
            crash_log: crate::crash_log::CrashLog::default(),
            #[cfg(debug_assertions)]
            show_source_icons: false,
        };
        app.apply_ui_language();
        app
    }

    /// Build the app, restoring the settings `store` keeps in eframe's
    /// storage, with autosave to `recovery_dir` (see [`crate::recovery`]). `os_locale` reads the
    /// OS locale (a BCP 47 tag such as `nl-NL`), called only while the UI
    /// language follows the OS.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut store: Store,
        recovery_dir: Option<PathBuf>,
        os_locale: fn() -> Option<String>,
    ) -> Self {
        let settings = store.load(cc.storage);
        // Print files from earlier runs; off the UI thread, as the temp
        // folder can be large.
        std::thread::spawn(crate::export::clean_old_print_files);
        let mut app = Self::with_settings(
            settings,
            os_locale,
            Box::new(RfdDialogs::default()),
            Box::new(SystemOpener),
            Arc::new(Mutex::new(SystemClipboard::default())),
            Finder::system(),
        );
        app.fit_window = !settings_store::storage_has_window(cc.storage);
        app.store = store;
        app.start_recovery(recovery_dir);
        settings_store::announce(&mut app);
        app
    }

    /// Start autosaving to `dir` and offer what crashed sessions left
    /// there. Without a usable folder the app runs without autosave and
    /// says so above the status bar.
    pub(crate) fn start_recovery(&mut self, dir: Option<PathBuf>) {
        match dir.map(crate::recovery::RecoveryStore::open) {
            Some(Ok(store)) => {
                self.recovery = Some(store);
                crate::recovery::offer(self);
            }
            _ => {
                let note = crate::i18n::t("recovery.unavailable");
                shell::statusbar::add_lasting_note(&mut self.lasting_notes, "autosave", note);
            }
        }
    }
}
