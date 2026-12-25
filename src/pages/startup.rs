//! Startup Items: what starts by itself, with a switch for the ones in this account.

use super::finder_menu;
use crate::components::{Button, card};
use crate::startup::StartupItem;
use crate::theme;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icon;

const ROW_HEIGHT: f32 = 46.0;

/// Header action: macOS's own list, which also covers what this page can't switch.
pub fn settings_button(ui: &mut egui::Ui) -> bool {
    Button::secondary("Login Items Settings")
        .icon(icon::GEAR)
        .large()
        .show(ui)
}

/// One row per item. Returns the index of the item whose switch was clicked.
pub fn list(ui: &mut egui::Ui, items: &[StartupItem]) -> Option<usize> {
    let mut clicked = None;
    card().inner_margin(6).show(ui, |ui| {
        // Set before `show_rows`, which counts this spacing into every row's height.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW_HEIGHT,
            items.len(),
            |ui, range| {
                for index in range {
                    if row(ui, &items[index]) {
                        clicked = Some(index);
                    }
                }
            },
        );
    });
    clicked
}

fn row(ui: &mut egui::Ui, item: &StartupItem) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.set_height(ROW_HEIGHT);
        ui.add_space(10.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(10.0);
            if item.mine {
                // The box only changes once macOS accepted the change.
                let mut on = item.enabled;
                let name = format!("{} starts by itself", item.name);
                let switch = ui.checkbox(&mut on, "");
                switch.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, item.enabled, &name)
                });
                clicked = switch.clicked();
                let state = if item.enabled { "On" } else { "Off" };
                ui.label(RichText::new(state).color(theme::MUTED));
            } else {
                let lock = format!("{}  Whole Mac", icon::LOCK_KEY);
                ui.label(RichText::new(lock).small().color(theme::MUTED))
                    .on_hover_text(
                        "Installed for every account. Change it in Login Items Settings.",
                    );
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(5.0);
                let name = RichText::new(&item.name).color(theme::TEXT);
                let name = egui::Label::new(name)
                    .truncate()
                    .sense(egui::Sense::click());
                finder_menu(&ui.add(name), &item.path);
                let detail = RichText::new(&item.detail).small().color(theme::MUTED);
                ui.add(egui::Label::new(detail).truncate());
            });
        });
    });
    clicked
}
