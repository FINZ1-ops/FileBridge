// Sembunyikan jendela konsol pada build release di Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod integrity;
mod network;
mod transfer;
mod ui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "FileBridge",
        options,
        Box::new(|cc| Ok(Box::new(app::FileBridgeApp::new(cc)))),
    )
}
