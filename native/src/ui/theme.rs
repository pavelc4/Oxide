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
                background: rgb(0xfff8f5),
                panel: rgb(0xfceee6),
                elevated: rgb(0xf0e1d7),
                text: rgb(0x221a15),
                muted: rgb(0x52443c),
                primary: rgb(0x1a5fb4),
                on_primary: Color32::WHITE,
                error: rgb(0xba1a1a),
                outline: rgb(0x85746b),
                card_radius: 28,
                button_radius: 16,
                mono_size: 14.0,
            }
        } else {
            Self {
                background: rgb(0x0f0a08),
                panel: rgb(0x221914),
                elevated: rgb(0x3b2d25),
                text: rgb(0xefe0d9),
                muted: rgb(0xd7c2b8),
                primary: rgb(0xffb784),
                on_primary: rgb(0x2b1709),
                error: rgb(0xffb4ab),
                outline: rgb(0x9f8c85),
                card_radius: 28,
                button_radius: 16,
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
            self.primary = rgb(color);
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
mod tests {
    use super::*;

    #[test]
    fn both_theme_text_and_action_pairs_meet_aa_contrast() {
        for light in [false, true] {
            let p = Palette::new(light);
            for (text, background) in [
                (p.text, p.background),
                (p.text, p.panel),
                (p.muted, p.elevated),
                (p.on_primary, p.primary),
                (p.error, p.panel),
            ] {
                let (a, b) = (luminance(text), luminance(background));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "light={light}, contrast={ratio}");
            }
        }
    }

    #[test]
    fn selected_controls_use_on_primary_text_instead_of_global_override() {
        for light in [false, true] {
            let ctx = egui::Context::default();
            let p = Palette::new(light);
            p.apply(&ctx, light);
            let style = ctx.global_style();
            assert!(style.visuals.override_text_color.is_none());
            assert_eq!(style.visuals.selection.stroke.color, p.on_primary);
            assert_eq!(style.visuals.widgets.noninteractive.fg_stroke.color, p.text);
        }
    }

    #[test]
    fn seed_choices_keep_action_text_readable_including_oled() {
        for light in [false, true] {
            for seed in [
                "#ffb784", "#f43f5e", "#34d399", "#38bdf8", "#c084fc", "#000000", "#ffffff",
            ] {
                let appearance = crate::core::config::Appearance {
                    seed: seed.into(),
                    oled: true,
                    ..Default::default()
                };
                let p = Palette::new(light).with_preferences(light, &appearance);
                let a = luminance(p.primary);
                let b = luminance(p.on_primary);
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
                assert!(contrast(p.primary, p.panel) >= 4.5);
            }
        }
    }
}
