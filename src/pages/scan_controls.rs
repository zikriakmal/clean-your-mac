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

/// Scan, or Cancel while a scan runs. Greyed out unless `enabled`.
pub fn scan_button(ui: &mut egui::Ui, scanning: bool, enabled: bool) -> Option<ScanClick> {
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
            .enabled(enabled)
            .show(ui)
            .then_some(ScanClick::Start)
    }
}

/// A second-row setting under the folder input.
pub enum Setting<'a> {
    DaysUnused(&'a mut u64),
    MinSizeMb(&'a mut u64),
}

/// Folder input with Browse on one row, and an optional setting on a second row.
pub fn folder_options(
    ui: &mut egui::Ui,
    folder: &mut String,
    setting: Option<Setting>,
    busy: bool,
) {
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
            if let Some(setting) = setting {
                ui.add_space(6.0);
                ui.horizontal(|ui| match setting {
                    Setting::DaysUnused(days) => {
                        ui.label(RichText::new(icon::CALENDAR_BLANK).color(theme::ACCENT));
                        ui.label("Not used for");
                        ui.add(egui::DragValue::new(days).range(1..=3650).suffix(" days"))
                    }
                    Setting::MinSizeMb(mb) => {
                        ui.label(RichText::new(icon::FILE_ARROW_UP).color(theme::ACCENT));
                        ui.label("At least");
                        ui.add(egui::DragValue::new(mb).range(1..=1_000_000).suffix(" MB"))
                    }
                });
            }
        });
    });
    ui.add_space(14.0);
}

pub enum AccessClick {
    OpenSettings,
    Reopen,
}

/// Shown while the app lacks Full Disk Access.
pub fn full_disk_access_banner(ui: &mut egui::Ui) -> Option<AccessClick> {
    let mut clicked = None;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon::LOCK_KEY).size(18.0).color(theme::WARN));
            ui.vertical(|ui| {
                // Leave room for the buttons, so the text wraps instead of running under them.
                ui.set_max_width((ui.available_width() - 300.0).max(160.0));
                ui.label(
                    RichText::new("Full Disk Access is off")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(
                        "macOS hides some folders, so scans skip them and sizes may be low. \
                         Turn on Clean Your Mac in Settings, then reopen the app. Already on? \
                         Remove it from the list and add it again.",
                    )
                    .small()
                    .color(theme::MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Button::secondary("Open Settings").icon(icon::GEAR).show(ui) {
                    clicked = Some(AccessClick::OpenSettings);
                }
                if Button::secondary("Reopen app")
                    .icon(icon::ARROW_CLOCKWISE)
                    .show(ui)
                {
                    clicked = Some(AccessClick::Reopen);
                }
            });
        });
    });
    ui.add_space(12.0);
    clicked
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
