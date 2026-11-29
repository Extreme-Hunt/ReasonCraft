//! File, history and clipboard icons.

use std::f32::consts::PI;

use eframe::egui::Color32;

use super::Icon;
use super::pen::Pen;
use crate::theme::Tokens;

/// Draw a file or clipboard `icon` with `pen` in colour `fg`.
pub(super) fn paint(pen: &Pen, icon: Icon, fg: Color32, t: &Tokens) {
    let muted = |c: Color32| if fg == t.text_muted { fg } else { c };
    match icon {
        Icon::New => {
            pen.line(&[
                (0.62, 0.1),
                (0.2, 0.1),
                (0.2, 0.9),
                (0.8, 0.9),
                (0.8, 0.28),
                (0.62, 0.1),
                (0.62, 0.28),
                (0.8, 0.28),
            ]);
            pen.line_c(&[(0.5, 0.45), (0.5, 0.75)], muted(t.accent));
            pen.line_c(&[(0.35, 0.6), (0.65, 0.6)], muted(t.accent));
        }
        Icon::Open => {
            pen.line(&[
                (0.08, 0.82),
                (0.08, 0.2),
                (0.38, 0.2),
                (0.46, 0.3),
                (0.82, 0.3),
                (0.82, 0.42),
            ]);
            pen.line(&[
                (0.08, 0.82),
                (0.22, 0.42),
                (0.95, 0.42),
                (0.8, 0.82),
                (0.08, 0.82),
            ]);
        }
        Icon::Save | Icon::SaveAs => {
            pen.line(&[
                (0.12, 0.12),
                (0.72, 0.12),
                (0.88, 0.28),
                (0.88, 0.88),
                (0.12, 0.88),
                (0.12, 0.12),
            ]);
            pen.rect(0.3, 0.12, 0.64, 0.36, fg);
            pen.rect(0.28, 0.58, 0.72, 0.88, fg);
            if icon == Icon::SaveAs {
                pen.line_c(&[(0.55, 0.98), (0.98, 0.55)], muted(t.accent));
            }
        }
        Icon::Undo | Icon::Redo => {
            let flip = |x: f32| if icon == Icon::Undo { x } else { 1.0 - x };
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = -PI / 2.0 + PI * i as f32 / 16.0;
                    (flip(0.5 + 0.3 * a.cos()), 0.55 + 0.25 * a.sin())
                })
                .collect();
            pen.line(&pts);
            pen.line(&[(flip(0.5), 0.8), (flip(0.3), 0.8)]);
            pen.line(&[(flip(0.38), 0.16), (flip(0.24), 0.3), (flip(0.38), 0.44)]);
            pen.line(&[(flip(0.24), 0.3), (flip(0.5), 0.3)]);
        }
        Icon::Paste => {
            pen.rect(0.18, 0.18, 0.82, 0.92, fg);
            pen.fill(0.36, 0.1, 0.64, 0.26, fg);
            pen.line(&[(0.32, 0.5), (0.68, 0.5)]);
            pen.line(&[(0.32, 0.68), (0.6, 0.68)]);
        }
        Icon::Cut => {
            pen.circle(0.3, 0.75, 0.13);
            pen.circle(0.7, 0.75, 0.13);
            pen.line(&[(0.38, 0.64), (0.75, 0.1)]);
            pen.line(&[(0.62, 0.64), (0.25, 0.1)]);
        }
        Icon::Copy => {
            pen.rect(0.12, 0.12, 0.62, 0.68, fg);
            pen.rect(0.38, 0.34, 0.88, 0.9, fg);
        }
        _ => {}
    }
}
