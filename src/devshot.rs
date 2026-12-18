//! Debug builds only: renders the app to a PNG and quits, so the UI can be checked without
//! screen-recording permission.
//!
//! `CYM_SHOT=out.png [CYM_TAB=disk] [CYM_SCAN=1] [CYM_FOLDER=~/x] [CYM_APP=/Applications/X.app] [CYM_SIZE=1000x680] cargo run`

use crate::tab::Tab;
use eframe::egui;
use std::env;

/// Frames to wait before capturing, so fonts, layout and animations have settled.
const MIN_FRAMES: u32 = 30;

pub struct Shot {
    path: String,
    pub tab: Option<Tab>,
    pub scan: bool,
    pub folder: Option<String>,
    size: Option<egui::Vec2>,
    pub frames: u32,
    requested: bool,
    /// App to pick on the Uninstaller page.
    pub app: Option<String>,
}

impl Shot {
    pub fn from_env() -> Option<Self> {
        let tab = env::var("CYM_TAB").ok().and_then(|name| {
            Tab::ALL
                .into_iter()
                .find(|t| t.title().to_lowercase().starts_with(&name.to_lowercase()))
        });
        let size = env::var("CYM_SIZE").ok().and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some(egui::vec2(w.parse().ok()?, h.parse().ok()?))
        });
        Some(Self {
            path: env::var("CYM_SHOT").ok()?,
            tab,
            scan: env::var("CYM_SCAN").is_ok(),
            folder: env::var("CYM_FOLDER").ok(),
            app: env::var("CYM_APP").ok(),
            size,
            frames: 0,
            requested: false,
        })
    }

    /// Call once per frame. `settled` means no scan or animation is running.
    pub fn tick(&mut self, ctx: &egui::Context, settled: bool) {
        self.frames += 1;
        if self.frames == 1
            && let Some(size) = self.size
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        ctx.request_repaint();
        if settled && self.frames > MIN_FRAMES && !self.requested {
            self.requested = true;
            let path = self.path.clone();
            ctx.request_screenshot(move |image| {
                let [w, h] = image.resolution();
                image::save_buffer(
                    &path,
                    image.as_raw(),
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                )
                .expect("could not save screenshot");
                std::process::exit(0);
            });
        }
    }
}
