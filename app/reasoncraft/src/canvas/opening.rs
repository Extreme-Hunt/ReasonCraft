//! How a map first shows when it is opened: all of it if it can still be
//! read then, else the main claim with what is next to it (see
//! [`Camera::open`]).

use eframe::egui::Rect;

use super::Camera;

/// How long the first view follows the size of the canvas, in seconds: the
/// window gets its size, the interface size and its panels in the first
/// frames (or is maximised), and a view made for another size is off.
pub(crate) const SETTLE_SECS: f64 = 1.0;

/// Where a tab is with its first view.
#[derive(Clone, Copy, Debug, Default)]
pub enum Opening {
    /// Not shown yet.
    #[default]
    Waiting,
    /// First shown at `since` (egui time), last with this camera.
    Shown { since: f64, camera: Camera },
    /// The view is the user's.
    Done,
}

impl Opening {
    /// Whether the first view is to be made (again) for a canvas of `new`:
    /// on the first frame with room for it, and while the canvas still
    /// changes size at the start, unless the view was moved meanwhile.
    pub fn wants_view(&mut self, camera: &Camera, old: Option<Rect>, new: Rect, now: f64) -> bool {
        match *self {
            // A window without a size yet has nothing to fit in.
            Opening::Waiting => new.is_positive(),
            Opening::Shown { since, camera: own } => {
                if *camera != own || now - since > SETTLE_SECS {
                    *self = Opening::Done;
                    return false;
                }
                old != Some(new) && new.is_positive()
            }
            Opening::Done => false,
        }
    }

    /// The view was made at `now`, with `camera`.
    pub fn shown(&mut self, camera: Camera, now: f64) {
        let since = match *self {
            Opening::Shown { since, .. } => since,
            _ => now,
        };
        *self = Opening::Shown { since, camera };
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};

    use super::*;

    const SIZED: Rect = Rect::from_min_max(pos2(0.0, 100.0), pos2(800.0, 600.0));

    /// A window can have no size on its first frames.
    #[test]
    fn the_first_view_waits_for_a_size() {
        let camera = Camera::default();
        let mut opening = Opening::default();
        let flat = Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 0.0));
        for none in [Rect::ZERO, Rect::NOTHING, flat] {
            assert!(!opening.wants_view(&camera, None, none, 0.0), "{none:?}");
        }
        // However long that took.
        assert!(opening.wants_view(&camera, Some(flat), SIZED, 60.0));
    }

    #[test]
    fn it_is_made_again_only_for_a_new_size_at_the_start() {
        let camera = Camera::default();
        let wider = SIZED.expand2(vec2(50.0, 0.0));
        let shown = Opening::Shown { since: 5.0, camera };
        let again = |mut o: Opening, old, now| o.wants_view(&camera, Some(old), SIZED, now);
        assert!(!again(shown, SIZED, 5.1), "the same size");
        assert!(again(shown, wider, 5.1), "a new one");
        assert!(!again(shown, wider, 5.1 + SETTLE_SECS), "later on");
        let mut moved = camera;
        moved.zoom *= 1.5;
        let mut opening = shown;
        assert!(
            !opening.wants_view(&moved, Some(wider), SIZED, 5.1),
            "moved"
        );
        assert!(matches!(opening, Opening::Done));
    }
}
