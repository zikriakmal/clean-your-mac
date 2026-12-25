//! Uninstaller: every app with its size; clicking one shows it with its leftovers.

use crate::components::animation::hover_fade;
use crate::components::{Button, card};
use crate::format::format_size;
use crate::scan::Item;
use crate::theme;
use crate::uninstall::app_name;
use eframe::egui::{self, Color32, RichText};
use egui_phosphor::regular as icon;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const ROW_HEIGHT: f32 = 44.0;

/// Search box plus the app list, biggest first. Returns the app that was clicked.
/// `icons` fill in as macOS draws them; apps without one yet show a package glyph.
pub fn app_list(
    ui: &mut egui::Ui,
    apps: &[Item],
    icons: &HashMap<PathBuf, egui::TextureHandle>,
    filter: &mut String,
) -> Option<PathBuf> {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon::MAGNIFYING_GLASS).color(theme::MUTED));
        ui.add(
            egui::TextEdit::singleline(filter)
                .hint_text("Search apps")
                .desired_width(260.0),
        );
    });
    ui.add_space(10.0);

    let needle = filter.to_lowercase();
    let shown: Vec<&Item> = apps
        .iter()
        .filter(|app| app_name(&app.path).to_lowercase().contains(&needle))
        .collect();
    let mut clicked = None;
    card().inner_margin(6).show(ui, |ui| {
        // Set before `show_rows`, which counts this spacing into every row's height.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW_HEIGHT,
            shown.len(),
            |ui, range| {
                for app in &shown[range] {
                    if app_row(ui, app, icons.get(&app.path)).clicked() {
                        clicked = Some(app.path.clone());
                    }
                }
            },
        );
    });
    clicked
}

/// Name on the left, size and a chevron on the right; the whole row is clickable.
fn app_row(ui: &mut egui::Ui, app: &Item, icon: Option<&egui::TextureHandle>) -> egui::Response {
    let size = egui::vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let name = app_name(&app.path);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    if ui.is_rect_visible(rect) {
        let hover = hover_fade(ui, &response);
        let painter = ui.painter();
        let font = egui::FontId::proportional;
        painter.rect_filled(rect, 8, Color32::from_white_alpha((14.0 * hover) as u8));
        let left = rect.left_center() + egui::vec2(10.0, 0.0);
        match icon {
            Some(texture) => {
                let square =
                    egui::Rect::from_min_size(left - egui::vec2(0.0, 13.0), egui::vec2(26.0, 26.0));
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(texture.id(), square, uv, Color32::WHITE);
            }
            None => {
                painter.text(
                    left + egui::vec2(4.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    icon::PACKAGE,
                    font(18.0),
                    theme::ACCENT,
                );
            }
        }
        painter.text(
            left + egui::vec2(36.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &name,
            font(15.0),
            theme::TEXT,
        );
        let right = rect.right_center() - egui::vec2(14.0, 0.0);
        painter.text(
            right,
            egui::Align2::RIGHT_CENTER,
            icon::CARET_RIGHT,
            font(14.0),
            theme::MUTED,
        );
        painter.text(
            right - egui::vec2(26.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            format_size(app.size),
            font(14.0),
            theme::size_color(app.size),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub enum DetailClick {
    Back,
    Quit,
}

/// "All apps" back button and the chosen app's name above its leftovers, plus a warning with
/// Quit while the app runs (trashing a running app leaves it running, recreating its files).
pub fn detail_header(
    ui: &mut egui::Ui,
    app: &Path,
    running: bool,
    busy: bool,
) -> Option<DetailClick> {
    let mut click = None;
    ui.horizontal(|ui| {
        if Button::secondary("All apps")
            .icon(icon::ARROW_LEFT)
            .enabled(!busy)
            .show(ui)
        {
            click = Some(DetailClick::Back);
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(app_name(app))
                .size(16.0)
                .strong()
                .color(theme::TEXT),
        );
    });
    ui.add_space(12.0);
    if running {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::WARNING).size(18.0).color(theme::WARN));
                ui.label(
                    RichText::new(format!(
                        "{} is running. Quit it first, or it keeps running and may recreate its files.",
                        app_name(app)
                    ))
                    .color(theme::TEXT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Button::secondary("Quit App").icon(icon::POWER).show(ui) {
                        click = Some(DetailClick::Quit);
                    }
                });
            });
        });
        ui.add_space(12.0);
    }
    click
}
