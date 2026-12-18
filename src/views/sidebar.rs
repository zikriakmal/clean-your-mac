//! Left navigation.

use crate::tab::Tab;
use crate::theme;
use eframe::egui::{self, Color32, RichText};

/// Seconds the highlight takes to slide to a newly selected tab.
const SLIDE_SECS: f32 = 0.18;

/// Uploads the app icon as a texture for the sidebar header. Mipmaps keep it smooth when shrunk.
pub fn load_logo(ctx: &egui::Context, icon: &egui::IconData) -> egui::TextureHandle {
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    let options = egui::TextureOptions {
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..egui::TextureOptions::LINEAR
    };
    ctx.load_texture("app-logo", image, options)
}

/// Draws the sidebar; `compact` shows icons only, with names on hover.
/// Returns the tab the user clicked, if any.
pub fn show(
    ui: &mut egui::Ui,
    current: Tab,
    busy: bool,
    compact: bool,
    logo: Option<&egui::TextureHandle>,
) -> Option<Tab> {
    // Hover and press get a faint see-through rounded box (no outline), so the highlight shows through.
    let widgets = &mut ui.visuals_mut().widgets;
    for (state, alpha) in [(&mut widgets.hovered, 14), (&mut widgets.active, 26)] {
        state.weak_bg_fill = Color32::from_white_alpha(alpha);
        state.bg_fill = Color32::from_white_alpha(alpha);
        state.bg_stroke = egui::Stroke::NONE;
        state.corner_radius = egui::CornerRadius::same(8);
        state.expansion = 0.0;
    }

    ui.add_space(8.0);
    let logo = |ui: &mut egui::Ui, side: f32| {
        if let Some(logo) = logo {
            ui.add(egui::Image::from_texture(logo).fit_to_exact_size(egui::vec2(side, side)));
        }
    };
    if compact {
        ui.vertical_centered(|ui| logo(ui, 44.0));
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            logo(ui, 44.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Clean Your Mac")
                        .size(17.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(RichText::new("Free up disk space").small().weak());
            });
        });
    }
    ui.add_space(24.0);

    // Reserve a spot under the buttons for the highlight; it's filled in once we know where it goes.
    let highlight = ui.painter().add(egui::Shape::Noop);
    let mut selected_rect = None;
    let mut clicked = None;

    for tab in Tab::ALL {
        let is_current = current == tab;
        let text = if compact {
            tab.icon().to_string()
        } else {
            format!("{}   {}", tab.icon(), tab.title())
        };
        let mut label = RichText::new(text).size(if compact { 20.0 } else { 15.0 });
        if is_current {
            label = label.color(theme::ON_ACCENT).strong();
        }
        let button = egui::Button::new(label)
            .frame_when_inactive(false)
            .min_size(egui::vec2(ui.available_width(), 38.0));
        let mut response = ui.add_enabled(!busy, button);
        if compact {
            response = response.on_hover_text(tab.title());
        }
        if is_current {
            selected_rect = Some(response.rect);
        }
        if response.clicked() {
            clicked = Some(tab);
        }
    }

    if let Some(rect) = selected_rect {
        let id = egui::Id::unique("nav_highlight");
        let top = ui.ctx().animate_value_with_time(id, rect.top(), SLIDE_SECS);
        let rect = rect.translate(egui::vec2(0.0, top - rect.top()));
        ui.painter()
            .set(highlight, egui::Shape::rect_filled(rect, 8, theme::ACCENT));
    }
    clicked
}
