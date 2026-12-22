//! Whether the Building panel is open when the app starts: beside the Text
//! panel it leaves the map too little room in a narrow window. From then
//! on it is the user's, whatever the window does.

use eframe::egui;

use crate::app::ReasonCraftApp;
use crate::canvas::opening::SETTLE_SECS;

/// In a window narrower than this, in points, the panel starts closed.
pub const OPEN_FROM: f32 = 1100.0;

/// Where the panel's start is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PanelStart {
    /// It was last set to `open`, first at `since` (egui time; `None`
    /// before the first frame). The window may still get its size.
    Settling { since: Option<f64>, open: bool },
    /// It is as the user has it.
    Done,
}

impl Default for PanelStart {
    fn default() -> Self {
        PanelStart::Settling {
            since: None,
            open: true,
        }
    }
}

/// Open or close the Building panel for the window's width while the app
/// starts, unless the user changed it meanwhile.
pub(super) fn building(ctx: &egui::Context, app: &mut ReasonCraftApp) {
    let PanelStart::Settling { since, open } = app.panel_start else {
        return;
    };
    if !ctx.content_rect().is_positive() {
        return;
    }
    let now = ctx.input(|i| i.time);
    let since = since.unwrap_or(now);
    if app.left_panel != open || now - since > SETTLE_SECS {
        app.panel_start = PanelStart::Done;
        return;
    }
    // The interface size of the settings applies from the next frame on:
    // the width counts in the points of that size.
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let scale = native * app.settings.ui_scale_factor();
    let width = ctx.content_rect().width() * ctx.pixels_per_point() / scale;
    app.left_panel = width >= OPEN_FROM;
    app.panel_start = PanelStart::Settling {
        since: Some(since),
        open: app.left_panel,
    };
}
