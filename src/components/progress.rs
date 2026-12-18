//! Labelled progress bar.

use crate::theme;
use eframe::egui::{self, RichText};

/// Full-width bar. With no known total (`fraction` = None) it shows an animated "working" bar.
pub fn progress_bar(ui: &mut egui::Ui, fraction: Option<f32>, label: &str) {
    ui.add(
        egui::ProgressBar::new(fraction.unwrap_or(0.0))
            .text(RichText::new(label).color(theme::TEXT))
            .fill(theme::ACCENT_DEEP)
            .desired_height(22.0)
            .corner_radius(8)
            .animate(fraction.is_none()),
    );
}
