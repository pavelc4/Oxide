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
fn default_themes_use_ink_and_paper_action_colors() {
    let light =
        Palette::new(true).with_preferences(true, &crate::core::config::Appearance::default());
    let dark =
        Palette::new(false).with_preferences(false, &crate::core::config::Appearance::default());
    assert_eq!(light.primary, egui::Color32::BLACK);
    assert_eq!(light.on_primary, egui::Color32::WHITE);
    assert_eq!(dark.primary, egui::Color32::WHITE);
    assert_eq!(dark.on_primary, egui::Color32::BLACK);
    assert!(contrast(light.outline, light.panel) >= 3.0);
    assert!(contrast(dark.outline, dark.panel) >= 3.0);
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
