//! Colors and the global look of the app. The palette is sampled from the app icon (assets/icon.png).

use eframe::egui::{self, Color32, CornerRadius, Stroke};

// Icon: teal "clean" screen.
pub const ACCENT: Color32 = Color32::from_rgb(0, 188, 173);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(45, 214, 196);
/// Deeper teal for fills that carry white text (teal is too light for it).
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(0, 128, 120);
pub const SUCCESS: Color32 = Color32::from_rgb(110, 230, 200);
// Icon: gold star.
pub const WARN: Color32 = Color32::from_rgb(255, 208, 115);
pub const DANGER: Color32 = Color32::from_rgb(240, 100, 100);
pub const DANGER_HOVER: Color32 = Color32::from_rgb(255, 130, 128);

// Icon: navy background, from its dark bottom to its lighter top.
pub const SIDEBAR: Color32 = Color32::from_rgb(9, 31, 58);
pub const BACKGROUND: Color32 = Color32::from_rgb(13, 46, 82);
/// Top of the page background gradient (the icon's background lightens towards the top).
pub const BACKGROUND_TOP: Color32 = Color32::from_rgb(18, 60, 104);
pub const CARD: Color32 = Color32::from_rgb(21, 61, 102);
pub const ROW_ALT: Color32 = Color32::from_rgb(26, 70, 114);
pub const RAISED: Color32 = Color32::from_rgb(26, 76, 117);
pub const RAISED_HOVER: Color32 = Color32::from_rgb(34, 103, 149);
const SUNKEN: Color32 = Color32::from_rgb(7, 26, 49);
/// Outline of checkboxes and inputs, a step brighter than BORDER so they read on cards.
const OUTLINE: Color32 = Color32::from_rgb(70, 120, 168);
/// Hairline around cards.
pub const BORDER: Color32 = Color32::from_rgb(36, 82, 128);

// Icon: white monitor bezel and grey dust.
pub const TEXT: Color32 = Color32::from_rgb(233, 237, 243);
pub const MUTED: Color32 = Color32::from_rgb(159, 171, 184);
/// Text on top of ACCENT fills.
pub const ON_ACCENT: Color32 = Color32::from_rgb(6, 30, 52);

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);

        let v = &mut style.visuals;
        v.panel_fill = BACKGROUND;
        v.window_fill = CARD;
        v.extreme_bg_color = SUNKEN; // text fields, progress bar track
        v.faint_bg_color = ROW_ALT;
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = ACCENT_DEEP;
        v.selection.stroke = Stroke::new(1.0, TEXT);

        let w = &mut v.widgets;
        w.noninteractive.fg_stroke.color = TEXT;
        w.noninteractive.bg_stroke.color = RAISED;
        for (state, fill) in [
            (&mut w.inactive, RAISED),
            (&mut w.hovered, RAISED_HOVER),
            (&mut w.active, RAISED_HOVER),
            (&mut w.open, RAISED_HOVER),
        ] {
            state.weak_bg_fill = fill;
            state.bg_fill = fill;
            state.fg_stroke.color = TEXT;
            state.corner_radius = CornerRadius::same(7);
        }
        w.inactive.bg_stroke = Stroke::new(1.0, OUTLINE);
        w.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    });
}

/// Red for 1 GB+, gold for 100 MB+, muted otherwise.
pub fn size_color(bytes: u64) -> Color32 {
    match bytes {
        b if b >= 1 << 30 => DANGER,
        b if b >= 100 << 20 => WARN,
        _ => MUTED,
    }
}

/// Red above 90% full, gold above 75%, teal otherwise.
pub fn usage_color(fraction_used: f32) -> Color32 {
    match fraction_used {
        f if f > 0.9 => DANGER,
        f if f > 0.75 => WARN,
        _ => ACCENT,
    }
}
