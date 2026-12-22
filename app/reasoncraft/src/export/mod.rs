//! Exports of a map: the [`Scene`](crate::scene::Scene) written as SVG,
//! with the fonts the screen uses, so a file looks like the canvas on any
//! machine.

mod assets;
mod docx;
mod docx_props;
mod fonts;
mod gate;
mod job;
mod pdf;
mod raster;
mod request;
mod svg;
mod svg_attr;
mod svg_images;
mod svg_text;
mod text_face;

pub use assets::export_png_bytes;
pub use docx::{essay_docx, outline_docx};
pub use fonts::ExportFonts;
pub use job::{ExportJobs, ExportWork, Make, Notice, Outcome, Picture, SharedClipboard};
pub use pdf::{
    Fit, MAX_PAGES, Orientation, PRINT_FILE_MAX_AGE, PageSetup, Paper, clean_old_print_files,
    clean_print_files, print_via_pdf, print_via_pdf_with, scene_to_pdf, svg_to_pdf,
    write_print_file,
};
pub use raster::{
    ClipboardSink, FakeClipboard, MAX_CLIPBOARD_PIXELS, MAX_PIXELS, MAX_SIDE_PX, PngOptions,
    SystemClipboard, copy_image, copy_png_to_clipboard, png_to_rgba, scene_to_clipboard_image,
    scene_to_png, svg_to_png, svg_to_rgba,
};
pub use request::{
    ExportFormat, ExportOptions, ExportRequest, ExportScope, ExportTheme, FormatKind, ImageFormat,
    TextFormat,
};
pub use svg::{DEFAULT_MARGIN, SvgOptions, scene_to_svg, svg_size};
pub use svg_images::MAX_IMAGE_BYTES;
pub(crate) use text_face::FaceMetrics;

/// Why an export failed. The app layer shows [`key`](Self::key) through
/// `t`; the details are for logs.
#[derive(Debug)]
pub enum ExportError {
    /// The image would pass the pixel caps.
    TooLarge {
        w: u32,
        h: u32,
    },
    /// The image would pass the (lower) clipboard cap.
    ClipboardTooLarge {
        w: u32,
        h: u32,
    },
    /// The images in the map take more than [`MAX_IMAGE_BYTES`] together.
    ImagesTooLarge,
    /// The map would be tiled over more than [`MAX_PAGES`] pages.
    TooManyPages {
        cols: u32,
        rows: u32,
    },
    Io(std::io::Error),
    Render(String),
    Clipboard(String),
    /// The PDF could not be made.
    Pdf(String),
    /// The PDF viewer could not be opened to print.
    Open(String),
    /// The export's worker stopped without a result.
    Stopped,
}

impl ExportError {
    /// The message key for this kind of error.
    pub fn key(&self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "export-error-too_large",
            Self::ClipboardTooLarge { .. } => "export-error-clipboard_too_large",
            Self::ImagesTooLarge => "export-error-images_too_large",
            Self::TooManyPages { .. } => "export-error-too_many_pages",
            Self::Io(_) => "export-error-io",
            Self::Render(_) => "export-error-render",
            Self::Clipboard(_) => "export-error-clipboard",
            Self::Pdf(_) => "export-error-pdf",
            Self::Open(_) => "export-error-open",
            Self::Stopped => "export-error-stopped",
        }
    }

    /// The part of the error to show next to the message (`{ $detail }`).
    pub fn detail(&self) -> String {
        match self {
            Self::TooLarge { w, h }
            | Self::ClipboardTooLarge { w, h }
            | Self::TooManyPages { cols: w, rows: h } => {
                let lang = crate::i18n::ui_language();
                let size = |n: &u32| crate::i18n::format_count(u64::from(*n), lang);
                format!("{} × {}", size(w), size(h))
            }
            Self::Io(e) => crate::file_ops::io_detail(e),
            Self::Render(s) | Self::Clipboard(s) | Self::Pdf(s) | Self::Open(s) => s.clone(),
            Self::ImagesTooLarge | Self::Stopped => String::new(),
        }
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.key(), self.detail())
    }
}

impl std::error::Error for ExportError {}

impl From<std::io::Error> for ExportError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[cfg(test)]
mod assets_tests;
#[cfg(test)]
mod bold_tests;
#[cfg(test)]
mod docx_tests;
#[cfg(test)]
mod fonts_tests;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod job_tests;
#[cfg(test)]
mod output_tests;
#[cfg(test)]
mod pdf_tests;
#[cfg(test)]
mod raster_tests;
#[cfg(test)]
mod svg_images_tests;
#[cfg(test)]
mod tests;
