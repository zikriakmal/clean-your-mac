//! Disk Overview page: usage bar, stat cards and folder sizes.

use super::finder_menu;
use crate::components::animation::hover_fade;
use crate::components::{Button, StatValue, card, stat_row};
use crate::format::format_size;
use crate::scan::Item;
use crate::system::DiskSpace;
use crate::theme;
use eframe::egui::{self, Color32, RichText};
use egui_phosphor::regular as icon;
use std::path::{Path, PathBuf};

const ROW: f32 = 32.0;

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

/// "Back" and the path of the folder being looked into. Returns true when Back is clicked.
pub fn trail(ui: &mut egui::Ui, folder: &Path, busy: bool) -> bool {
    let mut back = false;
    ui.horizontal(|ui| {
        back = Button::secondary("Back")
            .icon(icon::ARROW_LEFT)
            .enabled(!busy)
            .show(ui);
        ui.add_space(8.0);
        let path = RichText::new(folder.display().to_string()).strong();
        ui.add(egui::Label::new(path.color(theme::TEXT)).truncate());
    });
    ui.add_space(12.0);
    back
}

/// Read-only bars of folder sizes; nothing here is selectable, so nothing can be trashed.
/// `appear` (0→1) grows the bars. Returns the folder that was clicked.
pub fn breakdown(
    ui: &mut egui::Ui,
    entries: &[Item],
    disk: Option<DiskSpace>,
    appear: f32,
) -> Option<PathBuf> {
    let largest = entries.first().map_or(1, |f| f.size.max(1)); // sorted biggest first
    let disk_total = disk.map_or(1, |d| d.total.max(1));
    let mut clicked = None;
    card().inner_margin(8).show(ui, |ui| {
        // Set before `show_rows`, which counts this spacing into every row's height.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW,
            entries.len(),
            |ui, range| {
                for entry in &entries[range] {
                    if entry_row(ui, entry, largest, disk_total, appear) {
                        clicked = Some(entry.path.clone());
                    }
                }
            },
        );
    });
    clicked
}

/// Returns true when a folder's row is clicked; files do nothing.
fn entry_row(ui: &mut egui::Ui, entry: &Item, largest: u64, disk_total: u64, appear: f32) -> bool {
    const NUMBERS: f32 = 160.0;
    let row = ui.horizontal(|ui| {
        ui.set_height(ROW);
        ui.add_space(6.0);
        let name_width = (ui.available_width() * 0.32).clamp(110.0, 260.0);
        ui.allocate_ui_with_layout(
            egui::vec2(name_width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(name_width);
                let glyph = if entry.is_dir {
                    icon::FOLDER
                } else {
                    icon::FILE
                };
                ui.label(RichText::new(glyph).color(theme::ACCENT));
                let name = RichText::new(entry.name()).color(theme::TEXT);
                ui.add(egui::Label::new(name).truncate().selectable(false));
            },
        );

        ui.add(
            egui::ProgressBar::new(entry.size as f32 / largest as f32 * appear)
                .fill(theme::ACCENT)
                .desired_width((ui.available_width() - NUMBERS).max(40.0))
                .desired_height(10.0)
                .corner_radius(5),
        );

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), ROW),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let caret = if entry.is_dir { icon::CARET_RIGHT } else { "" };
                ui.add_sized(
                    [14.0, ROW],
                    egui::Label::new(RichText::new(caret).color(theme::MUTED)).selectable(false),
                );
                let share = entry.size as f32 / disk_total as f32 * 100.0;
                let share = RichText::new(format!("{share:.1}%")).color(theme::MUTED);
                ui.add(egui::Label::new(share).selectable(false));
                let size = RichText::new(format_size(entry.size)).strong();
                ui.add(egui::Label::new(size.color(theme::TEXT)).selectable(false));
            },
        );
    });
    // Laid over the row, so all of it is one click target.
    let rect = row.response.rect;
    let row = ui.interact(rect, ui.scope_id().with(&entry.path), egui::Sense::click());
    finder_menu(&row, &entry.path);
    if !entry.is_dir {
        return false;
    }
    let name = format!("Look inside {}", entry.name());
    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let hover = Color32::from_white_alpha((14.0 * hover_fade(ui, &row)) as u8);
    ui.painter().rect_filled(rect, 8, hover);
    row.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
