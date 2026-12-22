//! What the canvas keeps between frames (the layout, the turns of elbow
//! connectors, the minimap's mesh) never shows an old map: after every
//! change a window draws exactly what a new one does.

use std::sync::Arc;

use eframe::egui::{Rect, Shape, epaint::Mesh, vec2};
use reasoncraft::doc_tab::DocTab;
use reasoncraft::settings::MinimapMode;
use reasoncraft::theme::ThemeChoice;
use reasoncraft_core::fixtures::sample_iot_like;
use reasoncraft_core::{Acceptance, CardKind, ConnectorStyle, Item, LayoutDirection, Parent};

use crate::common::{H, app_with_doc, build, harness};

/// Everything the last frame drew inside the map's part of the window.
fn drawn(h: &H) -> Vec<Shape> {
    let view = h.state().tabs[0].viewport.expect("the map shows");
    let inside = |clip: Rect| view.contains_rect(clip);
    let shapes = h.output().shapes.iter();
    shapes
        .filter(|s| inside(s.clip_rect))
        .map(|s| s.shape.clone())
        .collect()
}

/// The minimap's mesh: the only one the map draws, as connectors here are
/// never tapered.
fn minimap(h: &H) -> Arc<Mesh> {
    let mut meshes = drawn(h).into_iter().filter_map(|s| match s {
        Shape::Mesh(m) => Some(m),
        _ => None,
    });
    let mesh = meshes.next().expect("the minimap shows");
    assert!(meshes.next().is_none(), "one mesh");
    mesh
}

/// A new window showing what `h` does.
fn fresh(h: &H) -> H {
    let old = h.state();
    let mut app = app_with_doc(old.tabs[0].doc.clone());
    app.settings = old.settings.clone();
    app.left_panel = old.left_panel;
    let mut new = build(app);
    new.set_size(
        h.ctx
            .input(|i| i.viewport_rect().size() * i.pixels_per_point()),
    );
    new.run();
    let tab = &mut new.state_mut().tabs[0];
    tab.camera = h.state().tabs[0].camera;
    tab.selection = h.state().tabs[0].selection;
    new.run();
    new
}

/// A window with the whole of a map in view, drawn with elbows.
fn window() -> H {
    let mut app = app_with_doc(sample_iot_like(60));
    app.settings.minimap = MinimapMode::On;
    app.settings.connector_style = ConnectorStyle::Elbow;
    harness(app)
}

/// `shapes` with each text as what it says, where and how: its glyphs'
/// places in the font texture depend on what was drawn before.
fn comparable(shapes: Vec<Shape>) -> Vec<(String, Shape)> {
    let plain = |s| match s {
        Shape::Text(t) => {
            let format = &t.galley.job.sections[0].format;
            let said = (t.galley.text(), t.pos, &format.font_id, format.color);
            (format!("{said:?}"), Shape::Noop)
        }
        other => (String::new(), other),
    };
    shapes.into_iter().map(plain).collect()
}

#[test]
fn the_canvas_never_draws_what_it_kept_for_another_map() {
    let mut h = window();
    type Change = (&'static str, fn(&mut H));
    let changes: [Change; 8] = [
        ("add", |h| {
            let tab = &mut h.state_mut().tabs[0];
            let claim = Parent::Box(tab.doc.root);
            tab.doc.add_card(claim, CardKind::Reason, "New").unwrap();
            tab.bump_revision();
        }),
        ("rating", |h| {
            let tab = &mut h.state_mut().tabs[0];
            for node in tab.doc.boxes.values_mut().take(9) {
                node.acceptance = Some(Acceptance::Reject);
            }
            tab.bump_revision();
        }),
        ("numbers", |h| h.state_mut().settings.show_numbers = true),
        ("direction", |h| {
            let tab = &mut h.state_mut().tabs[0];
            tab.doc.layout_direction = LayoutDirection::LeftRight;
            tab.fit_pending = true;
            tab.bump_revision();
        }),
        ("zoom", |h| h.state_mut().tabs[0].camera.zoom *= 1.3),
        ("theme", |h| {
            let dark = h.state().tokens.dark;
            h.state_mut().settings.theme = match dark {
                true => ThemeChoice::Light,
                false => ThemeChoice::Dark,
            };
        }),
        ("window size", |h| {
            h.set_size(vec2(1200.0, 800.0));
        }),
        ("curved", |h| {
            h.state_mut().settings.connector_style = ConnectorStyle::Curved;
        }),
    ];
    for (name, change) in changes {
        let before = comparable(drawn(&h));
        let root = h.state().tabs[0].doc.root;
        h.state_mut().tabs[0].selection = Some(Item::Box(root));
        change(&mut h);
        h.run();
        let now = comparable(drawn(&h));
        assert!(now != before, "{name}: something changes");
        let want = comparable(drawn(&fresh(&h)));
        assert_eq!(now.len(), want.len(), "{name}");
        for (i, (a, b)) in now.iter().zip(&want).enumerate() {
            assert!(a == b, "{name}: shape {i} as in a new window: {a:?} {b:?}");
        }
    }
}

#[test]
fn the_minimap_is_kept_until_it_changes() {
    let mut h = window();
    let first = minimap(&h);
    h.state_mut().tabs[0].camera.zoom = 1.4;
    h.state_mut().tabs[0].camera.offset += vec2(-80.0, 40.0);
    h.run();
    assert!(Arc::ptr_eq(&first, &minimap(&h)), "zoom and pan");

    h.set_size(vec2(1300.0, 850.0));
    h.run();
    let moved = minimap(&h);
    assert!(*moved != *first, "it moved with the window's corner");

    // egui's scale follows the app's setting.
    h.state_mut().settings.ui_scale = 1.5;
    h.run();
    assert!(*minimap(&h) != *moved, "display scale");
    let tab = DocTab::from_document(sample_iot_like(90));
    let old = minimap(&h);
    h.state_mut().tabs[0] = tab;
    h.run();
    assert!(*minimap(&h) != *old, "another map");
}
