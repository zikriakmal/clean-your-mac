//! Left navigation: logo and title, grouped items, and a highlight that slides to the selection.

use super::animation::hover_fade;
use crate::theme;
use eframe::egui::{self, Color32, RichText};

/// Seconds the highlight takes to slide to a newly selected item.
const SLIDE_SECS: f32 = 0.18;
const ITEM_HEIGHT: f32 = 40.0;

pub struct NavItem<'a> {
    pub icon: &'a str,
    pub label: &'a str,
    /// Section heading; consecutive items with the same group share one heading.
    pub group: &'a str,
}

pub struct SideNav<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    /// Shown under the subtitle, e.g. "v0.2.0".
    pub version: &'a str,
    /// A newer release ("0.2.0") and its download page, shown as a link under the version.
    pub update: Option<(&'a str, &'a str)>,
    pub logo: Option<&'a egui::TextureHandle>,
    pub items: &'a [NavItem<'a>],
    pub selected: usize,
    pub enabled: bool,
    /// Icons only, with labels as hover tooltips.
    pub compact: bool,
}

/// Uploads an icon as a texture for the nav header. Mipmaps keep it smooth when shrunk.
pub fn load_logo(ctx: &egui::Context, icon: &egui::IconData) -> egui::TextureHandle {
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    let options = egui::TextureOptions {
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..egui::TextureOptions::LINEAR
    };
    ctx.load_texture("app-logo", image, options)
}

impl SideNav<'_> {
    /// Draws the nav. Returns the index of the clicked item, if any.
    pub fn show(&self, ui: &mut egui::Ui) -> Option<usize> {
        self.header(ui);

        // Scrolls when the window is too short for every item.
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| self.items_with_highlight(ui))
            .inner
    }

    fn items_with_highlight(&self, ui: &mut egui::Ui) -> Option<usize> {
        // Reserve a spot under the items for the highlight; it's filled in once we know where it goes.
        let highlight = ui.painter().add(egui::Shape::Noop);
        let mut selected_rect = None;
        let mut clicked = None;
        let mut last_group = None;

        for (index, item) in self.items.iter().enumerate() {
            if last_group != Some(item.group) {
                self.group_heading(ui, item.group, last_group.is_none());
                last_group = Some(item.group);
            }
            let response = self.item(ui, item, index == self.selected);
            if index == self.selected {
                selected_rect = Some(response.rect);
            }
            if response.clicked() {
                clicked = Some(index);
            }
        }

        if let Some(rect) = selected_rect {
            let id = egui::Id::unique("nav_highlight");
            // Animate the offset within the list, so scrolling moves the highlight instantly.
            let origin = ui.min_rect().top();
            let top = ui
                .ctx()
                .animate_value_with_time(id, rect.top() - origin, SLIDE_SECS);
            let rect = rect.translate(egui::vec2(0.0, origin + top - rect.top()));
            ui.painter()
                .set(highlight, egui::Shape::rect_filled(rect, 10, theme::ACCENT));
        }
        clicked
    }

    fn header(&self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let logo = |ui: &mut egui::Ui| {
            if let Some(logo) = self.logo {
                ui.add(egui::Image::from_texture(logo).fit_to_exact_size(egui::vec2(44.0, 44.0)));
            }
        };
        let version = RichText::new(self.version).size(10.0).color(theme::MUTED);
        if self.compact {
            ui.vertical_centered(|ui| {
                logo(ui);
                ui.label(version);
                if let Some((latest, url)) = self.update {
                    ui.hyperlink_to(
                        RichText::new(egui_phosphor::regular::ARROW_CIRCLE_UP).size(16.0),
                        url,
                    )
                    .on_hover_text(format!("Version {latest} is available"));
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                logo(ui);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(1.0);
                    ui.label(
                        RichText::new(self.title)
                            .size(16.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.label(RichText::new(self.subtitle).small().color(theme::MUTED));
                    ui.label(version);
                    if let Some((latest, url)) = self.update {
                        ui.hyperlink_to(
                            RichText::new(format!("v{latest} available"))
                                .size(10.0)
                                .color(theme::ACCENT),
                            url,
                        );
                    }
                });
            });
        }
        ui.add_space(18.0);
    }

    fn group_heading(&self, ui: &mut egui::Ui, group: &str, first: bool) {
        if !first {
            ui.add_space(10.0);
        }
        if self.compact {
            if !first {
                ui.separator();
            }
        } else {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(group).small().strong().color(theme::MUTED));
            });
        }
    }

    /// One row: icon (and label unless compact). Hover fades in a see-through box; the selected
    /// row sits on the sliding teal highlight, so its text switches to dark navy.
    fn item(&self, ui: &mut egui::Ui, item: &NavItem, selected: bool) -> egui::Response {
        let size = egui::vec2(ui.available_width(), ITEM_HEIGHT);
        let sense = if self.enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Tab, self.enabled, selected, item.label)
        });

        if ui.is_rect_visible(rect) {
            let hover = if self.enabled {
                hover_fade(ui, &response)
            } else {
                0.0
            };
            let painter = ui.painter();
            painter.rect_filled(rect, 10, Color32::from_white_alpha((16.0 * hover) as u8));

            let mut color = if selected {
                theme::ON_ACCENT
            } else {
                theme::TEXT
            };
            if !self.enabled {
                color = color.gamma_multiply(0.6);
            }
            if self.compact {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    item.icon,
                    egui::FontId::proportional(20.0),
                    color,
                );
            } else {
                let left = rect.left_center() + egui::vec2(14.0, 0.0);
                painter.text(
                    left,
                    egui::Align2::LEFT_CENTER,
                    item.icon,
                    egui::FontId::proportional(18.0),
                    color,
                );
                painter.text(
                    left + egui::vec2(30.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    item.label,
                    egui::FontId::proportional(15.0),
                    color,
                );
            }
        }

        let response = if self.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        if self.compact {
            response.on_hover_text(item.label)
        } else {
            response
        }
    }
}
