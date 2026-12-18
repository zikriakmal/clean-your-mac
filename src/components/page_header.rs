//! Page title row: icon badge, title and description on the left, actions on the right.

use super::badge::icon_badge;
use crate::theme;
use eframe::egui::{self, RichText};

/// Draws the header. `actions` is laid out right-to-left, so add the main action first.
/// Returns whatever `actions` returns (usually which button was clicked).
pub fn page_header<R>(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    description: &str,
    actions: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let result = ui
        .horizontal(|ui| {
            icon_badge(ui, icon, 52.0, theme::ACCENT);
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let result = actions(ui);
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(title).size(24.0).strong().color(theme::TEXT));
                    ui.label(RichText::new(description).color(theme::MUTED));
                });
                result
            })
            .inner
        })
        .inner;
    ui.add_space(20.0);
    result
}
