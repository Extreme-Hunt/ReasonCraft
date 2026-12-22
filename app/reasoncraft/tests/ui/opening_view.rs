//! What an opened map first shows: all of it, but never below 75 %; then
//! the main claim, at the edge its children grow away from.

use eframe::egui::{self, Key, Modifiers, Rect, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::{Action, Panel};
use reasoncraft::doc_tab::DocTab;
use reasoncraft::i18n::t;
use reasoncraft::settings::MinimapMode;
use reasoncraft_core::fixtures::sample_iot_like;
use reasoncraft_core::{CardKind, Document, Item, LayoutDirection, Parent};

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

/// `app` in a window of `size` whose frames each take `secs`, before
/// [`Harness::run`](egui_kittest::Harness::run).
fn slow(app: ReasonCraftApp, size: Vec2, secs: f32) -> H {
    common::builder()
        .with_size(size)
        .with_step_dt(secs)
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app)
}

/// Keys that leave the view alone: a shortcut of the app, which takes the
/// press out of the frame's input, and an arrow key of the map.
const KEYS: [(Modifiers, Key); 3] = [
    (Modifiers::NONE, Key::F6),
    (Modifiers::ALT, Key::Q),
    (Modifiers::NONE, Key::ArrowUp),
];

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

/// A cold start can take longer than a second for each frame.
#[test]
fn a_slow_start_opens_at_the_claim_too() {
    for direction in DIRECTIONS {
        let mut app = app_with_doc(large_map(direction));
        app.settings.ui_scale = 2.0;
        let mut h = slow(app, vec2(1366.0, 768.0), 1.2);
        h.run();
        assert_at_the_start(&mut h, direction, "slow frames");
        // The window is maximised long after that.
        h.run_steps(5);
        h.set_size(vec2(2400.0, 1500.0));
        h.run();
        assert_at_the_start(&mut h, direction, "maximised late");
    }
}

/// Once the app is in use, a panel or a window of another size leaves the
/// zoom alone, and the claim where the map starts.
#[test]
fn a_resize_in_use_keeps_the_claim_and_the_zoom() {
    for (direction, (modifiers, key)) in DIRECTIONS.into_iter().zip(KEYS) {
        let mut h = shown(app_with_doc(large_map(direction)), vec2(1400.0, 900.0));
        h.key_press_modifiers(modifiers, key);
        h.run();
        h.state_mut().push(Action::TogglePanel(Panel::Left));
        h.run();
        assert_at_the_start(&mut h, direction, "panel closed");
        h.set_size(vec2(1200.0, 600.0));
        h.run();
        assert_at_the_start(&mut h, direction, "window made smaller");
    }
}

/// A map shown whole does not change its zoom under the user's hands.
#[test]
fn a_whole_map_keeps_its_zoom_in_use() {
    let mut doc = Document::new("A claim");
    for i in 0..5 {
        let root = Parent::Box(doc.root);
        doc.add_card(root, CardKind::Reason, &format!("Reason {i}"))
            .unwrap();
    }
    for (modifiers, key) in KEYS {
        let mut h = shown(app_with_doc(doc.clone()), vec2(1500.0, 900.0));
        let before = view(&mut h).0;
        assert!((0.75..1.0).contains(&before), "fitted at {before}");
        h.key_press_modifiers(modifiers, key);
        h.run();
        h.set_size(vec2(1300.0, 900.0));
        h.run();
        assert_eq!(view(&mut h).0, before, "{key:?}");
    }
}

/// An edit makes the view the user's: it follows the middle again.
#[test]
fn an_edited_map_is_not_moved_back_to_its_claim() {
    let mut h = shown(
        app_with_doc(large_map(LayoutDirection::TopDown)),
        vec2(1400.0, 900.0),
    );
    let root = h.state().tabs[0].doc.root;
    h.state_mut().tabs[0]
        .edit(|d| d.set_text(root, "Edited"))
        .unwrap();
    h.run();
    let before = view(&mut h).1;
    h.set_size(vec2(1400.0, 1000.0));
    h.run();
    let moved = view(&mut h).1.center().y - before.center().y;
    assert!((moved - 50.0).abs() < 1.0, "moved {moved}");
}

/// The minimap, where it shows, leaves the main claim and its "+" button
/// free.
#[test]
fn the_minimap_does_not_cover_the_claim() {
    for direction in DIRECTIONS {
        for (width, height, building) in [
            (700.0, 700.0, false),
            (800.0, 700.0, false),
            (860.0, 700.0, false),
            (1000.0, 700.0, true),
            (1400.0, 900.0, true),
        ] {
            let mut h = shown(app_with_doc(large_map(direction)), vec2(width, height));
            h.state_mut().left_panel = building;
            h.run();
            let what = format!("{direction:?} at {width}x{height}");
            let (zoom, claim, view) = view(&mut h);
            assert_eq!(zoom, 0.75, "{what}");
            assert!(view.contains_rect(claim), "{what}: {claim:?} in {view:?}");
            let Some(map) = h.query_by_label(&t("minimap.name")).map(|n| n.rect()) else {
                assert!(width < 800.0, "{what}: the minimap shows");
                continue;
            };
            let plus = h.get_by_label(&t("plus.open")).rect();
            for free in [claim, plus] {
                assert!(!map.intersects(free), "{what}: {free:?}");
            }
        }
    }
}

/// Also where it always shows, in a view too narrow to go beside it.
#[test]
fn a_minimap_that_always_shows_leaves_the_claim_free() {
    for direction in DIRECTIONS {
        let mut app = app_with_doc(large_map(direction));
        app.settings.minimap = MinimapMode::On;
        app.right_panel = false;
        let mut h = shown(app, vec2(320.0, 700.0));
        let (_, claim, view) = view(&mut h);
        let map = h.get_by_label(&t("minimap.name")).rect();
        assert!(view.contains_rect(claim), "{direction:?}: {claim:?}");
        assert!(!map.intersects(claim), "{direction:?}: {claim:?}, {map:?}");
    }
}
