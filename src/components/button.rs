//! Buttons in the app's four styles, with a hover background that fades in and out.
//!
//! `Button::primary("Scan").icon(icon::MAGNIFYING_GLASS).large().show(ui)` returns true when clicked.

use super::animation::hover_fade;
use crate::theme;
use eframe::egui::{self, Color32, Stroke};

const RADIUS: u8 = 10;
const PADDING_X: f32 = 16.0;

#[derive(Clone, Copy)]
enum Variant {
    /// Teal: the main action on a page.
    Primary,
    /// Raised navy: everyday actions.
    Secondary,
    /// Solid red: confirms something destructive.
    Danger,
    /// Red outline: starts something destructive that will ask first.
    DangerOutline,
}

/// Colors for one variant: resting fill, hovered fill, text, outline.
struct Look {
    fill: Color32,
    hover_fill: Color32,
    text: Color32,
    stroke: Stroke,
}

impl Variant {
    fn look(self) -> Look {
        match self {
            Variant::Primary => Look {
                fill: theme::ACCENT,
                hover_fill: theme::ACCENT_HOVER,
                text: theme::ON_ACCENT,
                stroke: Stroke::NONE,
            },
            Variant::Secondary => Look {
                fill: theme::RAISED,
                hover_fill: theme::RAISED_HOVER,
                text: theme::TEXT,
                stroke: Stroke::new(1.0, theme::BORDER),
            },
            Variant::Danger => Look {
                fill: theme::DANGER,
                hover_fill: theme::DANGER_HOVER,
                text: Color32::WHITE,
                stroke: Stroke::NONE,
            },
            Variant::DangerOutline => Look {
                fill: Color32::TRANSPARENT,
                hover_fill: theme::DANGER.gamma_multiply(0.18),
                text: theme::DANGER,
                stroke: Stroke::new(1.0, theme::DANGER),
            },
        }
    }
}

pub struct Button<'a> {
    text: &'a str,
    icon: Option<&'a str>,
    variant: Variant,
    enabled: bool,
    large: bool,
}

impl<'a> Button<'a> {
    pub fn primary(text: &'a str) -> Self {
        Self::new(text, Variant::Primary)
    }

    pub fn secondary(text: &'a str) -> Self {
        Self::new(text, Variant::Secondary)
    }

    pub fn danger(text: &'a str) -> Self {
        Self::new(text, Variant::Danger)
    }

    pub fn danger_outline(text: &'a str) -> Self {
        Self::new(text, Variant::DangerOutline)
    }

    fn new(text: &'a str, variant: Variant) -> Self {
        Self {
            text,
            icon: None,
            variant,
            enabled: true,
            large: false,
        }
    }

    /// A Phosphor icon shown before the text.
    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Taller, for a page's main actions.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Draws the button. Returns true when clicked.
    pub fn show(self, ui: &mut egui::Ui) -> bool {
        let look = self.variant.look();
        let label = match self.icon {
            Some(icon) => format!("{icon}  {}", self.text),
            None => self.text.to_string(),
        };
        let (font_size, height) = if self.large {
            (15.0, 40.0)
        } else {
            (14.0, 32.0)
        };
        let text_color = if self.enabled {
            look.text
        } else {
            look.text.gamma_multiply(0.55)
        };
        let galley =
            ui.painter()
                .layout_no_wrap(label, egui::FontId::proportional(font_size), text_color);

        let size = egui::vec2(galley.size().x + 2.0 * PADDING_X, height);
        let sense = if self.enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, self.enabled, self.text));

        if ui.is_rect_visible(rect) {
            let hover = if self.enabled {
                hover_fade(ui, &response)
            } else {
                0.0
            };
            let mut fill = look.fill.lerp_to_gamma(look.hover_fill, hover);
            let mut stroke = look.stroke;
            if !self.enabled {
                fill = fill.gamma_multiply(0.45);
                stroke.color = stroke.color.gamma_multiply(0.45);
            }
            // Pressing nudges the button down a pixel.
            let rect = if response.is_pointer_button_down_on() {
                rect.translate(egui::vec2(0.0, 1.0))
            } else {
                rect
            };
            let painter = ui.painter();
            painter.rect(rect, RADIUS, fill, stroke, egui::StrokeKind::Inside);
            let text_pos = rect.center() - galley.size() / 2.0;
            painter.galley(text_pos, galley, text_color);
        }

        if self.enabled {
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
        } else {
            false
        }
    }
}
