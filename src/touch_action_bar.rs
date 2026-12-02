//! A floating, scrollable touch action bar over the editor's 3D view.
//!
//! Almost every editor action (undo, redo, copy, paste, duplicate, delete,
//! group, tool switching, focus ...) was reachable only through a keyboard
//! shortcut or a deep menu, which a phone does not have. This bar puts the
//! same actions (`Editor::run_action`, the one the shortcuts call) under a
//! thumb: 44 pt targets, a horizontal strip that scrolls when the screen is
//! narrow, and a handle that folds it away.
//!
//! It is an `egui::Area` on the foreground layer, so the touch layer and the
//! viewport already treat it as an overlay (`layer_id_at` in
//! `viewport_ui`) and a finger on it never reaches the camera or a part.
//! Its rect is also published through `mobile_window_rects` and
//! `Zones::ui`, as the other floating widgets do.
//!
//! Cost: nothing while hidden; about a dozen allocated rects and text
//! galleys when shown (the glyphs are cached by egui's font atlas).

use egui::{Align2, Color32, CornerRadius, FontId, Id, Order, Pos2, Rect, Sense, Stroke, Vec2};
use rustudio_engine::theme;

use crate::app::{Editor, Tool};

/// Width and height of one button's hit target (points). 44 is the
/// accessibility minimum Android and iOS both recommend for a finger.
const BTN_W: f32 = 46.0;
const BTN_H: f32 = 44.0;
const MARGIN: f32 = 8.0;
const GAP: f32 = 2.0;
/// The fold handle's width.
const HANDLE_W: f32 = 30.0;

/// One entry of the bar.
struct Item {
    icon: &'static str,
    label: &'static str,
    action: &'static str,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A tool; lit while it is the active one.
    Tool(Tool),
    /// Needs a selection.
    NeedsSelection,
    /// Needs something to undo.
    Undo,
    /// Needs something to redo.
    Redo,
    /// Needs something copied.
    Paste,
    /// Always available.
    Always,
}

const ITEMS: &[Item] = &[
    Item { icon: "pointer", label: "Select", action: "tool_select", kind: Kind::Tool(Tool::Select) },
    Item { icon: "arrows-move", label: "Move", action: "tool_move", kind: Kind::Tool(Tool::Move) },
    Item { icon: "arrows-maximize", label: "Scale", action: "tool_scale", kind: Kind::Tool(Tool::Scale) },
    Item { icon: "rotate-clockwise", label: "Rotate", action: "tool_rotate", kind: Kind::Tool(Tool::Rotate) },
    Item { icon: "arrow-back-up", label: "Undo", action: "undo", kind: Kind::Undo },
    Item { icon: "arrow-forward-up", label: "Redo", action: "redo", kind: Kind::Redo },
    Item { icon: "scissors", label: "Cut", action: "cut", kind: Kind::NeedsSelection },
    Item { icon: "copy", label: "Copy", action: "copy", kind: Kind::NeedsSelection },
    Item { icon: "clipboard", label: "Paste", action: "paste", kind: Kind::Paste },
    Item { icon: "copy-plus", label: "Duplicate", action: "duplicate", kind: Kind::NeedsSelection },
    Item { icon: "trash", label: "Delete", action: "delete", kind: Kind::NeedsSelection },
    Item { icon: "box-multiple", label: "Group", action: "group", kind: Kind::NeedsSelection },
    Item { icon: "layers-subtract", label: "Ungroup", action: "ungroup", kind: Kind::NeedsSelection },
    Item { icon: "focus-centered", label: "Focus", action: "focus", kind: Kind::NeedsSelection },
    Item { icon: "device-floppy", label: "Save", action: "save", kind: Kind::Always },
];

/// Whether this build should show the bar: always on Android, and on a
/// desktop only when touch-style floating windows are switched on.
pub fn wanted() -> bool {
    cfg!(target_os = "android") || rustudio_core::rustudio_settings::mobile_floating_windows()
}

impl Editor {
    /// Draws the bar along the bottom of `viewport`, to the right of
    /// `avoid` (the edit joystick's rect) so the two never overlap.
    pub(crate) fn draw_touch_action_bar(&mut self, ui: &mut egui::Ui, viewport: Rect, avoid: Option<Rect>) {
        if !wanted() || self.game.is_playing() || self.clean_view {
            return;
        }
        let ctx = ui.ctx().clone();
        // A dialog, a popup or a text field being edited owns the screen.
        if rustudio_engine::touch_input::is_modal_open() || egui::Popup::is_any_open(&ctx) {
            return;
        }
        let fold_id = Id::new("touch_action_bar_folded");
        let folded = ctx.data_mut(|d| *d.get_persisted_mut_or_default::<bool>(fold_id));

        let left = avoid.map_or(viewport.left(), |r| r.right() + MARGIN).max(viewport.left()) + MARGIN;
        let right = viewport.right() - MARGIN;
        let avail_w = (right - left).max(HANDLE_W + BTN_W);
        let content_w = ITEMS.len() as f32 * (BTN_W + GAP);
        let bar_w = if folded { HANDLE_W + 8.0 } else { (HANDLE_W + 8.0 + content_w).min(avail_w) };
        let bar_h = BTN_H + 8.0;
        // Right-aligned so the thumb that holds the phone reaches it.
        let pos = Pos2::new(
            (right - bar_w).max(viewport.left() + MARGIN),
            (viewport.bottom() - bar_h - MARGIN).max(viewport.top() + MARGIN),
        );

        let has_sel = !self.game.doc.selection.is_empty();
        let can_undo = self.game.doc.can_undo().is_some();
        let can_redo = self.game.doc.can_redo().is_some();
        let can_paste = self.clipboard.is_some();
        let current_tool = self.tool;

        let mut fire: Option<&'static str> = None;
        let mut toggle = false;

        let area = egui::Area::new(Id::new("touch_action_bar"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 26, 32, 236))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(56, 62, 74)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(4, 4))
                    .show(ui, |ui| {
                        ui.set_max_width(bar_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(GAP, 0.0);
                            // Fold handle.
                            let (hr, hresp) = ui.allocate_exact_size(Vec2::new(HANDLE_W, BTN_H), Sense::click());
                            if hresp.is_pointer_button_down_on() {
                                ui.painter().rect_filled(hr, 8.0, theme::HOVER_BG);
                            }
                            rustudio_engine::ti::paint(
                                ui.painter(),
                                hr.shrink2(Vec2::new(4.0, 8.0)),
                                if folded { "chevron-left" } else { "chevron-right" },
                                Color32::from_rgb(190, 196, 210),
                            );
                            if hresp.clicked() {
                                toggle = true;
                            }
                            if folded {
                                return;
                            }
                            egui::ScrollArea::horizontal()
                                .id_salt("touch_action_bar_scroll")
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .max_width(bar_w - HANDLE_W - 8.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(GAP, 0.0);
                                        for (i, it) in ITEMS.iter().enumerate() {
                                            // A thin divider between the tools, the history and the edits.
                                            if i == 4 || i == 6 {
                                                let (dr, _) = ui.allocate_exact_size(Vec2::new(6.0, BTN_H), Sense::hover());
                                                ui.painter().line_segment(
                                                    [dr.center_top() + Vec2::new(0.0, 8.0), dr.center_bottom() - Vec2::new(0.0, 8.0)],
                                                    Stroke::new(1.0, Color32::from_rgb(64, 70, 84)),
                                                );
                                            }
                                            let (enabled, lit) = match it.kind {
                                                Kind::Tool(t) => (true, current_tool == t),
                                                Kind::NeedsSelection => (has_sel, false),
                                                Kind::Undo => (can_undo, false),
                                                Kind::Redo => (can_redo, false),
                                                Kind::Paste => (can_paste, false),
                                                Kind::Always => (true, false),
                                            };
                                            if touch_button(ui, it, enabled, lit) {
                                                fire = Some(it.action);
                                            }
                                        }
                                    });
                                });
                        });
                    });
            });

        // The strip's rect is an overlay: no finger on it moves the camera.
        let rect = area.response.rect;
        self.mobile_window_rects.push(rect);
        if !self.game.touch.zones.ui.contains(&rect) {
            self.game.touch.zones.ui.push(rect);
        }

        if toggle {
            ctx.data_mut(|d| d.insert_persisted(fold_id, !folded));
            ctx.request_repaint();
        }
        if let Some(a) = fire {
            self.run_action(a);
            ctx.request_repaint();
        }

        // While a part is being dragged, the R (turn) and T (tilt) keys have
        // buttons too: a second finger taps them. They sit just above the bar.
        if self.part_drag.is_some() {
            let mut turn: Option<bool> = None;
            let assist_pos = Pos2::new(pos.x + bar_w - 2.0 * (BTN_W + GAP) - 12.0, (pos.y - bar_h - 4.0).max(viewport.top() + MARGIN));
            let assist = egui::Area::new(Id::new("touch_drag_assist"))
                .order(Order::Foreground)
                .fixed_pos(assist_pos)
                .show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 26, 32, 236))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(56, 62, 74)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(4, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(GAP, 0.0);
                                let rot = Item { icon: "rotate-clockwise", label: "Turn", action: "", kind: Kind::Always };
                                let tilt = Item { icon: "rotate-3d", label: "Tilt", action: "", kind: Kind::Always };
                                if touch_button(ui, &rot, true, false) {
                                    turn = Some(false);
                                }
                                if touch_button(ui, &tilt, true, false) {
                                    turn = Some(true);
                                }
                            });
                        });
                });
            let ar = assist.response.rect;
            self.mobile_window_rects.push(ar);
            if !self.game.touch.zones.ui.contains(&ar) {
                self.game.touch.zones.ui.push(ar);
            }
            if let Some(tilt) = turn {
                self.rotate_part_drag(tilt);
                ctx.request_repaint();
            }
        }
    }
}

/// One 46 x 44 button: the icon over a small label. Returns true on a tap.
fn touch_button(ui: &mut egui::Ui, it: &Item, enabled: bool, lit: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(BTN_W, BTN_H), sense);
    if !ui.is_rect_visible(r) {
        // Scrolled out of the strip: no painting, but a tap cannot land here anyway.
        return false;
    }
    let p = ui.painter();
    if lit {
        p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(45, 110, 215, 200));
    } else if enabled && resp.is_pointer_button_down_on() {
        p.rect_filled(r, 8.0, theme::HOVER_BG);
    }
    let base = if lit { Color32::WHITE } else { Color32::from_rgb(225, 229, 241) };
    let col = if enabled { base } else { base.gamma_multiply(0.32) };
    let icon_r = Rect::from_min_size(r.min + Vec2::new(0.0, 3.0), Vec2::new(r.width(), 26.0));
    rustudio_engine::ti::paint(p, icon_r, it.icon, col);
    p.text(
        Pos2::new(r.center().x, r.bottom() - 6.0),
        Align2::CENTER_CENTER,
        it.label,
        FontId::proportional(9.5),
        col.gamma_multiply(0.85),
    );
    enabled && resp.clicked()
}
