//! What an opened map first shows: all of it, but never below 75 %; then
//! the main claim, at the edge its children grow away from.

use eframe::egui::{self, Rect, Vec2, vec2};
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::Action;
use reasoncraft::doc_tab::DocTab;
use reasoncraft_core::fixtures::sample_iot_like;
use reasoncraft_core::{Document, Item, LayoutDirection};

use crate::common::{self, H, app_with_doc};
use crate::zoom_view::on_screen;

/// How far the claim may be from its edge of the view.
const NEAR: f32 = 60.0;

fn large_map(direction: LayoutDirection) -> Document {
    let mut doc = sample_iot_like(60);
    doc.layout_direction = direction;
    doc
}

fn shown(app: ReasonCraftApp, size: Vec2) -> H {
    let mut h = common::builder()
        .with_size(size)
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    h.run();
    h
}

/// The zoom, the main claim on screen, and the view.
fn view(h: &mut H) -> (f32, Rect, Rect) {
    let root = h.state().active_tab().doc.root;
    let (claim, view) = on_screen(h, Item::Box(root));
    (h.state().active_tab().camera.zoom, claim, view)
}

/// The claim is readable, inside the view and centred along the edge the
/// map starts from.
fn assert_at_the_start(h: &mut H, direction: LayoutDirection, what: &str) {
    let (zoom, claim, view) = view(h);
    let what = format!("{what}, {direction:?}: {claim:?} in {view:?} at {zoom}");
    assert_eq!(zoom, 0.75, "{what}");
    assert!(view.contains_rect(claim), "{what}");
    let off = claim.center() - view.center();
    let (centred, near) = match direction {
        LayoutDirection::TopDown => (off.x, claim.top() - view.top()),
        LayoutDirection::BottomUp => (off.x, view.bottom() - claim.bottom()),
        LayoutDirection::LeftRight => (off.y, claim.left() - view.left()),
    };
    assert!(centred.abs() < 1.0, "centred: {what}");
    assert!((0.0..NEAR).contains(&near), "at the start: {what}");
}

const DIRECTIONS: [LayoutDirection; 3] = [
    LayoutDirection::TopDown,
    LayoutDirection::BottomUp,
    LayoutDirection::LeftRight,
];

#[test]
fn a_large_map_opens_at_its_main_claim_in_every_direction() {
    for direction in DIRECTIONS {
        let app = app_with_doc(large_map(direction));
        let mut h = shown(app, vec2(1400.0, 900.0));
        assert_at_the_start(&mut h, direction, "1400 wide");
    }
}

#[test]
fn a_map_that_fits_opens_whole() {
    let mut h = common::harness_with_doc(Document::new("A claim"));
    let (zoom, claim, view) = view(&mut h);
    assert_eq!(zoom, 1.0);
    assert!((claim.center() - view.center()).length() < 1.0);
}

/// Zoom fit and Fit selection show all of it, however small.
#[test]
fn fitting_still_shows_the_whole_map() {
    let mut h = common::harness_with_doc(large_map(LayoutDirection::TopDown));
    h.state_mut().push(Action::ZoomFit);
    h.run();
    let zoom = view(&mut h).0;
    assert!(zoom < 0.75, "fitted at {zoom}");
    // And it stays: the opening view does not come back.
    h.run_steps(5);
    assert_eq!(view(&mut h).0, zoom);
}

/// Every tab opens so when it is first shown, not only the first.
#[test]
fn a_tab_behind_another_opens_at_its_claim_too() {
    let mut app = app_with_doc(large_map(LayoutDirection::TopDown));
    for direction in [LayoutDirection::BottomUp, LayoutDirection::LeftRight] {
        app.tabs.push(DocTab::from_document(large_map(direction)));
    }
    let mut h = shown(app, vec2(1400.0, 900.0));
    for (i, direction) in DIRECTIONS.into_iter().enumerate() {
        // Long after the start: each tab has its own first view.
        for _ in 0..10 {
            h.step();
        }
        h.state_mut().active = i;
        h.run();
        assert_at_the_start(&mut h, direction, "tab");
    }
}

/// The interface size applies after the first frame, and changes the size
/// of the canvas in points: the view is made for the new size.
#[test]
fn the_view_is_made_for_the_interface_size() {
    for direction in DIRECTIONS {
        let mut app = app_with_doc(large_map(direction));
        app.settings.ui_scale = 2.0;
        let mut h = shown(app, vec2(1400.0, 900.0));
        assert_at_the_start(&mut h, direction, "at 200 %");
    }
}

/// A window can get its own size after its first frames (maximised, say).
#[test]
fn the_view_follows_a_window_that_gets_its_size_late() {
    let app = app_with_doc(large_map(LayoutDirection::TopDown));
    let mut h = common::builder()
        .with_size(vec2(500.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    h.set_size(vec2(1400.0, 900.0));
    h.run();
    assert_at_the_start(&mut h, LayoutDirection::TopDown, "sized late");
}

/// A map moved right after it opened stays where the user put it, also
/// when the window changes size.
#[test]
fn a_view_moved_at_once_is_kept() {
    let mut h = common::build(app_with_doc(large_map(LayoutDirection::TopDown)));
    h.step();
    let before = view(&mut h).1;
    h.state_mut().tabs[0].camera.offset += egui::vec2(-300.0, -200.0);
    h.step();
    h.set_size(vec2(1380.0, 890.0));
    h.run();
    let after = view(&mut h).1;
    assert!(
        (after.min - before.min).length() > 200.0,
        "{before:?} to {after:?}"
    );
}
