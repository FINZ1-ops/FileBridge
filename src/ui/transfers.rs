use eframe::egui;

use crate::app::FileBridgeApp;

pub fn show(ui: &mut egui::Ui, app: &mut FileBridgeApp) {
    ui.heading("Transfer");
    ui.add_space(8.0);

    match &app.selected_file {
        Some(p) => ui.label(format!("File: {}", p.display())),
        None => ui.weak("Belum ada file dipilih (pilih di Dashboard)."),
    };

    ui.add_space(4.0);
    ui.label("Tujuan:");
    let mut any = false;
    for d in app.selected_devices() {
        any = true;
        ui.label(format!("  • {}  —  menunggu", d.ip));
    }
    if !any {
        ui.weak("Belum ada perangkat dipilih.");
    }

    ui.add_space(12.0);
    ui.weak("Progres, kecepatan, dan status per perangkat akan hadir di Phase 3.");
}
