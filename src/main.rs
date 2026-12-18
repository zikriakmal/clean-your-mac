//! Clean Your Mac: finds caches, logs and old files you can move to the Trash.

mod app;
mod components;
#[cfg(debug_assertions)]
mod devshot;
mod format;
mod menu_bar;
mod pages;
mod scan;
mod system;
mod tab;
mod theme;
mod uninstall;
mod update;

use eframe::egui;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1000.0, 680.0])
        .with_min_inner_size([620.0, 460.0])
        // The app's own colors run up behind a transparent title bar (see app::TITLE_BAR).
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false);
    // Dock icon when run with `cargo run`; the bundled .app uses assets/AppIcon.icns.
    if let Some(icon) = icon.clone() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Clean Your Mac",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let logo = icon
                .as_ref()
                .map(|icon| components::side_nav::load_logo(&cc.egui_ctx, icon));
            let menu_bar = icon
                .as_ref()
                .and_then(|icon| menu_bar::MenuBar::new(&cc.egui_ctx, icon));
            let mut app = app::App::new(logo, menu_bar);
            if let Some(storage) = cc.storage {
                app.restore(storage);
            }
            // Started by "Open at Login": wait in the Dock instead of covering the desktop.
            if std::env::args().any(|a| a == system::START_HIDDEN) {
                cc.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Ok(Box::new(app))
        }),
    )
}
