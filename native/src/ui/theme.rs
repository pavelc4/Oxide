use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle};

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub elevated: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub error: Color32,
    pub outline: Color32,
    pub card_radius: u8,
    pub button_radius: u8,
    pub mono_size: f32,
}

impl Palette {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                background: rgb(0xf5f5f3),
                panel: rgb(0xffffff),
                elevated: rgb(0xe9e9e7),
                text: rgb(0x111111),
                muted: rgb(0x454545),
                primary: Color32::BLACK,
                on_primary: Color32::WHITE,
                error: rgb(0xb42318),
                outline: rgb(0x666666),
                card_radius: 14,
                button_radius: 10,
                mono_size: 14.0,
            }
        } else {
            Self {
                background: rgb(0x101010),
                panel: rgb(0x1c1c1c),
                elevated: rgb(0x2a2a2a),
                text: rgb(0xf5f5f5),
                muted: rgb(0xc6c6c6),
                primary: Color32::WHITE,
                on_primary: rgb(0x111111),
                error: rgb(0xffb4ab),
                outline: rgb(0x858585),
                card_radius: 14,
                button_radius: 10,
                mono_size: 14.0,
            }
        }
    }

    pub fn with_preferences(
        mut self,
        light: bool,
        preferences: &crate::core::config::Appearance,
    ) -> Self {
        (self.card_radius, self.button_radius) = preferences.corners.radii();
        self.mono_size = preferences.terminal_font_size.clamp(12, 16) as f32;
        if let Some(color) = preferences
            .seed
            .strip_prefix('#')
            .and_then(|value| u32::from_str_radix(value, 16).ok())
        {
            self.primary = if color == 0 {
                if light {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                }
            } else {
                rgb(color)
            };
        }
        if preferences.oled && !light {
            self.background = Color32::BLACK;
            self.panel = rgb(0x121212);
            self.elevated = rgb(0x242424);
        }
        let original = self.primary;
        for step in 0..=100 {
            let target = if light { 0.0 } else { 255.0 };
            let mix = |channel: u8| {
                (f32::from(channel) + (target - f32::from(channel)) * step as f32 / 100.0).round()
                    as u8
            };
            self.primary =
                Color32::from_rgb(mix(original.r()), mix(original.g()), mix(original.b()));
            if [self.background, self.panel, self.elevated]
                .iter()
                .all(|background| contrast(self.primary, *background) >= 4.5)
            {
                break;
            }
        }
        self.on_primary = if luminance(self.primary) > 0.179 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        self
    }

    pub fn apply(self, ctx: &egui::Context, light: bool) {
        let mut style = egui::Style {
            visuals: if light {
                egui::Visuals::light()
            } else {
                egui::Visuals::dark()
            },
            ..Default::default()
        };
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(25.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(self.mono_size));
        style.spacing.item_spacing = egui::vec2(10.0, 12.0);
        style.spacing.button_padding = egui::vec2(14.0, 10.0);
        style.spacing.interact_size.y = 40.0;
        style.animation_time = 0.0;
        style.visuals.override_text_color = None;
        style.visuals.weak_text_color = Some(self.muted);
        style.visuals.panel_fill = self.background;
        style.visuals.window_fill = self.panel;
        style.visuals.extreme_bg_color = self.panel;
        style.visuals.text_edit_bg_color = Some(self.elevated);
        style.visuals.faint_bg_color = self.elevated;
        style.visuals.selection.bg_fill = self.primary;
        style.visuals.selection.stroke = Stroke::new(1.0, self.on_primary);
        style.visuals.hyperlink_color = self.primary;
        style.visuals.error_fg_color = self.error;
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = self.button_radius.into();
            widget.fg_stroke = Stroke::new(1.0, self.text);
        }
        style.visuals.widgets.inactive.bg_fill = self.elevated;
        style.visuals.widgets.inactive.weak_bg_fill = self.elevated;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.outline);
        style.visuals.widgets.hovered.bg_fill = self.elevated;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.5, self.outline);
        style.visuals.widgets.active.bg_stroke = Stroke::new(2.0, self.outline);
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        ctx.set_global_style(style);
    }
}

fn luminance(c: Color32) -> f64 {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn rgb(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes, family) in [
        (
            "Roboto",
            include_bytes!("../../assets/fonts/Roboto.ttf").as_slice(),
            FontFamily::Proportional,
        ),
        (
            "JetBrains Mono",
            include_bytes!("../../assets/fonts/JetBrainsMono.ttf").as_slice(),
            FontFamily::Monospace,
        ),
        (
            "Material Icons",
            include_bytes!("../../assets/fonts/MaterialIconsOutlined.otf").as_slice(),
            FontFamily::Name("icons".into()),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
    }
    ctx.set_fonts(fonts);
    egui_extras::install_image_loaders(ctx);
}

pub fn icon(glyph: char) -> egui::RichText {
    egui::RichText::new(glyph).font(FontId::new(22.0, FontFamily::Name("icons".into())))
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme.rs"]
mod tests;
