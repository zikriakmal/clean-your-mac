//! Scan / Cancel button, scan options and the status line.

use crate::components::{Button, card, progress::progress_bar};
use crate::scan::ProgressSnapshot;
use crate::theme;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;

pub enum ScanClick {
    Start,
    Cancel,
}

/// Scan, or Cancel while a scan runs.
pub fn scan_button(ui: &mut egui::Ui, scanning: bool) -> Option<ScanClick> {
    if scanning {
        Button::secondary("Cancel")
            .icon(icon::X)
            .large()
            .show(ui)
            .then_some(ScanClick::Cancel)
    } else {
        Button::primary("Scan")
            .icon(icon::MAGNIFYING_GLASS)
            .large()
            .show(ui)
            .then_some(ScanClick::Start)
    }
}

/// Folder input with Browse on one row, and the age input on a second row when `days` is given.
pub fn folder_options(ui: &mut egui::Ui, folder: &mut String, days: Option<&mut u64>, busy: bool) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::FOLDER).color(theme::ACCENT));
                ui.label("Folder");
                // The field takes whatever Browse leaves, so the row never wraps.
                let field_width = (ui.available_width() - 130.0).max(120.0);
                ui.add(egui::TextEdit::singleline(folder).desired_width(field_width));
                if Button::secondary("Browse…")
                    .icon(icon::FOLDER_OPEN)
                    .show(ui)
                {
                    // Blocks until the native macOS picker closes; fine for a modal dialog.
                    let picked = rfd::FileDialog::new()
                        .set_title("Choose a folder to scan")
                        .set_directory(&*folder)
                        .pick_folder();
                    if let Some(path) = picked {
                        *folder = path.display().to_string();
                    }
                }
            });
            if let Some(days) = days {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon::CALENDAR_BLANK).color(theme::ACCENT));
                    ui.label("Not used for");
                    ui.add(egui::DragValue::new(days).range(1..=3650).suffix(" days"));
                });
            }
        });
    });
    ui.add_space(14.0);
}

/// Progress bar while scanning, otherwise the last status message.
pub fn status(ui: &mut egui::Ui, progress: Option<ProgressSnapshot>, status: &str) {
    match progress {
        Some(p) if p.total > 0 => {
            let label = format!(
                "{}…  {:.0}%  ({} of {})",
                p.step,
                p.fraction() * 100.0,
                p.done,
                p.total
            );
            progress_bar(ui, Some(p.fraction()), &label);
        }
        Some(p) => progress_bar(ui, None, &format!("{}…", p.step)),
        None => {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::INFO).color(theme::MUTED));
                ui.add(egui::Label::new(RichText::new(status).color(theme::MUTED)).truncate());
            });
        }
    }
    ui.add_space(14.0);
}
