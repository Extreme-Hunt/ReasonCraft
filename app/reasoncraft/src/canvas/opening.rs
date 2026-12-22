//! How a map first shows when it is opened: all of it if it can still be
//! read then, else the main claim with what is next to it (see
//! [`Camera::open`]), and how that view goes along with the canvas's size.
//!
//! The canvas can get its real size late: the interface size applies from
//! the second frame on, and the window may be maximised after that. On a
//! slow start this takes seconds, so no clock is involved: what ends the
//! first view is what the user does.

use eframe::egui::{Context, Event, Rect};
use reasoncraft_core::{Layout, NodeId};

use super::camera::{Camera, OPEN_ZOOM_MIN, REVEAL_MARGIN};
use super::minimap;
use super::paint::content_bounds;
use crate::doc_tab::DocTab;
use crate::settings::MinimapMode;

/// Where a tab is with its first view.
#[derive(Clone, Copy, Debug, Default)]
pub enum Opening {
    /// Not shown yet.
    #[default]
    Waiting,
    /// Shown, and made anew for another size of the canvas.
    Shown(View),
    /// Shown at the main claim, in an app in use: another size keeps the
    /// claim in its place, and the zoom as it is.
    AtClaim(View),
    /// The view is the user's: another size keeps its middle.
    Done,
}

/// The view as it was made. A tab that differs from it was moved, zoomed
/// or edited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    camera: Camera,
    revision: u64,
    at_claim: bool,
}

impl Opening {
    /// Where the first view is on a frame with a canvas `resized` or not:
    /// `own` says whether the view is still as it was made, and `acted`
    /// whether the user did something.
    fn next(self, own: bool, resized: bool, acted: bool) -> Self {
        match self {
            Opening::Shown(_) | Opening::AtClaim(_) if !own => Opening::Done,
            // Input on a frame with a new size came before that size was
            // seen, so it does not yet speak for the view.
            Opening::Shown(view) if acted && !resized => {
                if view.at_claim {
                    Opening::AtClaim(view)
                } else {
                    Opening::Done
                }
            }
            other => other,
        }
    }
}

/// Whether the user did something this frame: pressed a key or a button,
/// turned the wheel, panned or pinched, or had a screen reader act. Moving
/// the pointer is nothing yet.
pub(crate) fn user_acted(ctx: &Context) -> bool {
    let act = |e: &Event| {
        matches!(
            e,
            Event::Key { pressed: true, .. }
                | Event::PointerButton { pressed: true, .. }
                | Event::MouseWheel { .. }
                | Event::Zoom(_)
                | Event::Touch { .. }
                | Event::AccessKitActionRequest(_)
        )
    };
    // The raw events: a shortcut that was handled is gone from the others.
    ctx.input(|i| i.raw.events.iter().any(act))
}

/// Keep `tab`'s view where it was on the map after a change of fonts, which
/// makes boxes taller or shorter and so moves others. A first view the user
/// has not touched is made anew instead.
pub(super) fn follow_fonts(tab: &mut DocTab, layout: &Layout, canvas: Rect) {
    let Some(before) = tab.laid_out_before.take() else {
        return;
    };
    if std::ptr::eq(&*before, layout) {
        // egui puts new fonts to use a frame later when text was laid out
        // before they were set.
        tab.laid_out_before = Some(before);
        return;
    }
    if let Opening::Shown(view) | Opening::AtClaim(view) = tab.opening
        && view.camera == tab.camera
        && view.revision == tab.revision()
        && tab.editing().is_none()
    {
        // As for a canvas of another size.
        tab.viewport = None;
        return;
    }
    let seen = tab.viewport.unwrap_or(canvas);
    let on_screen = |id: &NodeId| {
        let old = tab.camera.world_rect_to_screen(*before.boxes.get(id)?);
        (layout.boxes.contains_key(id) && seen.intersects(old)).then_some(*id)
    };
    // What the user works on stays put, else the box nearest the middle.
    let nearest = || {
        let middle = tab.camera.screen_to_world(seen.center());
        let away = |r: &Rect| r.distance_sq_to_pos(middle);
        let boxes = before
            .boxes
            .iter()
            .filter(|(id, _)| layout.boxes.contains_key(*id));
        boxes
            .min_by(|(_, a), (_, b)| away(a).total_cmp(&away(b)))
            .map(|(id, _)| *id)
    };
    let kept = (tab.editing().as_ref().and_then(on_screen))
        .or_else(|| tab.selected_box().as_ref().and_then(on_screen))
        .or_else(nearest);
    if let Some(id) = kept {
        let moved = layout.boxes[&id].center() - before.boxes[&id].center();
        tab.camera.offset -= moved * tab.camera.zoom;
    }
}

/// Bring `tab`'s view in line with a canvas of `rect`: its first view, or
/// what is left of the view the canvas had before.
pub(super) fn follow_canvas(
    tab: &mut DocTab,
    layout: &Layout,
    rect: Rect,
    mode: MinimapMode,
    acted: bool,
) {
    let resized = tab.viewport != Some(rect);
    let own = match tab.opening {
        Opening::Shown(view) | Opening::AtClaim(view) => {
            view.camera == tab.camera && view.revision == tab.revision() && tab.editing().is_none()
        }
        Opening::Waiting | Opening::Done => false,
    };
    tab.opening = tab.opening.next(own, resized, acted);
    // A window without a size yet has nothing to fit in.
    if !resized || !rect.is_positive() {
        return;
    }
    let bounds = content_bounds(layout);
    let covered = minimap::shown(mode, bounds, OPEN_ZOOM_MIN, rect)
        .then(|| minimap::panel_rect(rect).expand(REVEAL_MARGIN));
    let to = tab.doc.layout_direction;
    let claim = layout.boxes.get(&tab.doc.root).copied();
    let at_claim = match (tab.opening, claim) {
        (Opening::Waiting | Opening::Shown(_), Some(claim)) => {
            tab.camera.open(bounds, claim, to, rect, covered)
        }
        (Opening::AtClaim(_), Some(claim)) => {
            tab.camera.start_at(claim, to, rect, covered);
            true
        }
        _ => {
            if let Some(old) = tab.viewport {
                tab.camera.follow_resize(old, rect);
            }
            // The box being edited stays in view as the window shrinks.
            if let Some(world) = tab.editing().and_then(|b| layout.boxes.get(&b)) {
                tab.camera.reveal(*world, rect, REVEAL_MARGIN);
            }
            return;
        }
    };
    let view = View {
        camera: tab.camera,
        revision: tab.revision(),
        at_claim,
    };
    tab.opening = match tab.opening {
        Opening::AtClaim(_) => Opening::AtClaim(view),
        _ => Opening::Shown(view),
    };
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};
    use reasoncraft_core::fixtures::{FixedMeasure, sample_iot_like};
    use reasoncraft_core::{LayoutParams, layout};

    use super::*;

    /// A window can have no size on its first frames.
    #[test]
    fn the_first_view_waits_for_a_size() {
        let mut tab = DocTab::from_document(sample_iot_like(30));
        let params = LayoutParams::default();
        let map = layout(&tab.doc, &FixedMeasure, &params);
        let flat = Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 0.0));
        for none in [Rect::ZERO, Rect::NOTHING, flat] {
            follow_canvas(&mut tab, &map, none, MinimapMode::Auto, true);
            assert!(matches!(tab.opening, Opening::Waiting), "{none:?}");
            tab.viewport = Some(none);
        }
        let sized = Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 500.0));
        follow_canvas(&mut tab, &map, sized, MinimapMode::Auto, true);
        assert!(matches!(tab.opening, Opening::Shown(v) if v.at_claim));
        assert_eq!(tab.camera.zoom, OPEN_ZOOM_MIN);
    }

    /// egui can put new fonts to use a frame late: until the map is laid out
    /// anew, the old layout is kept to compare with.
    #[test]
    fn the_view_waits_for_the_layout_with_the_new_fonts() {
        let mut tab = DocTab::from_document(sample_iot_like(30));
        let old = std::sync::Arc::new(layout(&tab.doc, &FixedMeasure, &LayoutParams::default()));
        let canvas = Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 500.0));
        tab.opening = Opening::Done;
        tab.viewport = Some(canvas);
        tab.laid_out_before = Some(std::sync::Arc::clone(&old));
        let camera = tab.camera;
        follow_fonts(&mut tab, &old, canvas);
        assert!(tab.laid_out_before.is_some(), "still waiting");
        assert!(tab.camera == camera);
        let mut new = (*old).clone();
        for rect in new.boxes.values_mut() {
            *rect = rect.translate(vec2(0.0, 40.0));
        }
        follow_fonts(&mut tab, &new, canvas);
        assert!(tab.laid_out_before.is_none());
        assert_eq!(
            tab.camera.offset - camera.offset,
            vec2(0.0, -40.0) * camera.zoom
        );
    }

    #[test]
    fn only_the_user_ends_the_first_view() {
        let view = |at_claim| View {
            camera: Camera::default(),
            revision: 0,
            at_claim,
        };
        for at_claim in [true, false] {
            let shown = Opening::Shown(view(at_claim));
            for (resized, acted) in [(true, false), (false, false), (true, true)] {
                let next = shown.next(true, resized, acted);
                assert!(matches!(next, Opening::Shown(_)), "{resized} {acted}");
            }
            assert!(matches!(shown.next(false, true, false), Opening::Done));
        }
        let used = |at_claim| Opening::Shown(view(at_claim)).next(true, false, true);
        assert!(matches!(used(true), Opening::AtClaim(_)));
        assert!(matches!(used(false), Opening::Done));
        let moved = Opening::AtClaim(view(true)).next(false, false, true);
        assert!(matches!(moved, Opening::Done));
    }
}
