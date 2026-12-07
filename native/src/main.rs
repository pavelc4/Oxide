#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../src-tauri/icons/128x128.png"))?;
    eframe::run_native(
        "com.oxide.prjkt",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_title("Oxide")
                .with_inner_size([1180.0, 800.0])
                .with_min_inner_size([640.0, 480.0])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(oxide_native::app::OxideApp::new(&cc.egui_ctx)?))),
    )?;
    Ok(())
}
