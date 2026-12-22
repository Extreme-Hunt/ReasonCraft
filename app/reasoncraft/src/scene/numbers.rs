//! The map's numbering: each numbered box shows its outline number (from
//! [`Layout::numbers`], numbered like the Outline) at the left of its
//! indicator row, and its link glyph and comment badge move
//! right to make room for it.

use std::collections::HashMap;

use eframe::egui::{Align, Rect, pos2, vec2};
use reasoncraft_core::{Layout, NodeId};

use super::build::Builder;
use super::metrics::{BOX_FONT_SIZE, screen_font};
use super::rating::{CORNER_INSET, indicator_centre};
use super::{Shape, TextRows};

/// The numbers' text size: 0.8 × the box text size.
pub const NUMBER_SIZE: f32 = 0.8 * BOX_FONT_SIZE;

/// Where `number` goes in the box at `world` (world units) whose indicator
/// row is `row` high, drawn at `zoom`: at the row's left end,
/// [`CORNER_INSET`] from the box's left edge, centred on the row like the
/// other marks. Measured at the screen font size it is drawn at.
pub fn number_rect(world: Rect, row: f32, number: &str, fonts: &dyn TextRows, zoom: f32) -> Rect {
    let size = screen_font(NUMBER_SIZE, zoom).map_or(NUMBER_SIZE * zoom, |f| f.size);
    let width = fonts.text_width(number, size) / zoom;
    let height = fonts.line_height(size) / zoom;
    let top = indicator_centre(world, row) - height / 2.0;
    Rect::from_min_size(pos2(world.left() + CORNER_INSET, top), vec2(width, height))
}

/// The part of the box at `world` its number is in, wherever that ends:
/// known without measuring the number, as no character is wider than its
/// size. A long number may reach past the box.
pub(super) fn number_strip(world: Rect, number: &str) -> Rect {
    let widest = number.len() as f32 * NUMBER_SIZE;
    world.with_max_x(world.left() + CORNER_INSET + widest)
}

/// More than the link glyph and comment badge after a number take (world
/// units).
pub(super) const MARKS_ROOM: f32 = 60.0;

/// How far right the link glyph and comment badge of each numbered box in
/// `layout` move to clear its number (its width and a gap), at `zoom`:
/// only where the number is drawn (see [`Builder::number`]). Boxes whose
/// number and marks all lie outside the world rect `view` are left out, as
/// measuring every number of a large map takes long.
pub fn marks_leads(
    layout: &Layout,
    fonts: &dyn TextRows,
    zoom: f32,
    view: Rect,
) -> HashMap<NodeId, f32> {
    if screen_font(NUMBER_SIZE, zoom).is_none() {
        return HashMap::new();
    }
    layout
        .numbers
        .iter()
        .filter_map(|(&id, number)| {
            let world = *layout.boxes.get(&id)?;
            let row = layout.indicator_row(id);
            let mut reach = number_strip(world, number);
            reach.max.x += MARKS_ROOM;
            if row <= 0.0 || !view.intersects(reach) {
                return None;
            }
            let rect = number_rect(world, row, number, fonts, zoom);
            Some((id, rect.width() + CORNER_INSET))
        })
        .collect()
}

impl Builder<'_> {
    /// The muted outline `number` of the box at `world`, in its indicator
    /// row (`row` high). Left out when too small to read.
    pub(super) fn number(&mut self, world: Rect, row: f32, number: &str) {
        let zoom = self.opts.zoom;
        if screen_font(NUMBER_SIZE, zoom).is_none() || !self.visible(number_strip(world, number)) {
            return;
        }
        let rect = number_rect(world, row, number, self.fonts, zoom);
        if !self.visible(rect) {
            return;
        }
        self.shapes.push(Shape::Text {
            origin: rect.min,
            rows: vec![number.to_owned()],
            size: NUMBER_SIZE,
            bold: false,
            color: self.opts.tokens.text_muted,
            align: Align::Min,
            line_height: self.fonts.line_height(NUMBER_SIZE),
        });
    }
}
