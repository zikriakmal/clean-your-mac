//! Scan options and the Scan button.

use super::card;
use crate::scan::ProgressSnapshot;
use crate::theme;
use eframe::egui::{self, RichText};

/// Folder input with Browse, plus the age input when `days` is given. Wraps on narrow windows.
pub fn folder_options(ui: &mut egui::Ui, folder: &mut String, days: Option<&mut u64>, busy: bool) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Folder");
                let field_width = (ui.available_width() - 110.0).clamp(160.0, 360.0);
                ui.add(egui::TextEdit::singleline(folder).desired_width(field_width));
                if ui.button("📂 Browse…").clicked() {
                    // Blocks until the native macOS picker closes; fine for a modal dialog.
                    let picked = rfd::FileDialog::new()
                        .set_title("Choose a folder to scan")
                        .set_directory(&*folder)
                        .pick_folder();
                    if let Some(path) = picked {
                        *folder = path.display().to_string();
                    }
                }
                if let Some(days) = days {
                    ui.add_space(12.0);
                    ui.label("Not used for");
                    ui.add(egui::DragValue::new(days).range(1..=3650).suffix(" days"));
                }
            });
        });
    });
    ui.add_space(12.0);
}

/// Scan button, status line and, while scanning, a progress bar. Returns true when Scan is clicked.
pub fn scan_bar(ui: &mut egui::Ui, progress: Option<ProgressSnapshot>, status: &str) -> bool {
    let busy = progress.is_some();
    let clicked = ui
        .horizontal(|ui| {
            let button = egui::Button::new(
                RichText::new("🔍  Scan")
                    .size(15.0)
                    .strong()
                    .color(theme::ON_ACCENT),
            )
            .fill(theme::ACCENT)
            .min_size(egui::vec2(120.0, 36.0));
            let clicked = ui.add_enabled(!busy, button).clicked();
            ui.add(egui::Label::new(RichText::new(status).weak()).truncate());
            clicked
        })
        .inner;

    if let Some(progress) = progress {
        ui.add_space(4.0);
        let text = if progress.total == 0 {
            format!("{}…", progress.step)
        } else {
            format!(
                "{}…  {:.0}%  ({} of {})",
                progress.step,
                progress.fraction() * 100.0,
                progress.done,
                progress.total
            )
        };
        ui.add(
            egui::ProgressBar::new(progress.fraction())
                .text(RichText::new(text).color(theme::TEXT))
                .fill(theme::ACCENT_DEEP)
                .desired_height(20.0)
                .corner_radius(6)
                .animate(progress.total == 0),
        );
    }
    ui.add_space(16.0);
    clicked
}
