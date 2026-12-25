//! App screens, built from `crate::components`. Pages draw and report clicks; `App` decides what happens.

pub mod cleanup;
pub mod disk;
pub mod scan_controls;
pub mod startup;
pub mod uninstaller;

use crate::system;
use eframe::egui;
use egui_phosphor::regular as icon;
use std::path::Path;

/// Right-click menu on a file or folder label.
pub fn finder_menu(response: &egui::Response, path: &Path) {
    response.context_menu(|ui| {
        if ui
            .button(format!("{}  Show in Finder", icon::FOLDER_OPEN))
            .clicked()
        {
            system::reveal_in_finder(path);
            ui.close();
        }
    });
}
