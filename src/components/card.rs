//! Cards: the boxed surface every section sits on, and stat cards with one big number.

use crate::format::format_size;
use crate::theme;
use eframe::egui::{self, Color32, Frame, RichText, Stroke};

/// Rounded panel with a hairline border. Use like any egui `Frame`: `card().show(ui, |ui| ...)`.
pub fn card() -> Frame {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(14)
        .inner_margin(16)
}

/// What a stat card shows; numbers count up as the card appears and glide when they change.
pub enum StatValue {
    Count(usize),
    Bytes(u64),
}

/// A row of stat cards sharing the width equally; two per row when space is tight.
/// `appear` (0→1) scales the numbers for the count-up effect.
pub fn stat_row(ui: &mut egui::Ui, appear: f32, stats: &[(&str, StatValue, Color32)]) {
    let per_row = if ui.available_width() < 560.0 {
        2
    } else {
        stats.len()
    };
    for chunk in stats.chunks(per_row) {
        ui.columns(per_row, |cols| {
            for (col, (label, value, color)) in cols.iter_mut().zip(chunk) {
                stat_card(col, appear, label, value, *color);
            }
        });
    }
}

fn stat_card(ui: &mut egui::Ui, appear: f32, label: &str, value: &StatValue, color: Color32) {
    let target = match value {
        StatValue::Count(n) => *n as f32,
        StatValue::Bytes(b) => *b as f32,
    };
    let id = egui::Id::unique(("stat", label));
    let shown = ui.ctx().animate_value_with_time(id, target, 0.3) * appear;
    let text = match value {
        StatValue::Count(_) => format!("{}", shown.round() as u64),
        StatValue::Bytes(_) => format_size(shown as u64),
    };
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            // Small colored dot ties the label to the number's color.
            let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, color);
            ui.label(
                RichText::new(label.to_uppercase())
                    .small()
                    .strong()
                    .color(theme::MUTED),
            );
        });
        ui.label(RichText::new(text).size(24.0).strong().color(color));
    });
}
