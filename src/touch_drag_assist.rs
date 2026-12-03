//! Turn / Tilt buttons for dragging a part with a finger.
//!
//! While a part is being dragged, the R (turn 90°) and T (tilt 90°) keys
//! rotate it. A phone has no keys, so a second finger taps these two buttons
//! instead. They exist only during a drag, sit in a small pill at the bottom
//! right of the view (so no permanent bar takes screen space), and are an
//! `egui::Area` on the foreground layer: the touch layer already treats that
//! as an overlay, and its rect is published in `mobile_window_rects` and
//! `Zones::ui` like the other floating widgets.
//!
//! Every other editor action (undo, copy, paste, delete, group, local/world,
//! multi-select ...) lives in the Studio ribbon (src/studio_ribbon.rs).

use egui::{Align2, Color32, CornerRadius, FontId, Id, Order, Pos2, Sense, Stroke, Vec2};
use rustudio_engine::theme;

use crate::app::Editor;

const BTN_W: f32 = 52.0;
const BTN_H: f32 = 48.0;
const MARGIN: f32 = 10.0;

/// Whether this build should show touch helpers: always on Android, and on a
/// desktop only when touch-style floating windows are switched on.
pub fn wanted() -> bool {
    cfg!(target_os = "android") || rustudio_core::rustudio_settings::mobile_floating_windows()
}

impl Editor {
    /// Draws the Turn / Tilt pill at the bottom right of `viewport` while a
    /// part is being dragged.
    pub(crate) fn draw_touch_drag_assist(&mut self, ui: &mut egui::Ui, viewport: egui::Rect) {
        if !wanted() || self.part_drag.is_none() || self.clean_view {
            return;
        }
        let ctx = ui.ctx().clone();
        let pos = Pos2::new(
            viewport.right() - MARGIN - 2.0 * BTN_W - 12.0,
            viewport.bottom() - MARGIN - BTN_H - 8.0,
        );
        let mut turn: Option<bool> = None;
        let area = egui::Area::new(Id::new("touch_drag_assist"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 26, 32, 236))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(56, 62, 74)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(4, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            if assist_button(ui, "rotate-clockwise", "Turn") {
                                turn = Some(false);
                            }
                            if assist_button(ui, "rotate-3d", "Tilt") {
                                turn = Some(true);
                            }
                        });
                    });
            });
        let rect = area.response.rect;
        self.mobile_window_rects.push(rect);
        if !self.game.touch.zones.ui.contains(&rect) {
            self.game.touch.zones.ui.push(rect);
        }
        if let Some(tilt) = turn {
            self.rotate_part_drag(tilt);
            ctx.request_repaint();
        }
    }
}

/// One 52 x 48 button: the icon over a small label. True on a tap.
fn assist_button(ui: &mut egui::Ui, icon: &str, label: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(BTN_W, BTN_H), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(r, 8.0, theme::HOVER_BG);
    }
    let col = Color32::from_rgb(225, 229, 241);
    let icon_r = egui::Rect::from_min_size(r.min + Vec2::new(0.0, 4.0), Vec2::new(r.width(), 26.0));
    rustudio_engine::ti::paint(p, icon_r, icon, col);
    p.text(
        Pos2::new(r.center().x, r.bottom() - 7.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.0),
        col.gamma_multiply(0.85),
    );
    resp.clicked()
}
