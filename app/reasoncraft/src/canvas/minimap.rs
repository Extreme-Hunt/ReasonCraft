//! The overview minimap: a small picture of the whole map in the canvas's
//! bottom-right corner, with the part in view outlined. A press or drag in
//! it centres the view on that point. It is a screen overlay, never part
//! of a scene, so exports never show it.

use std::sync::Arc;

use eframe::egui::epaint::{Mesh, RectShape, Shape, TessellationOptions, Tessellator};
use eframe::egui::{
    self, Color32, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};
use reasoncraft_core::{BoxKind, Document, Layout, Role as MapRole};

use super::paint::content_bounds;
use crate::doc_tab::DocTab;
use crate::i18n::t;
use crate::memo::Memo;
use crate::scene::rating::card_colour;
use crate::settings::MinimapMode;
use crate::theme::Tokens;

/// The minimap's size in screen px.
pub const SIZE: Vec2 = vec2(200.0, 140.0);
/// Its distance from the canvas's right and bottom edges.
pub const INSET: f32 = 12.0;
/// Its background: the panel colour at this opacity.
const BG_ALPHA: f32 = 0.92;
/// Room between its border and the map picture.
const PAD: f32 = 6.0;
const CORNER: f32 = 4.0;

/// One rect of the picture, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniRect {
    pub rect: Rect,
    pub colour: Color32,
    /// Boxes are filled; card frames are outlines.
    pub filled: bool,
}

/// What the cached picture was made for: the layout, by its number in
/// [`super::layout_cache::LayoutCache::runs`] (a new one for every change
/// of the document, the layout settings or the fonts), and the theme.
type PictureKey = (u64, bool);

/// What the cached mesh was made for besides the picture: the minimap's
/// place and egui's drawing settings, as shapes snap to screen pixels.
type MeshKey = (PictureKey, Rect, f32, TessellationOptions);

/// The minimap's picture: the rects to draw and what they span.
pub struct Picture {
    rects: Vec<MiniRect>,
    bounds: Rect,
}

/// The minimap's picture and the triangles it is drawn as, each kept until
/// its key changes: egui would work out thousands of rounded rects anew
/// every frame.
#[derive(Default)]
pub struct Cache {
    picture: Memo<PictureKey, Picture>,
    mesh: Memo<MeshKey, Arc<Mesh>>,
}

/// `rects` drawn through `map`, tessellated as egui would with `options` at
/// `pixels_per_point`.
fn mesh_of(
    rects: &[MiniRect],
    map: &Mapping,
    pixels_per_point: f32,
    options: TessellationOptions,
) -> Mesh {
    // Rects use neither the font texture nor its prepared discs.
    let mut tessellator = Tessellator::new(pixels_per_point, options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for r in rects {
        tessellator.tessellate_rect(&r.shape(map), &mut mesh);
    }
    mesh
}

impl MiniRect {
    fn shape(&self, map: &Mapping) -> RectShape {
        let rect = map.rect(self.rect);
        if self.filled {
            RectShape::filled(rect, 1.0, self.colour)
        } else {
            let line = Stroke::new(1.0, self.colour);
            RectShape::stroke(rect, 1.0, line, StrokeKind::Middle)
        }
    }
}

/// Card frames as outlines in their colour, then boxes filled in theirs:
/// premises their card's, others by kind.
pub fn picture(doc: &Document, layout: &Layout, tk: &Tokens) -> Vec<MiniRect> {
    let card = |id| {
        let role = layout
            .card_roles
            .get(&id)
            .copied()
            .unwrap_or(MapRole::Supports);
        card_colour(tk, role, layout.card_strength.get(&id).copied().flatten())
    };
    let mut out: Vec<MiniRect> = layout
        .cards
        .iter()
        .map(|(&id, &rect)| MiniRect {
            rect,
            colour: card(id),
            filled: false,
        })
        .collect();
    let premise_of: std::collections::HashMap<_, _> = doc
        .cards
        .values()
        .flat_map(|c| c.premises.iter().map(move |&p| (p, c.id)))
        .collect();
    out.extend(layout.boxes.iter().map(|(id, &rect)| {
        let colour = match (premise_of.get(id), doc.boxes.get(id).map(|n| &n.kind)) {
            (Some(&c), _) => card(c),
            (None, Some(BoxKind::Claim)) => tk.claim_border,
            (None, Some(BoxKind::Note)) => tk.note,
            (None, Some(BoxKind::Source { .. })) => tk.attachment_line,
            _ => tk.text_muted,
        };
        MiniRect {
            rect,
            colour,
            filled: true,
        }
    }));
    out
}

/// The minimap's screen rect in a canvas showing `viewport`.
pub fn panel_rect(viewport: Rect) -> Rect {
    Rect::from_min_size(viewport.max - SIZE - Vec2::splat(INSET), SIZE)
}

/// Whether the minimap shows in `mode`: Auto shows it only while the
/// content (`content`, world units) at `zoom` is wider or taller than
/// `viewport`, and the viewport is at least twice the minimap's size each
/// way (in a small window it would hide most of the map).
pub fn shown(mode: MinimapMode, content: Rect, zoom: f32, viewport: Rect) -> bool {
    match mode {
        MinimapMode::On => true,
        MinimapMode::Off => false,
        MinimapMode::Auto => {
            let size = content.size() * zoom;
            let overflows = size.x > viewport.width() || size.y > viewport.height();
            let room = 2.0 * (SIZE + Vec2::splat(INSET));
            let roomy = viewport.width() >= room.x && viewport.height() >= room.y;
            overflows && roomy
        }
    }
}

/// World `bounds` scaled to fit, centred, inside the minimap `panel`.
#[derive(Clone, Copy, Debug)]
pub struct Mapping {
    bounds: Rect,
    centre: Pos2,
    scale: f32,
}

impl Mapping {
    pub fn new(bounds: Rect, panel: Rect) -> Self {
        let room = panel.shrink(PAD).size();
        let size = bounds.size().max(Vec2::splat(1.0));
        Self {
            bounds,
            centre: panel.center(),
            scale: (room.x / size.x).min(room.y / size.y),
        }
    }

    pub fn to_panel(&self, world: Pos2) -> Pos2 {
        self.centre + (world - self.bounds.center()) * self.scale
    }

    pub fn to_world(&self, at: Pos2) -> Pos2 {
        self.bounds.center() + (at - self.centre) / self.scale
    }

    fn rect(&self, world: Rect) -> Rect {
        Rect::from_min_max(self.to_panel(world.min), self.to_panel(world.max))
    }
}

/// Draw the minimap over the canvas `viewport` when `mode` asks for it,
/// and centre the view on the point pressed or dragged over in it. It
/// hides while a box is being edited, so it never covers the editor.
pub(super) fn show(ui: &Ui, tab: &mut DocTab, layout: &Layout, tk: &Tokens, mode: MinimapMode) {
    let viewport = ui.max_rect();
    if tab.editing().is_some() {
        return;
    }
    if !shown(mode, content_bounds(layout), tab.camera.zoom, viewport) {
        return;
    }
    let key = (tab.layout_cache.runs(), tk.dark);
    let picture = tab.minimap.picture.get(key, || Picture {
        rects: picture(&tab.doc, layout, tk),
        bounds: content_bounds(layout),
    });
    let panel = panel_rect(viewport);
    let map = Mapping::new(picture.bounds, panel);
    let ppp = ui.ctx().pixels_per_point();
    let options = ui.ctx().tessellation_options(|o| *o);
    let mesh = tab.minimap.mesh.get((key, panel, ppp, options), || {
        Arc::new(mesh_of(&picture.rects, &map, ppp, options))
    });

    // A picture for the mouse, so Tab skips it: the keyboard moves the
    // view with the selection (the arrow keys bring it into view), the
    // zoom keys and Fit (Ctrl+1) / Fit selection (Ctrl+Shift+1).
    let response = ui.interact(
        panel,
        ui.scope_id().with("minimap"),
        Sense::CLICK | Sense::DRAG,
    );
    let label = t("minimap.name");
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
    let painter = ui.painter_at(panel);
    painter.rect(
        panel,
        CORNER,
        tk.panel.gamma_multiply(BG_ALPHA),
        Stroke::new(1.0, tk.attachment_line),
        StrokeKind::Inside,
    );
    painter.add(Shape::Mesh(Arc::clone(mesh)));
    let cam = tab.camera;
    let view = Rect::from_min_max(
        cam.screen_to_world(viewport.min),
        cam.screen_to_world(viewport.max),
    );
    painter.rect_stroke(
        map.rect(view),
        1.0,
        Stroke::new(1.5, tk.accent),
        StrokeKind::Middle,
    );

    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        let before = tab.camera.offset;
        centre_on(tab, map.to_world(at), viewport);
        // The map was painted with the old view this frame.
        if tab.camera.offset != before {
            ui.ctx().request_repaint();
        }
    }
    response.on_hover_cursor(egui::CursorIcon::Crosshair);
}

/// Pan so world point `world` sits at the centre of `viewport`.
fn centre_on(tab: &mut DocTab, world: Pos2, viewport: Rect) {
    tab.camera.offset = viewport.center().to_vec2() - world.to_vec2() * tab.camera.zoom;
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn viewport() -> Rect {
        Rect::from_min_size(pos2(240.0, 120.0), vec2(900.0, 600.0))
    }

    #[test]
    fn minimap_auto_hidden_when_map_fits() {
        let content = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 500.0));
        assert!(!shown(MinimapMode::Auto, content, 1.0, viewport()));
        assert!(shown(MinimapMode::On, content, 1.0, viewport()));
        // Zoomed in far enough, the same map no longer fits.
        assert!(shown(MinimapMode::Auto, content, 1.5, viewport()));
        assert!(!shown(MinimapMode::Off, content, 4.0, viewport()));
    }

    #[test]
    fn auto_minimap_stays_out_of_a_small_map() {
        let content = Rect::from_min_size(pos2(0.0, 0.0), vec2(3000.0, 2000.0));
        let small = Rect::from_min_size(pos2(240.0, 120.0), vec2(300.0, 320.0));
        assert!(!shown(MinimapMode::Auto, content, 1.0, small));
        assert!(shown(MinimapMode::On, content, 1.0, small), "asked for");
        assert!(shown(MinimapMode::Auto, content, 1.0, viewport()));
    }

    /// The kept mesh is what egui makes of the rects painted one by one,
    /// also where shapes snap to finer pixels.
    #[test]
    fn mesh_is_what_egui_draws() {
        use reasoncraft_core::fixtures::{FixedMeasure, sample_iot_like};
        let doc = sample_iot_like(300);
        let layout = reasoncraft_core::layout(&doc, &FixedMeasure, &Default::default());
        let rects = picture(&doc, &layout, &Tokens::dark());
        for ppp in [1.0, 1.25, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let panel = Rect::from_min_size(pos2(33.3, 20.7), SIZE);
            let map = Mapping::new(content_bounds(&layout), panel);
            let draw = |ui: &mut Ui| {
                let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(panel);
                for r in &rects {
                    let rect = map.rect(r.rect);
                    if r.filled {
                        painter.rect_filled(rect, 1.0, r.colour);
                    } else {
                        let line = Stroke::new(1.0, r.colour);
                        painter.rect_stroke(rect, 1.0, line, StrokeKind::Middle);
                    }
                }
            };
            // The scale is taken over in the second frame.
            ctx.run_ui(Default::default(), draw).textures_delta.clear();
            let mut out = ctx.run_ui(Default::default(), draw);
            out.textures_delta.clear();
            assert_eq!(out.pixels_per_point, ppp);
            let drawn = ctx.tessellate(out.shapes, ppp);
            let [one] = &drawn[..] else {
                panic!("{} meshes", drawn.len());
            };
            let egui::epaint::Primitive::Mesh(drawn) = &one.primitive else {
                panic!("not a mesh");
            };
            let options = ctx.tessellation_options(|o| *o);
            assert_eq!(*drawn, mesh_of(&rects, &map, ppp, options), "{ppp}");
        }
    }

    #[test]
    fn panel_sits_in_the_bottom_right_corner() {
        let p = panel_rect(viewport());
        assert_eq!(p.size(), SIZE);
        assert_eq!(p.max, viewport().max - Vec2::splat(INSET));
    }

    #[test]
    fn mapping_round_trips_and_fits_the_panel() {
        let bounds = Rect::from_min_size(pos2(-300.0, 50.0), vec2(4000.0, 900.0));
        let panel = panel_rect(viewport());
        let m = Mapping::new(bounds, panel);
        assert!(panel.shrink(PAD - 0.01).contains_rect(m.rect(bounds)));
        assert!((m.to_panel(bounds.center()) - panel.center()).length() < 1e-3);
        let p = pos2(1234.0, 345.0);
        assert!((m.to_world(m.to_panel(p)) - p).length() < 1e-2);
    }
}
