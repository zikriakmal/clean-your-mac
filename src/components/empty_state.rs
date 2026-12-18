//! Centered placeholder for a page with nothing to show.

use super::badge::icon_badge;
use crate::theme;
use eframe::egui::{self, RichText};

pub fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, hint: &str) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        icon_badge(ui, icon, 72.0, theme::ACCENT);
        ui.add_space(12.0);
        ui.label(RichText::new(title).size(17.0).strong().color(theme::TEXT));
        ui.label(RichText::new(hint).color(theme::MUTED));
    });
}
