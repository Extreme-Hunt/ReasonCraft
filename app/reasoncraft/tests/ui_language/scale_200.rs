//! At 200 % interface size in a 1280 × 800 window (640 × 400 points), in
//! English and Dutch, no text is cut off, shortened with "…" or drawn over
//! another text: on every ribbon tab, the Text panel's tabs beside the
//! Building panel, in the export dialog and on the File pages, Settings
//! among them.
//!
//! Text hidden entirely past a non-scrolling edge is never painted, so this
//! test cannot see it; message dialogs, the spelling panel, comments and the
//! find bar are not covered either.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, LayerId, Rect, epaint};
use egui_kittest::{Harness, kittest::Queryable};
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::Action;
use reasoncraft::app::RibbonTab;
use reasoncraft::export::ExportFormat;
use reasoncraft::i18n::t;
use reasoncraft::settings::TextTab;
use reasoncraft_core::fixtures::sample_iot_like;

use super::lock;
use crate::common::app_with_doc;

type H = Harness<'static, ReasonCraftApp>;

/// A text painted in a frame: its words, where it is, what clips it, on
/// which layer, and whether egui shortened it.
#[derive(Clone, Debug)]
struct Painted {
    text: String,
    rect: Rect,
    clip: Rect,
    layer: LayerId,
    elided: bool,
}

impl Painted {
    /// The part of it that shows.
    fn visible(&self) -> Rect {
        self.rect.intersect(self.clip)
    }

    fn cut(&self) -> bool {
        !self.clip.expand(0.5).contains_rect(self.rect)
    }
}

/// The texts of the last frame, per layer (egui's output loses the layers).
type Frame = Arc<Mutex<Vec<Painted>>>;

/// Shortening that is meant (the full text is a tooltip or a click away):
/// a name for the report, and which texts it covers. Map text is the
/// user's own and of any length: the map's boxes, the Outline's rows, the
/// Check tab's card titles, the document's title in the title bar and on
/// its tab. (The Recent page shortens a long folder in its middle itself,
/// which is not egui's shortening; the test's long one shows that way.)
const SHORTENED: [(&str, Meant); 1] = [("map text", |p, doc| {
    doc.iter().any(|d| p.text.contains(d.as_str()))
})];

/// Whether a shortened text (with the document's texts) is meant so.
type Meant = fn(&Painted, &[String]) -> bool;

/// Records every text the frame painted, read per layer just before the
/// frame ends (no shape is added after the app's own drawing).
fn collect(ctx: &egui::Context, out: &Frame) {
    fn walk(s: &epaint::Shape, clip: Rect, layer: LayerId, out: &mut Vec<Painted>) {
        match s {
            epaint::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, layer, out)),
            epaint::Shape::Text(t) if !t.galley.job.text.trim().is_empty() => out.push(Painted {
                text: t.galley.job.text.clone(),
                rect: t.galley.rect.translate(t.pos.to_vec2()),
                clip,
                layer,
                elided: t.galley.elided,
            }),
            _ => {}
        }
    }
    let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
    if !layers.contains(&LayerId::background()) {
        layers.push(LayerId::background());
    }
    let mut found = Vec::new();
    ctx.graphics(|g| {
        for layer in layers {
            for c in g.get(layer).iter().flat_map(|l| l.all_entries()) {
                walk(&c.shape, c.clip_rect, layer, &mut found);
            }
        }
    });
    *out.lock().unwrap() = found;
}

/// A map with a long name deep in a folder tree, on the Recent page.
const RECENT_FOLDER: &str = "C:/Users/Annemarie van der Berg-Janssen/Documents/School/Filosofie/Argumentatieleer/Werkgroep 3";
const RECENT_NAME: &str = "Slimme sensoren in huis, tweede versie na de feedback.rcraft";

/// The test map with both side panels, at 200 % in `lang`.
fn harness(lang: &str) -> (H, Frame) {
    let mut app = app_with_doc(sample_iot_like(30));
    app.settings.ui_scale = 2.0;
    app.right_panel = true;
    let file = format!("{RECENT_FOLDER}/{RECENT_NAME}");
    app.settings.recent_files = vec![std::path::PathBuf::from(file)];
    let frame = Frame::default();
    let seen = frame.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_max_steps(32)
        .build_ui_state(
            move |ui, app: &mut ReasonCraftApp| {
                app.show(ui);
                collect(ui.ctx(), &seen);
            },
            app,
        );
    h.state_mut()
        .push(Action::SetUiLanguage(Some(lang.to_owned())));
    h.run();
    // Closed at the start in a window this narrow: opened by the user.
    h.state_mut().left_panel = true;
    h.run();
    assert_eq!(h.ctx.content_rect().size(), egui::vec2(640.0, 400.0));
    (h, frame)
}

/// Every text of the frame that shows, checked to be among those recorded
/// per layer (so that none escapes the checks).
fn texts(h: &H, frame: &Frame) -> Vec<Painted> {
    let all = frame.lock().unwrap().clone();
    let flat = h
        .output()
        .shapes
        .iter()
        .filter(|c| match &c.shape {
            epaint::Shape::Text(t) => !t.galley.job.text.trim().is_empty(),
            _ => false,
        })
        .count();
    assert_eq!(all.len(), flat, "every text is seen on its layer");
    all.into_iter()
        .filter(|p| p.clip.intersects(p.rect))
        .collect()
}

/// Scrolls the area under `p` towards each side where it is cut, and says
/// whether those edges of it then come into view: scrolled content is not
/// cut off. A text cut at both edges at once fails the check: scrolling
/// can only bring one of them into view.
fn scrolls_into_view(h: &mut H, frame: &Frame, p: &Painted) -> bool {
    let step = 40.0;
    let (below, above) = (
        p.rect.bottom() > p.clip.bottom() + 0.5,
        p.rect.top() < p.clip.top() - 0.5,
    );
    let (right, left) = (
        p.rect.right() > p.clip.right() + 0.5,
        p.rect.left() < p.clip.left() - 0.5,
    );
    let delta = egui::vec2(
        if right {
            -step
        } else if left {
            step
        } else {
            0.0
        },
        if below {
            -step
        } else if above {
            step
        } else {
            0.0
        },
    );
    let shown = |q: &Painted| {
        let c = q.clip.expand(0.5);
        (!below || q.rect.bottom() <= c.bottom())
            && (!above || q.rect.top() >= c.top())
            && (!right || q.rect.right() <= c.right())
            && (!left || q.rect.left() >= c.left())
    };
    // The same text in the same area (a scroll area keeps its clip).
    let same_area = |q: &Painted| {
        let moved = (q.clip.min - p.clip.min).length() + (q.clip.max - p.clip.max).length();
        q.text == p.text && q.layer == p.layer && moved < 1.0
    };
    for _ in 0..40 {
        // Looked at first: the scrolling for another text may have shown it.
        if texts(h, frame).iter().any(|q| same_area(q) && shown(q)) {
            return true;
        }
        h.hover_at(p.clip.center());
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    false
}

/// What is wrong with the frame on show at `place`, in the texts `checked`
/// picks.
fn problems(
    h: &mut H,
    frame: &Frame,
    place: &str,
    checked: impl Fn(&Painted) -> bool,
) -> Vec<String> {
    let doc: Vec<String> = {
        let d = &h.state().tabs[0].doc;
        (d.boxes.values().map(|b| b.text.clone()))
            .chain([d.meta.title.clone()])
            .filter(|s| !s.is_empty())
            .collect()
    };
    let shown: Vec<Painted> = texts(h, frame).into_iter().filter(checked).collect();
    assert!(!shown.is_empty(), "{place} shows text");
    let mut out = Vec::new();
    for p in shown.iter().filter(|p| p.elided) {
        if !SHORTENED.iter().any(|(_, meant)| meant(p, &doc)) {
            out.push(format!(
                "{place}: {:?} is shortened at {:?}",
                p.text, p.rect
            ));
        }
    }
    for (i, a) in shown.iter().enumerate() {
        for b in shown[i + 1..].iter().filter(|b| b.layer == a.layer) {
            let o = a.visible().intersect(b.visible());
            if o.width() > 0.5 && o.height() > 0.5 {
                out.push(format!(
                    "{place}: {:?} at {:?} overlaps {:?} at {:?}",
                    a.text, a.rect, b.text, b.rect
                ));
            }
        }
    }
    for p in shown.iter().filter(|p| p.cut()) {
        if !scrolls_into_view(h, frame, p) {
            out.push(format!(
                "{place}: {:?} at {:?} is cut off by {:?}",
                p.text, p.rect, p.clip
            ));
        }
    }
    out
}

fn all_texts(_: &Painted) -> bool {
    true
}

#[test]
fn nothing_is_cut_off_or_overlaps_at_200_percent() {
    let _lang = lock();
    let mut all = Vec::new();
    for lang in ["en", "nl"] {
        let (mut h, frame) = harness(lang);
        for tab in [
            RibbonTab::Home,
            RibbonTab::Insert,
            RibbonTab::Evaluate,
            RibbonTab::View,
            RibbonTab::Export,
            RibbonTab::Help,
        ] {
            h.state_mut().ribbon_tab = tab;
            h.run();
            all.extend(problems(
                &mut h,
                &frame,
                &format!("{lang} {tab:?}"),
                all_texts,
            ));
        }
        for text in [
            TextTab::Outline,
            TextTab::Essay,
            TextTab::Check,
            TextTab::Snippets,
            TextTab::Help,
        ] {
            h.state_mut().settings.text_tab = text;
            h.run();
            all.extend(problems(
                &mut h,
                &frame,
                &format!("{lang} {text:?}"),
                all_texts,
            ));
        }
        // A dialog: PNG export, the one with the most choices.
        h.state_mut().push(Action::OpenExport(ExportFormat::Png));
        h.run();
        assert!(
            h.state().export_dialog.is_some(),
            "{lang}: the export dialog"
        );
        // Only the dialog's own texts: the window behind it takes no input,
        // so its panels cannot be scrolled meanwhile.
        let in_dialog = |p: &Painted| p.layer != LayerId::background();
        all.extend(problems(
            &mut h,
            &frame,
            &format!("{lang} export dialog"),
            in_dialog,
        ));
        h.state_mut().export_dialog = None;
        h.state_mut().ribbon_tab = RibbonTab::File;
        h.run();
        let about = format!("{} {}", t("app.name"), env!("CARGO_PKG_VERSION"));
        for (entry, heading) in [
            (
                t(reasoncraft::commands::get("file.new").label),
                t("backstage.new.title"),
            ),
            // The recent map, under its long folder.
            (t("backstage.recent"), RECENT_NAME.to_owned()),
            (t("backstage.document"), t("document.title")),
            (t("backstage.settings"), t("settings.title")),
            (t("backstage.about"), about),
        ] {
            // The entries scroll in a window this short.
            h.get_by_label(&entry).scroll_to_me();
            h.run();
            h.get_by_label(&entry).click();
            h.run();
            assert!(
                texts(&h, &frame).iter().any(|p| p.text == heading),
                "{lang}: {entry:?} shows {heading:?}"
            );
            all.extend(problems(
                &mut h,
                &frame,
                &format!("{lang} File {entry}"),
                all_texts,
            ));
        }
    }
    assert!(
        all.is_empty(),
        "{} problems:\n{}",
        all.len(),
        all.join("\n")
    );
}
