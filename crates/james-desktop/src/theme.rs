//! James's look: Vers3Dynamics teal on a quiet dark or light background, a
//! high-contrast variant of each, adjustable text size and reduced motion.
//! Text colours meet WCAG AA contrast (4.5:1) against their backgrounds; the
//! high-contrast themes aim for AAA (7:1).
use crate::session::{Preferences, ThemeChoice};
use eframe::egui::{
    self, Color32, FontFamily, FontId, Stroke, TextStyle, Visuals, style::ScrollAnimation,
};

/// The brand teal, used on dark backgrounds.
pub const TEAL: Color32 = Color32::from_rgb(62, 193, 178);
/// A deeper teal that keeps 6:1 contrast on white.
const TEAL_DEEP: Color32 = Color32::from_rgb(11, 110, 102);

struct Palette {
    dark: bool,
    panel: Color32,
    window: Color32,
    field: Color32,
    faint: Color32,
    text: Color32,
    /// Emphasis and headings: brighter (dark) or darker (light) than text,
    /// because the bundled font has no bold face.
    strong: Color32,
    accent: Color32,
    on_accent: Color32,
    warn: Color32,
    error: Color32,
    stroke: Color32,
    stroke_width: f32,
}

fn palette(dark: bool, high_contrast: bool) -> Palette {
    match (dark, high_contrast) {
        (true, false) => Palette {
            dark,
            panel: Color32::from_rgb(16, 20, 27),
            window: Color32::from_rgb(24, 30, 40),
            field: Color32::from_rgb(13, 17, 23),
            faint: Color32::from_rgb(33, 41, 53),
            text: Color32::from_rgb(215, 224, 235),
            strong: Color32::WHITE,
            accent: TEAL,
            on_accent: Color32::from_rgb(4, 20, 20),
            warn: Color32::from_rgb(242, 193, 78),
            error: Color32::from_rgb(255, 122, 122),
            stroke: Color32::from_rgb(58, 69, 83),
            stroke_width: 1.0,
        },
        (false, false) => Palette {
            dark,
            panel: Color32::from_rgb(244, 247, 247),
            window: Color32::WHITE,
            field: Color32::WHITE,
            faint: Color32::from_rgb(233, 239, 239),
            text: Color32::from_rgb(52, 66, 67),
            strong: Color32::BLACK,
            accent: TEAL_DEEP,
            on_accent: Color32::WHITE,
            warn: Color32::from_rgb(138, 83, 0),
            error: Color32::from_rgb(180, 35, 24),
            stroke: Color32::from_rgb(190, 204, 204),
            stroke_width: 1.0,
        },
        (true, true) => Palette {
            dark,
            panel: Color32::BLACK,
            window: Color32::BLACK,
            field: Color32::BLACK,
            faint: Color32::from_rgb(20, 20, 20),
            text: Color32::WHITE,
            strong: Color32::WHITE,
            accent: Color32::from_rgb(255, 212, 0),
            on_accent: Color32::BLACK,
            warn: Color32::from_rgb(255, 212, 0),
            error: Color32::from_rgb(255, 140, 140),
            stroke: Color32::WHITE,
            stroke_width: 2.0,
        },
        (false, true) => Palette {
            dark,
            panel: Color32::WHITE,
            window: Color32::WHITE,
            field: Color32::WHITE,
            faint: Color32::from_rgb(235, 235, 235),
            text: Color32::BLACK,
            strong: Color32::BLACK,
            accent: Color32::from_rgb(0, 51, 170),
            on_accent: Color32::WHITE,
            warn: Color32::from_rgb(110, 60, 0),
            error: Color32::from_rgb(150, 0, 0),
            stroke: Color32::BLACK,
            stroke_width: 2.0,
        },
    }
}

fn visuals(dark: bool, high_contrast: bool) -> Visuals {
    let p = palette(dark, high_contrast);
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(9);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    v.panel_fill = p.panel;
    v.window_fill = p.window;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.faint;
    v.code_bg_color = p.faint;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.override_text_color = high_contrast.then_some(p.text);
    v.selection.bg_fill = if high_contrast {
        p.accent
    } else {
        p.accent.gamma_multiply(0.45)
    };
    // Also the outline of a focused text box: thick enough to find at a glance.
    v.selection.stroke = Stroke::new(
        p.stroke_width + 1.0,
        if high_contrast { p.on_accent } else { p.text },
    );
    v.window_stroke = Stroke::new(p.stroke_width, p.stroke);
    for (widget, bg) in [
        (&mut v.widgets.noninteractive, p.panel),
        (&mut v.widgets.inactive, p.faint),
        (&mut v.widgets.hovered, p.faint),
        (&mut v.widgets.active, p.faint),
        (&mut v.widgets.open, p.faint),
    ] {
        widget.corner_radius = egui::CornerRadius::same(7);
        widget.fg_stroke.color = p.text;
        widget.bg_fill = bg;
        widget.weak_bg_fill = bg;
    }
    // egui's "strong" text uses the active widget colour.
    v.widgets.active.fg_stroke.color = p.strong;
    v.widgets.hovered.fg_stroke.color = p.strong;
    v.widgets.noninteractive.bg_stroke = Stroke::new(p.stroke_width, p.stroke);
    v.widgets.inactive.bg_stroke = Stroke::new(p.stroke_width, p.stroke);
    // A clearly visible ring shows where keyboard focus and the pointer are.
    v.widgets.hovered.bg_stroke = Stroke::new(p.stroke_width + 1.0, p.accent);
    v.widgets.active.bg_stroke = Stroke::new(p.stroke_width + 1.0, p.accent);
    v
}

/// Applies the person's display preferences. Call when they change.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true, prefs.high_contrast));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false, prefs.high_contrast));
    ctx.set_theme(match prefs.theme {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
    let reduce = prefs.reduce_motion;
    ctx.all_styles_mut(|style| {
        style.animation_time = if reduce { 0.0 } else { 1.0 / 12.0 };
        style.scroll_animation = if reduce {
            ScrollAnimation::none()
        } else {
            ScrollAnimation::default()
        };
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        // Larger targets are easier to hit with a mouse, touchpad or touch.
        style.spacing.interact_size.y = 26.0;
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(22.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(15.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(14.0, FontFamily::Monospace),
            ),
        ]
        .into();
    });
    ctx.set_zoom_factor(prefs.text_scale());
}

/// Use the same mark as the desktop icon. The texture lives with the UI.
pub fn wordmark(ui: &mut egui::Ui) {
    let id = egui::Id::new("brand-icon");
    let icon = ui.data(|data| data.get_temp::<egui::TextureHandle>(id));
    let icon = icon.or_else(|| {
        let pixels = crate::app_icon()?;
        let image = image::RgbaImage::from_raw(pixels.width, pixels.height, pixels.rgba)?;
        let side = (32.0 * ui.ctx().pixels_per_point())
            .round()
            .clamp(24.0, 128.0) as u32;
        let pixels =
            image::imageops::resize(&image, side, side, image::imageops::FilterType::Lanczos3);
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [side as usize, side as usize],
            pixels.as_raw(),
        );
        let texture = ui
            .ctx()
            .load_texture("James", image, egui::TextureOptions::LINEAR);
        ui.data_mut(|data| data.insert_temp(id, texture.clone()));
        Some(texture)
    });
    if let Some(icon) = icon {
        ui.add(egui::Image::new(&icon).fit_to_exact_size(egui::vec2(32.0, 32.0)));
    }
    ui.label(egui::RichText::new("James").size(22.0).strong());
}

/// The accent colour of the active theme.
pub fn accent(ui: &egui::Ui) -> Color32 {
    ui.visuals().hyperlink_color
}

/// Text that sits on an accent-coloured button.
pub fn on_accent(ui: &egui::Ui) -> Color32 {
    let accent = accent(ui);
    let [r, g, b, _] = accent.to_array();
    // Relative brightness decides between near-black and white text.
    if 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b) > 140.0 {
        Color32::from_rgb(4, 20, 20)
    } else {
        Color32::WHITE
    }
}

/// The one button on a screen that moves the person forward.
pub fn primary(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.to_owned())
            .strong()
            .color(on_accent(ui)),
    )
    .fill(accent(ui))
    .stroke(Stroke::NONE)
}

/// A button for stopping or deleting: clearly marked, never the default.
pub fn danger(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.to_owned())
            .strong()
            .color(ui.visuals().error_fg_color),
    )
    .stroke(Stroke::new(1.5_f32, ui.visuals().error_fg_color))
}

/// Shows that work is in progress: a spinner, or plain text when motion is reduced.
pub fn busy(ui: &mut egui::Ui, reduce_motion: bool) {
    if reduce_motion {
        ui.label("…");
    } else {
        ui.spinner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance.
    fn luminance(c: Color32) -> f32 {
        let channel = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let [r, g, b, _] = c.to_array();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_theme_keeps_text_readable() {
        for dark in [true, false] {
            for high in [false, true] {
                let p = palette(dark, high);
                let floor = if high { 7.0 } else { 4.5 };
                for (name, fg, bg) in [
                    ("text on panel", p.text, p.panel),
                    ("emphasis on panel", p.strong, p.panel),
                    ("text on field", p.text, p.field),
                    ("accent on panel", p.accent, p.panel),
                    ("warning on panel", p.warn, p.panel),
                    ("error on panel", p.error, p.panel),
                    ("button text on accent", p.on_accent, p.accent),
                ] {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= floor,
                        "{name} is {ratio:.2}:1 (dark {dark}, high contrast {high})"
                    );
                }
            }
        }
    }
}
