//! Render the real UI without a desktop compositor or device operations.
use eframe::egui;
use egui_kittest::Harness;
use oxide_native::{
    device::types::{DeviceMode, DeviceState, DeviceSummary},
    state::AppState,
    ui::{self, Page, View},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .ok_or("Usage: capture_ui OUTPUT_DIRECTORY")?;
    std::fs::create_dir_all(&dir)?;
    for light in [false, true] {
        for page in Page::ALL {
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1180.0, 800.0))
                .with_context_setup(move |ctx| {
                    ui::theme::install(ctx);
                    ui::theme::Palette::new(light).apply(ctx, light);
                })
                .build_ui_state(
                    |root, (view, state): &mut (View, AppState)| {
                        view.show(root, state);
                    },
                    (
                        View {
                            page,
                            light,
                            ..View::default()
                        },
                        AppState::default(),
                    ),
                );
            harness.run();
            let path = std::path::Path::new(&dir).join(format!(
                "{}-{}.png",
                page.title(),
                if light { "light" } else { "dark" }
            ));
            harness.render()?.save(&path)?;
            println!("{}", path.display());
        }
    }
    let mut state = AppState::default();
    state.devices.push(DeviceSummary {
        serial: "UI TEST FIXTURE (not a real device)".into(),
        mode: DeviceMode::Adb,
        state: DeviceState::Device,
        model: None,
        sdk: None,
        battery: None,
    });
    state.select(Some(state.devices[0].serial.clone()));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 900.0))
        .with_context_setup(|ctx| {
            ui::theme::install(ctx);
            ui::theme::Palette::new(false).apply(ctx, false);
        })
        .build_ui_state(
            |root, (view, state): &mut (View, AppState)| {
                view.show(root, state);
            },
            (View::default(), state),
        );
    harness.run();
    harness
        .render()?
        .save(std::path::Path::new(&dir).join("Devices-artwork-fixture.png"))?;
    Ok(())
}
