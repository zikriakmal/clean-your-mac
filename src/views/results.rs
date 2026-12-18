//! Scan results for the cleanable tabs: summary, selectable list and the Trash bar.

use super::{StatValue, card, finder_menu, format_size, stat_row};
use crate::scan::Item;
use crate::theme;
use eframe::egui::{self, Color32, Frame, RichText};

const ROW_HEIGHT: f32 = 30.0;

/// Item count, total size and selected size.
pub fn summary(ui: &mut egui::Ui, items: &[Item], appear: f32) {
    let total: u64 = items.iter().map(|i| i.size).sum();
    let selected: u64 = items.iter().filter(|i| i.selected).map(|i| i.size).sum();
    stat_row(
        ui,
        appear,
        &[
            ("ITEMS", StatValue::Count(items.len()), theme::TEXT),
            ("TOTAL SIZE", StatValue::Bytes(total), theme::WARN),
            ("SELECTED", StatValue::Bytes(selected), theme::ACCENT),
        ],
    );
    ui.add_space(12.0);
}

/// Scrollable list with a checkbox per item. Only visible rows are drawn.
pub fn list(ui: &mut egui::Ui, items: &mut [Item]) {
    card().inner_margin(6).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW_HEIGHT,
            items.len(),
            |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let first = range.start;
                for (offset, item) in items[range].iter_mut().enumerate() {
                    // Duplicates are shaded per group so copies of one file read as a block.
                    let band = item.group.unwrap_or(first + offset);
                    row(ui, item, band % 2 == 1);
                }
            },
        );
    });
}

fn row(ui: &mut egui::Ui, item: &mut Item, shaded: bool) {
    let fill = if shaded {
        theme::ROW_ALT
    } else {
        Color32::TRANSPARENT
    };
    Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.set_height(ROW_HEIGHT);
            ui.horizontal_centered(|ui| {
                ui.checkbox(&mut item.selected, "");
                let size = RichText::new(format_size(item.size))
                    .monospace()
                    .color(theme::size_color(item.size));
                ui.add_sized([80.0, ROW_HEIGHT], egui::Label::new(size));
                let icon = if item.is_dir { "📁" } else { "📄" };
                let name = RichText::new(format!("{icon} {}", item.name())).strong();
                let name = ui.add(
                    egui::Label::new(name)
                        .truncate()
                        .sense(egui::Sense::click()),
                );
                finder_menu(&name, &item.path);
                let parent = RichText::new(item.parent()).small().weak();
                let parent = ui.add(
                    egui::Label::new(parent)
                        .truncate()
                        .sense(egui::Sense::click()),
                );
                finder_menu(&parent, &item.path);
            });
        });
}

/// Select all / none and Move to Trash. Returns true when Move to Trash is clicked.
pub fn action_bar(ui: &mut egui::Ui, items: &mut [Item]) -> bool {
    let selected: Vec<u64> = items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size)
        .collect();
    let mut trash_clicked = false;
    ui.horizontal(|ui| {
        if ui.button("Select all").clicked() {
            items.iter_mut().for_each(|i| i.selected = true);
        }
        if ui.button("Select none").clicked() {
            items.iter_mut().for_each(|i| i.selected = false);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = egui::Button::new(
                RichText::new("🗑  Move to Trash")
                    .strong()
                    .color(theme::TEXT),
            )
            .fill(theme::DANGER)
            .min_size(egui::vec2(160.0, 34.0));
            trash_clicked = ui.add_enabled(!selected.is_empty(), button).clicked();
            let summary = format!(
                "{} selected · {}",
                selected.len(),
                format_size(selected.iter().sum())
            );
            ui.label(RichText::new(summary).weak());
        });
    });
    trash_clicked
}
