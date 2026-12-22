//! Trying a font out before it is used. Its file is not trusted, and egui
//! and the exports each read it with code of their own, egui on the thread
//! that runs the window. So the worker first draws with it in each of them.

use eframe::egui::epaint::text::{Fonts, TextOptions};
use eframe::egui::{Color32, FontDefinitions, FontFamily, FontId, text::LayoutJob};

use super::SystemFont;
use crate::export::{ExportFonts, PageSetup, PngOptions, svg_to_pdf, svg_to_png};
use crate::jobs::catch;

/// The most characters drawn to try a font.
const SAMPLE: usize = 64;

/// Whether `font` draws `text`, characters it says it has, in the window,
/// in a PNG and in a PDF. A panic is a no.
pub(super) fn usable(font: &SystemFont, text: &str) -> bool {
    let sample: String = text.chars().take(SAMPLE).collect();
    catch(|| shows(font, &sample) && exports(font, &sample)).unwrap_or(false)
}

/// As the window draws it, with this font alone.
fn shows(font: &SystemFont, sample: &str) -> bool {
    let mut defs = FontDefinitions::empty();
    let name = font.family.clone();
    defs.font_data.insert(name.clone(), font.data.clone());
    defs.families.insert(FontFamily::Proportional, vec![name]);
    let mut fonts = Fonts::new(TextOptions::default(), defs);
    let id = FontId::proportional(20.0);
    let known = fonts.has_glyphs(&id, sample);
    let job = LayoutJob::simple(sample.to_owned(), id, Color32::BLACK, 400.0);
    let galley = fonts.layout_uncached(1.0, job.into());
    let mut glyphs = galley.rows.iter().flat_map(|r| &r.row.glyphs);
    // Damaged outlines are no error to egui: it draws nothing.
    known && galley.size().is_finite() && glyphs.any(|g| !g.uv_rect.is_nothing())
}

fn exports(font: &SystemFont, sample: &str) -> bool {
    let fonts = ExportFonts::new(std::slice::from_ref(font));
    // Letters need no escaping, and nothing else is ever missing from
    // egui's fonts that XML gives a meaning.
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"40\">\
         <text x=\"0\" y=\"20\" font-size=\"20\" font-family=\"'{}'\">{sample}</text></svg>",
        font.family
    );
    svg_to_png(&svg, &PngOptions::default(), &fonts).is_ok()
        && svg_to_pdf(&svg, &PageSetup::default(), &fonts).is_ok()
}
