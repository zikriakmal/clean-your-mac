//! Tinted rounded square holding an icon, used by page headers and empty states.

use eframe::egui::{self, Color32};

pub fn icon_badge(ui: &mut egui::Ui, icon: &str, side: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, side * 0.28, color.gamma_multiply(0.16));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(side * 0.5),
        color,
    );
}
