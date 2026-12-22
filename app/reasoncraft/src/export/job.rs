//! Exports on a worker thread, so a large map never freezes the window.
//!
//! The UI thread builds what needs egui (the [`Scene`], which measures
//! text) and hands it over with copies of everything else (assets, the
//! document); the worker writes the SVG, rasterises, makes the PDF and
//! writes the file. Editing during an export cannot change what is
//! exported. Each export is a [`Job`]; the frame loop polls
//! [`ExportJobs::finished`] and repaints while [`ExportJobs::busy`].

use std::collections::VecDeque;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reasoncraft_core::argdown::reads_back;
use reasoncraft_core::outline::{OutlineOptions, build_outline};
use reasoncraft_core::outline_md::{outline_markdown, outline_plain_text_lang};
use reasoncraft_core::{Assets, Document, file, to_argdown};
use reasoncraft_core::{essay_markdown, essay_plain_text};

use super::docx::{essay_docx, outline_docx};
use super::gate::{Request, Target, WriteGate};
use super::{
    ClipboardSink, ExportError, ExportFonts, ExportOptions, ImageFormat, PageSetup, PngOptions,
    SvgOptions, TextFormat, copy_image, scene_to_clipboard_image, scene_to_pdf, scene_to_png,
    scene_to_svg, write_print_file,
};
use crate::i18n::t_lang;
use crate::jobs::{Hold, Job, JobState};
use crate::scene::Scene;
use crate::theme::Tokens;

/// A clipboard the worker can reach.
pub type SharedClipboard = Arc<Mutex<dyn ClipboardSink + Send>>;

/// A picture of the map: its scene (drawn at zoom 1), the images it shows,
/// the colours it is drawn in and the fonts it was measured with.
pub struct Picture {
    pub scene: Scene,
    pub assets: Assets,
    pub tokens: Tokens,
    pub fonts: ExportFonts,
}

/// What an export makes, from a snapshot taken on the UI thread, and where
/// it goes. Each kind holds only what it is made from, so no format meets
/// a snapshot it cannot be made from.
pub enum Make {
    /// An image file of the map.
    Image {
        format: ImageFormat,
        picture: Picture,
        path: PathBuf,
    },
    /// A PDF print file in folder `dir`, opened afterwards by the UI thread.
    Print { picture: Picture, dir: PathBuf },
    /// The map as a PNG on the clipboard.
    Copy {
        picture: Picture,
        sink: SharedClipboard,
    },
    /// A text file of the document, with the outline's switches.
    Text {
        format: TextFormat,
        doc: Box<Document>,
        outline: OutlineOptions,
        path: PathBuf,
    },
}

impl Make {
    /// Where the export goes, unless it always makes a file of its own.
    fn target(&self) -> Option<Target> {
        match self {
            Self::Image { path, .. } | Self::Text { path, .. } => Some(Target::File(path.clone())),
            Self::Copy { .. } => Some(Target::Clipboard),
            Self::Print { .. } => None,
        }
    }
}

/// How an export ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The file was written.
    Saved(PathBuf),
    /// The file was written, with something to tell about it: the i18n
    /// keys of status notes (e.g. images left out of an Argdown file).
    SavedWithNotes(PathBuf, Vec<&'static str>),
    /// The image is on the clipboard.
    Copied,
    /// The print file was written; it still has to be opened.
    ReadyToPrint(PathBuf),
    /// A later export already put its result in the same place, so this
    /// one was dropped.
    Superseded,
}

/// One export, ready to run on a worker.
pub struct ExportWork {
    pub options: ExportOptions,
    pub page: PageSetup,
    pub make: Make,
}

impl ExportWork {
    /// Makes the export and writes (or copies) it.
    pub fn run(self) -> Result<Outcome, ExportError> {
        self.run_gated(&WriteGate::default(), None)
    }

    /// Like [`Self::run`], putting the result in place only while `gate`
    /// is open and no later request than `request` did so already.
    fn run_gated(
        self,
        gate: &WriteGate,
        request: Option<&Request>,
    ) -> Result<Outcome, ExportError> {
        let (opts, page) = (&self.options, &self.page);
        let done = match self.make {
            Make::Copy { picture, sink } => {
                let Picture {
                    scene,
                    assets,
                    tokens,
                    fonts,
                } = &picture;
                let png = png_options(opts);
                let image = scene_to_clipboard_image(scene, assets, tokens, &png, fonts)?;
                drop(picture);
                gate.write(request, || {
                    // Locked only now: Paste reads the same clipboard on
                    // the UI thread. A copy that panicked earlier leaves
                    // nothing half done in the sink, so a poisoned lock is
                    // safe to take over.
                    let mut sink = sink.lock().unwrap_or_else(|e| e.into_inner());
                    copy_image(&mut *sink, image)?;
                    Ok(Outcome::Copied)
                })?
            }
            Make::Image {
                format,
                picture,
                path,
            } => {
                let bytes = image_bytes(format, &picture, opts, page)?;
                gate.write(request, || {
                    write_atomically(&path, &bytes)?;
                    Ok(Outcome::Saved(path))
                })?
            }
            Make::Print { picture, dir } => {
                let bytes = image_bytes(ImageFormat::Pdf, &picture, opts, page)?;
                gate.write(request, || {
                    Ok(Outcome::ReadyToPrint(write_print_file(&bytes, &dir)?))
                })?
            }
            Make::Text {
                format,
                doc,
                outline,
                path,
            } => {
                let bytes = text_bytes(format, &doc, &outline)?;
                let notes = match format {
                    TextFormat::Argdown => argdown_notes(&doc, bytes.len()),
                    _ => Vec::new(),
                };
                gate.write(request, || {
                    write_atomically(&path, &bytes)?;
                    Ok(if notes.is_empty() {
                        Outcome::Saved(path)
                    } else {
                        Outcome::SavedWithNotes(path, notes)
                    })
                })?
            }
        };
        Ok(done.unwrap_or(Outcome::Superseded))
    }
}

/// What to tell about `doc` exported as `bytes` bytes of Argdown.
fn argdown_notes(doc: &Document, bytes: usize) -> Vec<&'static str> {
    let mut notes = Vec::new();
    if doc.boxes.values().any(|b| b.image.is_some()) {
        notes.push("export.argdown_no_images");
    }
    if !reads_back(doc, bytes) {
        notes.push("export.argdown_not_importable");
    }
    notes
}

/// `picture` as a PNG, an SVG or a PDF (which embeds the fonts and keeps
/// text selectable).
fn image_bytes(
    format: ImageFormat,
    picture: &Picture,
    options: &ExportOptions,
    page: &PageSetup,
) -> Result<Vec<u8>, ExportError> {
    let Picture {
        scene,
        assets,
        tokens,
        fonts,
    } = picture;
    Ok(match format {
        ImageFormat::Png => scene_to_png(scene, assets, tokens, &png_options(options), fonts)?,
        ImageFormat::Svg => {
            let opts = SvgOptions {
                text_as_paths: options.svg_outlines,
                ..SvgOptions::new(tokens)
            };
            scene_to_svg(scene, assets, &opts, fonts)?.into_bytes()
        }
        ImageFormat::Pdf => scene_to_pdf(scene, assets, tokens, page, fonts)?,
    })
}

/// `doc` as an outline, an essay or Argdown, in the document's language.
fn text_bytes(
    format: TextFormat,
    doc: &Document,
    outline: &OutlineOptions,
) -> Result<Vec<u8>, ExportError> {
    let lines = build_outline(doc, outline);
    let lang = doc.meta.language.as_str();
    let label = |key: &str| t_lang(lang, key);
    Ok(match format {
        TextFormat::OutlineMarkdown => outline_markdown(&lines, outline, lang, &label).into_bytes(),
        TextFormat::OutlineText => {
            outline_plain_text_lang(&lines, outline, lang, &label).into_bytes()
        }
        TextFormat::OutlineDocx => outline_docx(&lines, outline, lang, &doc.meta.author)?,
        TextFormat::EssayMarkdown => essay_markdown(doc, lang).into_bytes(),
        TextFormat::EssayText => essay_plain_text(doc, lang).into_bytes(),
        TextFormat::EssayDocx => essay_docx(doc, lang)?,
        TextFormat::Argdown => to_argdown(doc).into_bytes(),
    })
}

fn png_options(options: &ExportOptions) -> PngOptions {
    PngOptions {
        scale: options.scale(),
        transparent: options.transparent,
    }
}

/// Writes `bytes` to `path` through a temporary file next to it, so an
/// existing file is replaced whole or not at all.
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    Ok(file::atomic_write(path, false, |f| f.write_all(bytes))?)
}

/// A message about the last export, shown in the status bar.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A file was written (with "Open folder").
    Saved(PathBuf),
    /// The image is on the clipboard.
    Copied,
}

/// An export on its worker, and what it was asked to replace.
struct Running {
    job: Job<Result<Outcome, ExportError>>,
    /// `None` for a print, which always makes a file of its own.
    request: Option<Request>,
}

impl Running {
    /// Whether one of `landed` took this export's place.
    fn superseded(&self, landed: &[Request]) -> bool {
        self.request
            .as_ref()
            .is_some_and(|r| landed.iter().any(|later| r.replaced_by(later)))
    }
}

/// How long [`ExportJobs::stop`] waits, on the UI thread, for files being
/// written.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// The exports running in the background, where they may go, and what
/// the status bar says about the last one.
pub struct ExportJobs {
    running: Vec<Running>,
    /// How many exports were started, which numbers them.
    started: u64,
    /// Hold each export back until released before it starts (tests
    /// only).
    pub hold: Option<Hold>,
    /// Where "Copy as image" puts the image: the system clipboard, or a
    /// fake in tests.
    pub clipboard: SharedClipboard,
    /// Where print files are written.
    pub print_dir: PathBuf,
    pub notice: Option<Notice>,
    /// Export errors waiting for the message on screen to close.
    pub waiting_errors: VecDeque<ExportError>,
    /// Closed when the window quits while exports run (see [`Self::stop`]).
    gate: WriteGate,
    /// Keeps copies in order. Never closed, so quitting does not wait for
    /// another program that holds the clipboard.
    copies: WriteGate,
}

impl ExportJobs {
    /// The text on the clipboard Copy as image uses, if any.
    pub fn read_clipboard_text(&self) -> Option<String> {
        // A copy that panicked earlier leaves nothing half done.
        let mut board = self.clipboard.lock().unwrap_or_else(|e| e.into_inner());
        board.text()
    }

    pub fn new(clipboard: SharedClipboard, print_dir: PathBuf) -> Self {
        Self {
            running: Vec::new(),
            started: 0,
            hold: None,
            clipboard,
            print_dir,
            notice: None,
            waiting_errors: VecDeque::new(),
            gate: WriteGate::default(),
            copies: WriteGate::default(),
        }
    }

    /// Whether an export is still running.
    pub fn busy(&self) -> bool {
        !self.running.is_empty()
    }

    /// How many exports are running.
    pub fn running(&self) -> usize {
        self.running.len()
    }

    /// Starts `work` on a worker thread and clears the last notice. Of two
    /// exports to the same place the one started last wins; neither waits
    /// for the other.
    pub fn start(&mut self, work: ExportWork) {
        self.notice = None;
        self.started += 1;
        let request = work.make.target().map(|target| Request {
            target,
            number: self.started,
        });
        let gate = match work.make {
            Make::Copy { .. } => self.copies.clone(),
            _ => self.gate.clone(),
        };
        let own = request.clone();
        let job = Job::spawn(self.hold.clone(), move || {
            work.run_gated(&gate, own.as_ref())
        });
        self.running.push(Running { job, request });
    }

    /// For quitting while exports run: no export writes a file from now
    /// on. Returns once the writes in progress are complete, which is quick,
    /// as an export is made in memory before its file is written; but after
    /// [`STOP_WAIT`] at the latest, as a disk may hang.
    pub fn stop(&self) {
        self.gate.close(STOP_WAIT);
    }

    /// The results of the exports that ended since the last call. An
    /// export whose place a later one took is dropped without a word,
    /// also while it is still being made: nothing waits for it any more.
    pub fn finished(&mut self) -> Vec<Result<Outcome, ExportError>> {
        let mut ended = Vec::new();
        for run in std::mem::take(&mut self.running) {
            match run.job.poll() {
                JobState::Running => self.running.push(run),
                JobState::Done(result) => ended.push((run, result)),
                JobState::Lost => ended.push((run, Err(ExportError::Stopped))),
            }
        }
        let landed: Vec<Request> = (ended.iter())
            .filter(|(_, result)| result.is_ok())
            .filter_map(|(run, _)| run.request.clone())
            .collect();
        self.running.retain(|run| !run.superseded(&landed));
        let mut done = Vec::new();
        for (run, result) in ended {
            if !run.superseded(&landed) && !matches!(result, Ok(Outcome::Superseded)) {
                done.push(result);
            }
        }
        done
    }
}
