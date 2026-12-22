//! Rows of text in exports, each run of a row in the font the window shows
//! it in. Bold is faux: the bundled fonts have no bold face, so bold text
//! gets a thin stroke in its own colour, painted under the fill.

use std::fmt::Write as _;

use eframe::egui::{Align, Color32, Pos2};
use resvg::usvg::{self, Node, tiny_skia_path::PathSegment};

use super::ExportFonts;
use super::fonts::Run;
use super::svg::Writer;
use super::svg_attr::{escape, num, paint};
use super::text_face::TEXT_FACE;

/// The width of the stroke that makes text bold, in px.
const BOLD_STROKE: f32 = 0.35;

impl Writer<'_> {
    /// One row of text whose top is at `at.y`, drawn once. Bold uses the
    /// font's bold face, or (the bundled fonts have none) a thin stroke
    /// painted under the fill.
    pub(super) fn text_row(
        &mut self,
        at: Pos2,
        row: &str,
        size: f32,
        bold: bool,
        c: Color32,
        align: Align,
    ) {
        let anchor = match align {
            Align::Min => "start",
            Align::Center => "middle",
            Align::Max => "end",
        };
        let baseline = at.y + TEXT_FACE.baseline(size);
        let (mut open, text) = match self.fonts.runs(row, size) {
            None => (
                format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\" text-anchor=\"{anchor}\"",
                    num(at.x),
                    num(baseline),
                    num(size),
                ),
                escape(row),
            ),
            Some(runs) => {
                let width = runs.last().map_or(0.0, |r| r.x + r.width);
                let left = at.x - width * align.to_factor();
                let open = format!("<text font-size=\"{}\"", num(size));
                (open, spans(&runs, Pos2::new(left, baseline)))
            }
        };
        let body = format!(" xml:space=\"preserve\">{text}</text>");
        if bold && TEXT_FACE.has_bold {
            open.push_str(" font-weight=\"bold\"");
        }
        let mut stroke = bold && !TEXT_FACE.has_bold;
        if stroke
            && self.opts.bold_stroke_as_path
            && let Some(d) = stroke_outline(&format!("{open}{body}"), self.fonts)
        {
            let _ = write!(self.out, "<path d=\"{d}\" fill=\"none\"");
            self.bold_stroke(c);
            self.out.push_str("/>\n");
            stroke = false;
        }
        self.out.push_str(&open);
        paint(&mut self.out, "fill", c);
        if stroke {
            self.bold_stroke(c);
            self.out.push_str(" paint-order=\"stroke\"");
        }
        self.out.push_str(&body);
        self.out.push('\n');
    }

    /// The stroke that makes text bold, in its colour `c`.
    fn bold_stroke(&mut self, c: Color32) {
        self.stroke(Some((BOLD_STROKE, c)));
        self.out.push_str(" stroke-linejoin=\"round\"");
    }
}

/// The runs of a row whose baseline starts at `at`, each placed by itself: usvg
/// shapes text with the same `x` as one piece, in every font it names.
fn spans(runs: &[Run], at: Pos2) -> String {
    let mut out = String::new();
    for run in runs {
        let _ = write!(
            out,
            "<tspan x=\"{}\" y=\"{}\" font-family=\"{}\">{}</tspan>",
            num(at.x + run.x),
            num(at.y),
            escape(&run.family),
            escape(&run.text)
        );
    }
    out
}

/// The glyph outlines of `text`, one `<text>` element, as the `d` of a
/// path in the same user space; `None` when it has no visible glyphs.
fn stroke_outline(text: &str, fonts: &ExportFonts) -> Option<String> {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><g font-family=\"{}\">{text}</g></svg>",
        escape(&fonts.text_family())
    );
    let tree = usvg::Tree::from_str(&svg, &fonts.usvg_options()).ok()?;
    let mut d = String::new();
    outlines(tree.root(), false, &mut d);
    (!d.is_empty()).then_some(d)
}

/// Appends the paths under `group` to `d`; only those of text (`in_text`)
/// when not inside a text node yet.
fn outlines(group: &usvg::Group, in_text: bool, d: &mut String) {
    for node in group.children() {
        match node {
            Node::Group(g) => outlines(g, in_text, d),
            Node::Text(t) => outlines(t.flattened(), true, d),
            Node::Path(p) if in_text => {
                let Some(path) = p.data().clone().transform(p.abs_transform()) else {
                    continue;
                };
                for seg in path.segments() {
                    if !d.is_empty() {
                        d.push(' ');
                    }
                    let pt = |p: usvg::tiny_skia_path::Point| format!("{} {}", num(p.x), num(p.y));
                    let _ = match seg {
                        PathSegment::MoveTo(a) => write!(d, "M{}", pt(a)),
                        PathSegment::LineTo(a) => write!(d, "L{}", pt(a)),
                        PathSegment::QuadTo(a, b) => write!(d, "Q{} {}", pt(a), pt(b)),
                        PathSegment::CubicTo(a, b, c) => {
                            write!(d, "C{} {} {}", pt(a), pt(b), pt(c))
                        }
                        PathSegment::Close => write!(d, "Z"),
                    };
                }
            }
            _ => {}
        }
    }
}
