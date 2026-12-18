//! Small animation and painting helpers.

use eframe::egui::{self, Color32, Rect};

const ENTRANCE_SECS: f64 = 0.4;
const HOVER_SECS: f32 = 0.15;

/// 0→1 that fades in while `response` is hovered and back out when it isn't.
pub fn hover_fade(ui: &egui::Ui, response: &egui::Response) -> f32 {
    ui.ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), HOVER_SECS)
}

/// Eased 0→1 progress of an entrance animation that began at `since` (egui time, seconds).
/// Keeps repainting until it reaches 1, then costs nothing.
pub fn entrance(ctx: &egui::Context, since: f64) -> f32 {
    let t = ((ctx.input(|i| i.time) - since) / ENTRANCE_SECS) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t.clamp(0.0, 1.0))
}

/// Fills `rect` with a top-to-bottom gradient.
pub fn vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}
