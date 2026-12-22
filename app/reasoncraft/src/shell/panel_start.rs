//! Whether the Building panel is open when the app starts: beside the Text
//! panel it leaves the map too little room in a narrow window. From then
//! on it is the user's, whatever the window does.

use eframe::egui;

use crate::app::ReasonCraftApp;
use crate::canvas::opening::user_acted;

/// In a window narrower than this, in points, the panel starts closed.
pub const OPEN_FROM: f32 = 1100.0;

/// Where the panel's start is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum PanelStart {
    /// Not shown yet.
    #[default]
    Waiting,
    /// Open or not for the window's `width` in points. The window may
    /// still get its size, however long the start takes.
    Set { open: bool, width: f32 },
    /// It is as the user has it.
    Done,
}

/// Open or close the Building panel for the window's width until the user
/// does something, in the panel or elsewhere.
pub(super) fn building(ctx: &egui::Context, app: &mut ReasonCraftApp) {
    if !ctx.content_rect().is_positive() {
        return;
    }
    // The interface size of the settings applies from the next frame on:
    // the width counts in the points of that size.
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let scale = native * app.settings.ui_scale_factor();
    let width = ctx.content_rect().width() * ctx.pixels_per_point() / scale;
    match app.panel_start {
        PanelStart::Done => return,
        PanelStart::Set { open, width: seen } => {
            // Input on a frame with a new width came before it was seen.
            if app.left_panel != open || (user_acted(ctx) && seen == width) {
                app.panel_start = PanelStart::Done;
                return;
            }
        }
        PanelStart::Waiting => {}
    }
    app.left_panel = width >= OPEN_FROM;
    app.panel_start = PanelStart::Set {
        open: app.left_panel,
        width,
    };
}
