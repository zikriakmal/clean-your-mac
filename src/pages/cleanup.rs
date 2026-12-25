//! Results of the cleanable scans: summary, selectable list and the Trash bar.

use super::finder_menu;
use crate::components::{Button, StatValue, card, stat_row};
use crate::format::format_size;
use crate::scan::{self, Item};
use crate::theme;
use eframe::egui::{self, Color32, Frame, RichText};
use egui_phosphor::regular as icon;

const ROW_HEIGHT: f32 = 34.0;
const SIZE_COLUMN: f32 = 84.0;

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

/// Smart Scan: one card per category with how much it would free.
pub fn smart_summary(ui: &mut egui::Ui, items: &[Item], appear: f32) {
    let colors = [theme::ACCENT, theme::WARN, theme::SUCCESS, theme::DANGER];
    let cards: Vec<_> = scan::SMART_CATEGORIES
        .iter()
        .zip(colors)
        .map(|(&category, color)| {
            let size = items
                .iter()
                .filter(|i| i.category == category)
                .map(|i| i.size)
                .sum();
            (category, StatValue::Bytes(size), color)
        })
        .collect();
    stat_row(ui, appear, &cards);
    ui.add_space(12.0);
}

/// Scrollable list with a checkbox per item. Only visible rows are drawn.
pub fn list(ui: &mut egui::Ui, items: &mut [Item]) {
    card().inner_margin(6).show(ui, |ui| {
        // Set before `show_rows`, which counts this spacing into every row's height.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW_HEIGHT,
            items.len(),
            |ui, range| {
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
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 0))
        .show(ui, |ui| {
            ui.set_height(ROW_HEIGHT);
            ui.set_min_width(ui.available_width());
            ui.horizontal_centered(|ui| {
                ui.checkbox(&mut item.selected, "");
                let size = RichText::new(format_size(item.size))
                    .strong()
                    .color(theme::size_color(item.size));
                ui.allocate_ui_with_layout(
                    egui::vec2(SIZE_COLUMN, ROW_HEIGHT),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| ui.label(size),
                );
                ui.add_space(6.0);
                let glyph = if item.is_dir {
                    icon::FOLDER
                } else {
                    icon::FILE
                };
                ui.label(RichText::new(glyph).color(theme::ACCENT));
                let name = RichText::new(item.name()).color(theme::TEXT);
                let name = ui.add(
                    egui::Label::new(name)
                        .truncate()
                        .sense(egui::Sense::click()),
                );
                finder_menu(&name, &item.path);
                let parent = RichText::new(item.parent()).small().color(theme::MUTED);
                let parent = ui.add(
                    egui::Label::new(parent)
                        .truncate()
                        .sense(egui::Sense::click()),
                );
                finder_menu(&parent, &item.path);
            });
        });
}

/// Select all / none and Move to Trash, or Delete when that would skip the Trash for some items.
/// Returns true when Move to Trash or Delete is clicked.
pub fn action_bar(ui: &mut egui::Ui, items: &mut [Item]) -> bool {
    let permanent = items.iter().any(|i| i.selected && i.tool.is_some());
    let selected: Vec<u64> = items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size)
        .collect();
    let mut trash_clicked = false;
    ui.horizontal(|ui| {
        if Button::secondary("Select all")
            .icon(icon::CHECK_SQUARE)
            .show(ui)
        {
            items.iter_mut().for_each(|i| i.selected = true);
        }
        if Button::secondary("Select none").icon(icon::SQUARE).show(ui) {
            items.iter_mut().for_each(|i| i.selected = false);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            trash_clicked = Button::danger(if permanent {
                "Delete…"
            } else {
                "Move to Trash"
            })
            .icon(icon::TRASH)
            .enabled(!selected.is_empty())
            .show(ui);
            let summary = format!(
                "{} selected · {}",
                selected.len(),
                format_size(selected.iter().sum())
            );
            ui.label(RichText::new(summary).color(theme::MUTED));
        });
    });
    trash_clicked
}
