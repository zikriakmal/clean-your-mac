//! Disk Overview page: usage bar, stat cards and folder sizes.

use super::{StatValue, card, finder_menu, format_size, stat_row};
use crate::scan::Item;
use crate::system::DiskSpace;
use crate::theme;
use eframe::egui::{self, RichText};

/// Big usage bar, Total / Used / Free / Moved to Trash cards and Empty Trash.
/// `appear` (0→1) fills the bar and counts the numbers up. Returns true when Empty Trash is clicked.
pub fn overview(
    ui: &mut egui::Ui,
    disk: Option<DiskSpace>,
    trashed: u64,
    busy: bool,
    appear: f32,
) -> bool {
    let Some(disk) = disk else {
        ui.label(RichText::new("Could not read disk usage.").color(theme::DANGER));
        return false;
    };
    let fraction = disk.fraction_used();
    let color = theme::usage_color(fraction);
    let shown = fraction * appear;

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:.0}% used", shown * 100.0))
                    .size(22.0)
                    .strong()
                    .color(color),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} free", format_size(disk.available)))
                        .size(16.0)
                        .weak(),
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
    ui.add_space(8.0);

    let empty_clicked = ui
        .horizontal_wrapped(|ui| {
            let button =
                egui::Button::new(RichText::new("🗑  Empty Trash").strong().color(theme::TEXT))
                    .fill(theme::DANGER)
                    .min_size(egui::vec2(140.0, 32.0));
            let clicked = ui.add_enabled(!busy, button).clicked();
            if trashed > 0 {
                ui.label(
                    RichText::new("Empty the Trash to free the space moved there.")
                        .small()
                        .weak(),
                );
            }
            clicked
        })
        .inner;
    ui.add_space(16.0);
    empty_clicked
}

/// Read-only bars of folder sizes; nothing here is selectable, so nothing can be trashed.
/// `appear` (0→1) grows the bars.
pub fn breakdown(ui: &mut egui::Ui, folders: &[Item], disk: Option<DiskSpace>, appear: f32) {
    let largest = folders.first().map_or(1, |f| f.size.max(1)); // folders are sorted biggest first
    let disk_total = disk.map_or(1, |d| d.total.max(1));

    egui::ScrollArea::vertical().show(ui, |ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Largest folders").strong());
            ui.add_space(4.0);
            for folder in folders {
                ui.horizontal(|ui| {
                    let name = RichText::new(format!("📁 {}", folder.name())).strong();
                    let name = ui.add_sized(
                        [130.0, 20.0],
                        egui::Label::new(name).sense(egui::Sense::click()),
                    );
                    finder_menu(&name, &folder.path);

                    let bar = egui::ProgressBar::new(folder.size as f32 / largest as f32 * appear)
                        .fill(theme::size_color(folder.size).lerp_to_gamma(theme::ACCENT, 0.4))
                        .desired_width((ui.available_width() - 170.0).max(60.0))
                        .desired_height(10.0)
                        .corner_radius(5);
                    ui.add(bar);

                    let share = folder.size as f32 / disk_total as f32 * 100.0;
                    ui.label(
                        RichText::new(format!("{}  ·  {share:.1}%", format_size(folder.size)))
                            .monospace()
                            .weak(),
                    );
                });
            }
        });
    });
}
