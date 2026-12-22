//! What the screen skips costs nothing and changes nothing: text too small
//! to read, and the numbers of boxes out of view.

use std::cell::Cell;

use eframe::egui::{self, vec2};
use reasoncraft_core::fixtures::sample_iot_like;
use reasoncraft_core::layout::IndicatorOptions;
use reasoncraft_core::{Document, Layout, LayoutDirection, LayoutParams, layout};

use super::numbers::{MARKS_ROOM, number_strip};
use super::*;
use crate::canvas::comments::badge_rect;
use crate::canvas::links::link_rect;
use crate::canvas::measure::{EguiMeasure, MeasureCache};

/// One row a text, 8 px a character; counts the texts it is asked for.
#[derive(Default)]
struct Counting {
    rows: Cell<usize>,
    widths: Cell<usize>,
}

impl Measure for Counting {
    fn text_height(&self, _text: &str, _width: f32, _kind: &BoxKind) -> f32 {
        15.0
    }
}

impl TextRows for Counting {
    fn rows(&self, text: &str, _width: f32, _kind: &BoxKind) -> Vec<String> {
        self.rows.set(self.rows.get() + 1);
        vec![text.to_owned()]
    }
    fn line_height(&self, size: f32) -> f32 {
        size
    }
    fn text_width(&self, text: &str, size: f32) -> f32 {
        self.widths.set(self.widths.get() + 1);
        text.len() as f32 * size * 0.6
    }
}

/// A map with numbers, laid out with `box_width` wide boxes.
fn numbered(boxes: usize, box_width: f32, dir: LayoutDirection) -> (Document, Layout) {
    let mut doc = sample_iot_like(boxes);
    doc.layout_direction = dir;
    let params = LayoutParams {
        box_width,
        indicators: IndicatorOptions {
            numbers: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let layout = layout(&doc, &Counting::default(), &params);
    (doc, layout)
}

fn screen(zoom: f32) -> SceneOptions {
    SceneOptions {
        for_export: false,
        include_parking: true,
        numbers: true,
        zoom,
        ..SceneOptions::export(Tokens::dark(), "en")
    }
}

#[test]
fn text_too_small_to_read_is_not_laid_out() {
    let (doc, layout) = numbered(40, 156.0, LayoutDirection::TopDown);
    let asked = |opts: &SceneOptions| {
        let fonts = Counting::default();
        build_scene(&doc, &layout, opts, &fonts);
        fonts.rows.get()
    };
    // Box text of 13 is drawn from 3 px on, citations of 11.5 too.
    assert_eq!(asked(&screen(0.22)), 0);
    let sources = |n: &&reasoncraft_core::BoxNode| matches!(n.kind, BoxKind::Source { .. });
    let cited = doc.boxes.values().filter(sources).count();
    assert!(cited > 0);
    assert_eq!(asked(&screen(0.24)), doc.boxes.len() - cited);
    assert_eq!(asked(&screen(0.27)), doc.boxes.len());
    // An export keeps every text, whatever its size.
    let export = SceneOptions {
        for_export: true,
        ..screen(0.22)
    };
    assert_eq!(asked(&export), doc.boxes.len());
}

/// Views across `layout` at `zoom`, small enough to show a few boxes.
fn views(layout: &Layout, zoom: f32) -> Vec<Rect> {
    let size = vec2(300.0, 200.0) / zoom;
    let area = layout.bounds.size();
    let at = |i: usize, k: f32| layout.bounds.min + area * vec2(i as f32 / 12.0, k);
    (0..=12)
        .flat_map(|i| [0.1, 0.3, 0.5, 0.8].map(|k| Rect::from_min_size(at(i, k), size)))
        .collect()
}

/// Every glyph, badge and number in view is where it would be with every
/// number measured, also in boxes narrower than their number.
#[test]
fn leaving_out_numbers_out_of_view_changes_nothing() {
    let mut marks = 0;
    for (dir, width) in [
        (LayoutDirection::TopDown, 156.0),
        (LayoutDirection::TopDown, 40.0),
        (LayoutDirection::LeftRight, 40.0),
    ] {
        let (doc, layout) = numbered(400, width, dir);
        for zoom in [0.4, 1.0, 2.5] {
            let fonts = Counting::default();
            let all = marks_leads(&layout, &fonts, zoom, Rect::EVERYTHING);
            assert_eq!(all.len(), layout.numbers.len());
            let whole = build_scene(&doc, &layout, &screen(zoom), &fonts);
            for view in views(&layout, zoom) {
                let some = marks_leads(&layout, &fonts, zoom, view);
                for (id, &lead) in &all {
                    let (world, row) = (layout.boxes[id], layout.indicator_row(*id));
                    let glyph = link_rect(world, row, lead);
                    let badge = badge_rect(world, row, lead, 100);
                    if view.intersects(glyph.union(badge)) {
                        assert_eq!(some.get(id), Some(&lead));
                        marks += 1;
                    }
                }
                let opts = SceneOptions {
                    view: Some(view),
                    ..screen(zoom)
                };
                let part = build_scene(&doc, &layout, &opts, &fonts);
                let numbers = |scene: &Scene| -> Vec<(String, Rect)> {
                    let number = |s: &Shape| match s {
                        Shape::Text { rows, size, .. } if *size == NUMBER_SIZE => {
                            let width = fonts.text_width(&rows[0], NUMBER_SIZE);
                            let at = s.bounds().min;
                            Some((rows[0].clone(), Rect::from_min_size(at, vec2(width, 10.0))))
                        }
                        _ => None,
                    };
                    scene.shapes.iter().filter_map(number).collect()
                };
                let mut want = numbers(&whole);
                want.retain(|(_, r)| view.intersects(*r));
                let drawn = numbers(&part);
                assert!(want.iter().all(|n| drawn.contains(n)), "{dir:?} {zoom}");
            }
        }
    }
    assert!(marks > 300, "views with marks in them: {marks}");
}

/// The work follows what is in view, not the size of the map.
#[test]
fn only_numbers_in_view_are_measured() {
    for boxes in [300, 1_200] {
        let (doc, layout) = numbered(boxes, 156.0, LayoutDirection::TopDown);
        let (id, _) = layout.numbers.first().expect("a numbered box");
        let shown = layout.boxes[id];
        let fonts = Counting::default();
        let leads = marks_leads(&layout, &fonts, 1.0, shown);
        assert!(leads.contains_key(id));
        assert!(fonts.widths.get() < 5, "{}", fonts.widths.get());
        let opts = SceneOptions {
            view: Some(shown),
            ..screen(1.0)
        };
        fonts.widths.set(0);
        build_scene(&doc, &layout, &opts, &fonts);
        // Card labels near the view are measured too.
        assert!(fonts.widths.get() < 20, "{}", fonts.widths.get());
    }
}

/// The room taken for a number without measuring it is enough with the
/// app's fonts, at any size they are drawn at, and so is the marks' room.
#[test]
fn a_number_fits_the_strip_taken_for_it() {
    let world = Rect::from_min_size(egui::pos2(100.0, 50.0), vec2(40.0, 60.0));
    for scale in [1.0, 1.5] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let mut cache = MeasureCache::default();
                let fonts = EguiMeasure::new(ui.ctx(), &mut cache);
                for zoom in (30..400).map(|z| z as f32 / 100.0) {
                    for number in ["1", "P8.88.8", "8.88.888.8.8.8.8.8"] {
                        let rect = number_rect(world, 16.0, number, &fonts, zoom);
                        let strip = number_strip(world, number);
                        assert!(strip.contains_rect(rect), "{number} at {zoom}");
                    }
                }
            });
            out.textures_delta.clear();
        }
    }
    let badge = badge_rect(world, 16.0, 0.0, 100);
    assert!(badge.union(link_rect(world, 16.0, 0.0)).right() < world.left() + MARKS_ROOM);
}
