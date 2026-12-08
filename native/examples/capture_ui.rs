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
                        view.palette().apply(root.ctx(), view.light);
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
    state.packages = vec![
        "com.example.fixture".into(),
        "com.example.other_fixture".into(),
    ];
    for page in [
        Page::Devices,
        Page::Apps,
        Page::Files,
        Page::Process,
        Page::Logcat,
        Page::Audit,
        Page::Settings,
        Page::Flasher,
    ] {
        for width in [640.0, 1180.0] {
            for light in [false, true] {
                let mut fixture = AppState::default();
                fixture.devices = state.devices.clone();
                fixture.select(state.selected.clone());
                fixture.packages = state.packages.clone();
                fixture.flash_plan = Some(oxide_native::fastboot::plan::FlashPlan {
                    folder: "/fixture/rom".into(),
                    entries: vec![oxide_native::fastboot::plan::FlashEntry {
                        partition: "boot".into(),
                        file_name: "boot.img".into(),
                        size: 12,
                    }],
                    total_size: 12,
                });
                fixture.config = Some(oxide_native::core::config::AppConfig {
                    theme: Some(if light { "light" } else { "dark" }.into()),
                    ..Default::default()
                });
                fixture.config_revision = 1;
                fixture.audit = vec![oxide_native::audit::log::AuditEntry {
                    timestamp: "1 (UI fixture)".into(),
                    operation: "fixture_only".into(),
                    serial: None,
                    details: "Succeeded".into(),
                }];
                fixture.logs = oxide_native::device::shell::logcat::parse_logcat_output(
                    "07-18 14:30:03.000 1 2 I Fixture: explicit UI test data",
                );
                fixture.processes = vec![oxide_native::device::perf::monitor::ProcessItem {
                    pid: 321,
                    user: "u0_a123".into(),
                    name: "com.example.fixture".into(),
                    cpu: 1.0,
                    mem: "1200 KB RSS".into(),
                }];
                fixture.files_path = Some("/sdcard".into());
                fixture.files = vec![oxide_native::device::file::explorer::FileEntry {
                    name: "fixture.txt".into(),
                    is_dir: false,
                    size: 12,
                    permissions: "100644".into(),
                    modified: 1,
                }];
                let mut harness = Harness::builder()
                    .with_size(egui::vec2(width, 1000.0))
                    .with_context_setup(move |ctx| {
                        ui::theme::install(ctx);
                        ui::theme::Palette::new(light).apply(ctx, light);
                    })
                    .build_ui_state(
                        |root, (view, state): &mut (View, AppState)| {
                            view.palette().apply(root.ctx(), view.light);
                            view.show(root, state);
                        },
                        (
                            View {
                                page,
                                light,
                                ..Default::default()
                            },
                            fixture,
                        ),
                    );
                harness.run();
                harness
                    .render()?
                    .save(std::path::Path::new(&dir).join(format!(
                        "{}-fixture-{width}-{}.png",
                        page.title(),
                        if light { "light" } else { "dark" }
                    )))?;
            }
        }
    }
    Ok(())
}
