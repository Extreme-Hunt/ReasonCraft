//! The canvas paints the document's scene: box text, connectors, source
//! headers and markers reach the screen.

use crate::common::{app_with_doc, harness};
use eframe::egui::{self, epaint};
use egui_kittest::Harness;
use reasoncraft::ReasonCraftApp;
use reasoncraft::i18n::t;
use reasoncraft_core::{Acceptance, BoxKind, CardKind, Document, Parent, SourceType};

/// Every shape painted in the last frame, groups flattened.
fn shapes(h: &Harness<'_, ReasonCraftApp>) -> Vec<epaint::Shape> {
    fn flatten(s: &epaint::Shape, out: &mut Vec<epaint::Shape>) {
        match s {
            epaint::Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn canvas_paints_the_scene() {
    let mut doc = Document::new("Cities should ban cars");
    let root = doc.root;
    let (_, premise) = doc
        .add_card(Parent::Box(root), CardKind::Reason, "Cleaner air")
        .unwrap();
    doc.add_box(
        Parent::Box(premise),
        BoxKind::Source {
            source_type: SourceType::Statistic,
        },
        "Air report",
    )
    .unwrap();
    doc.boxes.get_mut(&premise).unwrap().acceptance = Some(Acceptance::Accept);
    let mut app = app_with_doc(doc);
    app.left_panel = false;
    let h = harness(app);

    let painted = shapes(&h);
    let texts: Vec<String> = painted
        .iter()
        .filter_map(|s| match s {
            epaint::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    for want in [
        "Cities should ban cars",
        "Cleaner air",
        "Air report",
        &t("source.statistic"),
        "supports",
    ] {
        assert!(texts.iter().any(|t| t == want), "{want:?} in {texts:?}");
    }
    let curves = painted
        .iter()
        .filter(|s| matches!(s, epaint::Shape::CubicBezier(_)))
        .count();
    assert_eq!(curves, 2, "card and source connectors");
    let tk = h.state().tokens;
    let marker = painted.iter().any(|s| {
        matches!(s, epaint::Shape::Circle(c) if c.fill == tk.box_fill && c.stroke.color == tk.reason)
    });
    assert!(marker, "accept marker");
}

#[test]
#[ignore = "timing: run in release"]
fn scene_500_boxes_fast() {
    use reasoncraft::canvas::measure::{EguiMeasure, MeasureCache};
    use reasoncraft::scene::{SceneOptions, build_scene};
    use reasoncraft::theme::Tokens;
    use reasoncraft_core::{LayoutParams, fixtures::sample_iot_like, layout};

    let doc = sample_iot_like(500);
    let ctx = egui::Context::default();
    let mut cache = MeasureCache::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let measure = EguiMeasure::new(ui.ctx(), &mut cache);
        let layout = layout(&doc, &measure, &LayoutParams::default());
        let opts = SceneOptions::export(Tokens::dark(), "en");
        // Warm the glyph cache, then time a whole-map build (no culling).
        build_scene(&doc, &layout, &opts, &measure);
        let started = std::time::Instant::now();
        let runs = 20;
        for _ in 0..runs {
            build_scene(&doc, &layout, &opts, &measure);
        }
        let each = started.elapsed() / runs;
        println!("scene of 500 boxes: {each:?}");
        assert!(each < std::time::Duration::from_millis(4), "{each:?}");
    });
    out.textures_delta.clear();
}

#[test]
fn layout_runs_once_while_idle() {
    use reasoncraft::actions::{Action, apply};
    use reasoncraft::canvas::measure::{EguiMeasure, MeasureCache};
    use reasoncraft_core::{Item, fixtures::sample_iot_like, layout};

    let mut h = harness(app_with_doc(sample_iot_like(100)));
    let runs = |h: &Harness<'_, ReasonCraftApp>| h.state().tabs[0].layout_cache.runs();
    let before = runs(&h);
    assert!(before >= 1);

    for _ in 0..10 {
        h.step();
    }
    // Zoom and pan are screen-side: they never lay the map out again.
    let tab = &mut h.state_mut().tabs[0];
    tab.camera.zoom *= 1.5;
    tab.camera.offset += egui::vec2(40.0, -25.0);
    h.run();
    assert_eq!(runs(&h), before, "idle, zoom and pan");

    // An edit lays out once, and the kept layout is a fresh one.
    let root = h.state().tabs[0].doc.root;
    h.state_mut().tabs[0].selection = Some(Item::Box(root));
    apply(h.state_mut(), Action::AddReason);
    h.run();
    let after_edit = runs(&h);
    assert_eq!(after_edit, before + 1, "edit");
    let mut measures = MeasureCache::default();
    let tab = &h.state().tabs[0];
    let params = h.state().settings.layout_params();
    let measure = EguiMeasure::new(&h.ctx, &mut measures);
    let fresh = layout(&tab.doc, &measure, &params);
    assert_eq!(**tab.layout_cache.last().unwrap(), fresh);

    h.state_mut().settings.show_numbers = true;
    h.run();
    assert_eq!(runs(&h), after_edit + 1, "show_numbers");

    // The app keeps egui's scale at its own setting, so change that.
    h.state_mut().settings.ui_scale = 2.0;
    h.run();
    assert_eq!(h.ctx.pixels_per_point(), 2.0);
    assert_eq!(runs(&h), after_edit + 2, "display scale");
    for _ in 0..5 {
        h.step();
    }
    assert_eq!(runs(&h), after_edit + 2, "idle at the new scale");
}
