//! What a screen reader asks of a map item: focus or click it (select it
//! and show it) or scroll it into view (show it, keeping the selection).

use eframe::egui::{self, Rect, accesskit};
use reasoncraft_core::{Item, Layout};

use super::{item_node_id, world_rect};
use crate::actions::Action;
use crate::canvas::camera::{Camera, REVEAL_MARGIN};

/// The actions every item node offers.
pub(super) const OFFERED: [accesskit::Action; 3] = [
    accesskit::Action::Focus,
    accesskit::Action::Click,
    accesskit::Action::ScrollIntoView,
];

/// Carry out this frame's action requests aimed at one of `items`.
pub(super) fn handle(
    ui: &egui::Ui,
    camera: &mut Camera,
    items: &[(Item, String)],
    layout: &Layout,
    view: Rect,
    pending: &mut Vec<Action>,
) {
    let requests: Vec<accesskit::ActionRequest> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::AccessKitActionRequest(r) => Some(r.clone()),
                _ => None,
            })
            .collect()
    });
    for request in requests {
        let Some(&(item, _)) = items
            .iter()
            .find(|(item, _)| item_node_id(*item).accesskit_id() == request.target_node)
        else {
            continue;
        };
        match request.action {
            accesskit::Action::Focus | accesskit::Action::Click => {
                pending.push(Action::Select(Some(item)));
                pending.push(Action::RevealSelection);
                // The arrow keys work the map while it has the focus.
                ui.memory_mut(|m| m.request_focus(crate::canvas::canvas_id()));
            }
            accesskit::Action::ScrollIntoView => {
                if let Some(world) = world_rect(layout, item) {
                    camera.reveal(world, view, REVEAL_MARGIN);
                    ui.ctx().request_repaint();
                }
            }
            _ => {}
        }
    }
}
