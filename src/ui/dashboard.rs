use eframe::egui;

use crate::app::{FileBridgeApp, Tab};

pub fn show(ui: &mut egui::Ui, app: &mut FileBridgeApp) {
    ui.heading("Dashboard");
    ui.add_space(8.0);

    ui.group(|ui| {
        ui.label("1. File yang akan didistribusikan");
        ui.horizontal(|ui| {
            if ui.button("Pilih file...").clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    app.selected_file = Some(path);
                }
            }
            match &app.selected_file {
                Some(p) => ui.label(p.display().to_string()),
                None => ui.weak("Belum ada file dipilih"),
            };
        });
    });

    ui.add_space(8.0);
    ui.group(|ui| {
        ui.label("2. Komputer tujuan");
        let total = app.devices.len();
        let selected = app.selected_devices().count();
        ui.label(format!("{total} perangkat terdaftar, {selected} dipilih"));
        if ui.button("Buka daftar perangkat").clicked() {
            app.tab = Tab::Devices;
        }
    });

    ui.add_space(8.0);
    ui.group(|ui| {
        ui.label("3. Kirim");
        ui.weak("Fitur transfer SMB akan hadir di Phase 3.");
    });
}
