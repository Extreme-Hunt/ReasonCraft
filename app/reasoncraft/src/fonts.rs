//! Fonts for the scripts egui's own fonts lack (Chinese, Japanese, Korean,
//! Hebrew, Arabic, Thai, Devanagari and others): fonts of this computer,
//! added after egui's as fallbacks.
//!
//! egui asks its font providers once about each character that no font has,
//! wherever it is shown or measured; [`Missing`] notes them. So text that
//! the fonts cover costs nothing, and a long map is never searched. The
//! frame loop hands the noted characters to a worker, which finds and tries
//! out the fonts ([`finder`]). The fonts found go, in one order, to the
//! window, to the context and cache exports are measured with, and to the
//! exports themselves ([`ExportFonts`]), which all share the same bytes.
//!
//! A font that arrives changes how a map is laid out, never the map: no
//! revision, no undo step, nothing to save.

mod check;
mod choice;
mod finder;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::epaint::text::{FallbackRequest, FontInsert, FontProvider};
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

pub use finder::{Finder, MAX_BYTES, MAX_FONTS};

use crate::app::ReasonCraftApp;
use crate::export::{ExportFonts, FaceMetrics};
use crate::jobs::{Hold, Job, JobState};

/// One face of a font file of this computer, in use.
#[derive(Clone, Debug)]
pub struct SystemFont {
    /// Its family name, unique among the fonts in use.
    pub family: String,
    pub data: Arc<FontData>,
}

impl SystemFont {
    /// `data` as a fallback whose letters stand on the same line as those of
    /// the text font.
    pub fn new(family: String, mut data: FontData) -> Self {
        let metrics = FaceMetrics::of(&data);
        data.tweak.y_offset_factor = metrics.map_or(0.0, |m| m.lowering());
        Self {
            family,
            data: data.into(),
        }
    }
}

/// egui's fonts, then `system` in that order: the fallback order of the
/// window, the measuring and the exports.
pub fn definitions(system: &[SystemFont]) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    for font in system {
        let name = format!("system: {}", font.family);
        defs.font_data.insert(name.clone(), Arc::clone(&font.data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            defs.families.entry(family).or_default().push(name.clone());
        }
    }
    defs
}

/// The characters egui found in no font. As a font provider it finds none
/// itself: that takes too long for the thread that draws.
#[derive(Default)]
pub struct Missing(Mutex<BTreeSet<char>>);

impl Missing {
    fn take(&self) -> BTreeSet<char> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn any(&self) -> bool {
        let noted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        !noted.is_empty()
    }
}

impl FontProvider for Missing {
    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        if let Some(c) = request.cluster.chars().next().filter(|&c| !private(c)) {
            let mut noted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            noted.insert(c);
        }
        None
    }
}

/// Characters without a meaning of their own: any icon font may have them.
fn private(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..)
}

/// The computer's fonts in use, and the search for more.
pub struct FontService {
    missing: Arc<Missing>,
    /// Every character searched for so far: found or not, never again.
    searched: BTreeSet<char>,
    finder: Arc<Mutex<Finder>>,
    job: Option<Job<Vec<SystemFont>>>,
    /// Hold a search back until released before it starts (tests only).
    pub hold: Option<Hold>,
    system: Vec<SystemFont>,
    export: ExportFonts,
    searches: usize,
    /// Whether the window's context reports to [`Self::missing`] yet.
    watching: bool,
    /// A search stopped with a fault: no more this session.
    failed: bool,
}

impl FontService {
    pub fn new(finder: Finder) -> Self {
        Self {
            missing: Arc::default(),
            searched: BTreeSet::new(),
            finder: Arc::new(Mutex::new(finder)),
            job: None,
            hold: None,
            system: Vec::new(),
            export: ExportFonts::bundled(),
            searches: 0,
            watching: false,
            failed: false,
        }
    }

    /// What notes the characters no font has, for fonts outside the
    /// window's context.
    pub fn missing(&self) -> Arc<Missing> {
        Arc::clone(&self.missing)
    }

    /// Whether a search runs, or characters wait for one.
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.missing.any()
    }

    /// How many searches were started.
    pub fn searches(&self) -> usize {
        self.searches
    }

    /// The computer's fonts in use, in fallback order.
    pub fn system(&self) -> &[SystemFont] {
        &self.system
    }

    /// The fonts an export that starts now draws with: those the window
    /// shows now.
    pub fn for_export(&self) -> ExportFonts {
        self.export.clone()
    }

    /// Start a search for the characters noted since the last one.
    fn search(&mut self) {
        let mut wanted = self.missing.take();
        wanted.retain(|c| !self.searched.contains(c));
        if wanted.is_empty() || self.failed {
            return;
        }
        self.searched.extend(&wanted);
        self.searches += 1;
        let finder = Arc::clone(&self.finder);
        self.job = Some(Job::spawn(self.hold.clone(), move || {
            let mut finder = finder.lock().unwrap_or_else(PoisonError::into_inner);
            finder.find(&wanted)
        }));
    }
}

/// Once a frame: put fonts that were found to use, and search for the
/// characters the last frame missed.
pub fn poll(app: &mut ReasonCraftApp, ctx: &egui::Context) {
    let fonts = &mut app.fonts;
    if !std::mem::replace(&mut fonts.watching, true) {
        ctx.add_font_provider(fonts.missing());
    }
    match fonts.job.as_ref().map(Job::poll) {
        Some(JobState::Running) => return,
        Some(JobState::Done(found)) => {
            fonts.job = None;
            if !found.is_empty() {
                add(app, ctx, found);
            }
        }
        Some(JobState::Lost) => {
            fonts.job = None;
            fonts.failed = true;
        }
        None => {}
    }
    app.fonts.search();
}

/// Put `found` to use everywhere text is measured or drawn.
fn add(app: &mut ReasonCraftApp, ctx: &egui::Context, found: Vec<SystemFont>) {
    app.fonts.system.extend(found);
    let defs = definitions(&app.fonts.system);
    app.fonts.export = ExportFonts::new(&app.fonts.system);
    app.export_measure.0.set_fonts(defs.clone());
    // The measure caches and the layouts follow the fonts by themselves
    // (`EguiMeasure::fonts_stamp`).
    ctx.set_fonts(defs);
    for tab in &mut app.tabs {
        tab.fonts_changed();
    }
    ctx.request_repaint();
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
