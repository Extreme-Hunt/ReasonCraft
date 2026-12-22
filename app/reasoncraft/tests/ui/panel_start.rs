//! The Building panel starts closed in a window under 1100 points wide,
//! and is the user's from then on.

use eframe::egui::vec2;
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::{Action, Panel};

use crate::common::{self, H};

fn at(width: f32, ui_scale: f32) -> H {
    let mut app = ReasonCraftApp::new_for_test();
    app.settings.ui_scale = ui_scale;
    let mut h = common::builder()
        .with_size(vec2(width, 800.0))
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    h.run();
    h
}

#[test]
fn it_starts_by_the_width_in_points() {
    for (width, scale, open) in [
        (1100.0, 1.0, true),
        (1099.0, 1.0, false),
        // 1366 pixels are 1093 points at 125 %.
        (1366.0, 1.25, false),
        (1366.0, 1.0, true),
        (2200.0, 2.0, true),
        (2190.0, 2.0, false),
    ] {
        let h = at(width, scale);
        assert_eq!(h.state().left_panel, open, "{width} at {scale}");
        assert!(h.state().right_panel, "the Text panel stays");
    }
}

/// The very first frame has it right too, whatever the interface size.
#[test]
fn it_does_not_flash() {
    let mut app = ReasonCraftApp::new_for_test();
    app.settings.ui_scale = 1.5;
    let mut h = common::builder()
        .with_size(vec2(1400.0, 800.0))
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    assert!(!h.state().left_panel);
    h.step();
    assert!(!h.state().left_panel);
}

#[test]
fn a_choice_of_the_user_stands() {
    let mut h = at(1000.0, 1.0);
    h.state_mut().push(Action::TogglePanel(Panel::Left));
    h.run();
    assert!(h.state().left_panel, "opened in a narrow window");
    h.set_size(vec2(900.0, 800.0));
    h.run();
    assert!(h.state().left_panel, "and it stays open");

    let mut h = at(1400.0, 1.0);
    h.state_mut().push(Action::TogglePanel(Panel::Left));
    h.run();
    h.set_size(vec2(1500.0, 800.0));
    h.run();
    assert!(!h.state().left_panel, "closed in a wide one");
}

/// Narrowing the window later closes nothing.
#[test]
fn a_later_resize_changes_nothing() {
    let mut h = at(1400.0, 1.0);
    for _ in 0..10 {
        h.step();
    }
    h.set_size(vec2(900.0, 800.0));
    h.run();
    assert!(h.state().left_panel);
}
