//! Disk Overview page: usage bar, stat cards and folder sizes.

use super::finder_menu;
use crate::components::{Button, StatValue, card, stat_row};
use crate::format::format_size;
use crate::scan::Item;
use crate::system::DiskSpace;
use crate::theme;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;

/// Header action. Red outline because it only opens a confirmation.
pub fn empty_trash_button(ui: &mut egui::Ui, busy: bool) -> bool {
    Button::danger_outline("Empty Trash")
        .icon(icon::TRASH)
        .large()
        .enabled(!busy)
        .show(ui)
}

/// Big usage bar plus Total / Used / Free / Moved to Trash cards.
/// `appear` (0→1) fills the bar and counts the numbers up.
pub fn overview(ui: &mut egui::Ui, disk: Option<DiskSpace>, trashed: u64, appear: f32) {
    let Some(disk) = disk else {
        ui.label(RichText::new("Could not read disk usage.").color(theme::DANGER));
        return;
    };
    let fraction = disk.fraction_used();
    let color = theme::usage_color(fraction);
    let shown = fraction * appear;

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:.0}%", shown * 100.0))
                    .size(30.0)
                    .strong()
                    .color(color),
            );
            ui.label(RichText::new("used").size(16.0).color(theme::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} free", format_size(disk.available)))
                        .size(16.0)
                        .color(theme::MUTED),
                );
            });
        });
        ui.add(
            egui::ProgressBar::new(shown)
                .fill(color)
                .desired_height(14.0)
                .corner_radius(7),
        );
    });
    ui.add_space(12.0);

    stat_row(
        ui,
        appear,
        &[
            ("TOTAL", StatValue::Bytes(disk.total), theme::TEXT),
            ("USED", StatValue::Bytes(disk.used()), color),
            ("FREE", StatValue::Bytes(disk.available), theme::SUCCESS),
            ("MOVED TO TRASH", StatValue::Bytes(trashed), theme::ACCENT),
        ],
    );
    if trashed > 0 {
        ui.label(
            RichText::new("Empty the Trash to free the space moved there.")
                .small()
                .color(theme::MUTED),
        );
    }
    ui.add_space(14.0);
}

/// Read-only bars of folder sizes; nothing here is selectable, so nothing can be trashed.
/// `appear` (0→1) grows the bars.
pub fn breakdown(ui: &mut egui::Ui, folders: &[Item], disk: Option<DiskSpace>, appear: f32) {
    let largest = folders.first().map_or(1, |f| f.size.max(1)); // folders are sorted biggest first
    let disk_total = disk.map_or(1, |d| d.total.max(1));

    egui::ScrollArea::vertical().show(ui, |ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Largest folders")
                    .size(16.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(6.0);
            for folder in folders {
                folder_row(ui, folder, largest, disk_total, appear);
            }
        });
    });
}

fn folder_row(ui: &mut egui::Ui, folder: &Item, largest: u64, disk_total: u64, appear: f32) {
    const ROW: f32 = 30.0;
    const NUMBERS: f32 = 140.0;
    ui.horizontal(|ui| {
        let name_width = (ui.available_width() * 0.28).clamp(110.0, 180.0);
        let name = ui
            .allocate_ui_with_layout(
                egui::vec2(name_width, ROW),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(name_width);
                    ui.label(RichText::new(icon::FOLDER).color(theme::ACCENT));
                    ui.add(
                        egui::Label::new(RichText::new(folder.name()).color(theme::TEXT))
                            .truncate()
                            .sense(egui::Sense::click()),
                    )
                },
            )
            .inner;
        finder_menu(&name, &folder.path);

        ui.add(
            egui::ProgressBar::new(folder.size as f32 / largest as f32 * appear)
                .fill(theme::ACCENT)
                .desired_width((ui.available_width() - NUMBERS).max(40.0))
                .desired_height(10.0)
                .corner_radius(5),
        );

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), ROW),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let share = folder.size as f32 / disk_total as f32 * 100.0;
                ui.label(RichText::new(format!("{share:.1}%")).color(theme::MUTED));
                ui.label(
                    RichText::new(format_size(folder.size))
                        .strong()
                        .color(theme::TEXT),
                );
            },
        );
    });
}
