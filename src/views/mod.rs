//! Everything drawn on screen. Views only draw and report clicks; `App` decides what happens.

pub mod controls;
pub mod dialogs;
pub mod disk;
pub mod results;
pub mod sidebar;

use crate::system;
use crate::tab::Tab;
use crate::theme;
use eframe::egui::{self, Color32, Frame, RichText};
use std::path::Path;

/// Right-click menu on a file or folder label.
pub fn finder_menu(response: &egui::Response, path: &Path) {
    response.context_menu(|ui| {
        if ui.button("📂 Show in Finder").clicked() {
            system::reveal_in_finder(path);
            ui.close();
        }
    });
}

/// Rounded panel used for every boxed section.
pub fn card() -> Frame {
    Frame::new()
        .fill(theme::CARD)
        .corner_radius(10)
        .inner_margin(14)
}

const ENTRANCE_SECS: f64 = 0.4;

/// Eased 0→1 progress of an entrance animation that began at `since` (egui time, seconds).
/// Keeps repainting until it reaches 1, then costs nothing.
pub fn entrance(ctx: &egui::Context, since: f64) -> f32 {
    let t = ((ctx.input(|i| i.time) - since) / ENTRANCE_SECS) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t.clamp(0.0, 1.0))
}

/// What a stat card shows; numbers count up as the card appears and glide when they change.
pub enum StatValue {
    Count(usize),
    Bytes(u64),
}

/// A row of stat cards sharing the width equally; two per row when space is tight.
/// `appear` (0→1) scales the numbers for the count-up effect.
pub fn stat_row(ui: &mut egui::Ui, appear: f32, stats: &[(&str, StatValue, Color32)]) {
    let per_row = if ui.available_width() < 560.0 {
        2
    } else {
        stats.len()
    };
    for chunk in stats.chunks(per_row) {
        ui.columns(per_row, |cols| {
            for (col, (label, value, color)) in cols.iter_mut().zip(chunk) {
                stat(col, appear, label, value, *color);
            }
        });
    }
}

/// Small card with a caption and one big number.
fn stat(ui: &mut egui::Ui, appear: f32, label: &str, value: &StatValue, color: Color32) {
    let target = match value {
        StatValue::Count(n) => *n as f32,
        StatValue::Bytes(b) => *b as f32,
    };
    let id = egui::Id::unique(("stat", label));
    let shown = ui.ctx().animate_value_with_time(id, target, 0.3) * appear;
    let text = match value {
        StatValue::Count(_) => format!("{}", shown.round() as u64),
        StatValue::Bytes(_) => format_size(shown as u64),
    };
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(label).small().weak());
        ui.label(RichText::new(text).size(22.0).strong().color(color));
    });
}

pub fn format_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if value < 1024.0 {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
}

/// Page title and one-line description.
pub fn header(ui: &mut egui::Ui, tab: Tab) {
    let title = format!("{} {}", tab.icon(), tab.title());
    ui.label(RichText::new(title).size(26.0).strong().color(theme::TEXT));
    ui.label(RichText::new(tab.description()).weak());
    ui.add_space(16.0);
}

pub fn empty_state(ui: &mut egui::Ui) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("✨").size(48.0));
        ui.label(RichText::new("Nothing to show yet").size(16.0).weak());
    });
}
