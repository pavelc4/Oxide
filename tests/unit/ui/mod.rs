use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn navigation_activates_real_destinations_in_both_themes() {
    for light in [false, true] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1180.0, 800.0))
            .build_ui_state(
                |ui, (view, state): &mut (View, AppState)| {
                    if !ui.ctx().data(|data| {
                        data.get_temp::<bool>(egui::Id::unique("fonts-ready"))
                            .unwrap_or(false)
                    }) {
                        theme::install(ui.ctx());
                        ui.ctx().data_mut(|data| {
                            data.insert_temp(egui::Id::unique("fonts-ready"), true)
                        });
                    }
                    Palette::new(view.light).apply(ui.ctx(), view.light);
                    view.show(ui, state);
                },
                (
                    View {
                        light,
                        ..View::default()
                    },
                    AppState::default(),
                ),
            );
        harness.run();
        for page in Page::ALL {
            harness
                .get_by_role_and_label(egui::Role::Button, page.title())
                .click();
            harness.run();
            assert_eq!(harness.state().0.page, page);
        }
        harness.check_accessibility();
    }
}
