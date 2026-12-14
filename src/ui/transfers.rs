use eframe::egui;

use crate::app::FileBridgeApp;

pub fn show(ui: &mut egui::Ui, app: &mut FileBridgeApp) {
    ui.heading("Transfer");
    ui.add_space(8.0);

    match &app.selected_file {
        Some(p) => ui.label(format!("File: {}", p.display())),
        None => ui.weak("Belum ada file dipilih (pilih di Dashboard)."),
    };

    ui.horizontal(|ui| {
        ui.label("Nama folder share di komputer tujuan:");
        let resp = ui.add(egui::TextEdit::singleline(&mut app.settings.share_name).desired_width(160.0));
        if resp.changed() {
            let _ = app.settings.save();
        }
    });

    if ui.checkbox(&mut app.settings.verifikasi_hash,"Verifikasi hahs SHA-256 setelah penyalinan").changed(){
        let _ = app.settings.save();
    }

    ui.weak("Lebih aman, tapi file dibaca ulang sehingga transfer lebih lama.");

    ui.add_space(4.0);
    let sedang_kirim = app.transfer_rx.is_some();
    if ui.add_enabled(!sedang_kirim, egui::Button::new("Kirim")).clicked() {
        let ctx = ui.ctx().clone();
        app.start_transfer(&ctx);
    }

    ui.add_space(8.0);
    ui.separator();

    if app.transfers.is_empty() {
        ui.label("Tujuan:");
        let mut ada = false;
        for d in app.selected_devices() {
            ada = true;
            ui.label(format!("  - {}", d.ip));
        }
        if !ada {
            ui.weak("Belum ada perangkat dipilih.");
        }
        return;
    }

        egui::Grid::new("transfer_grid").striped(true).num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
        ui.strong("Perangkat");
        ui.strong("Status");
        ui.end_row();
        for (ip, status) in &app.transfers {
            ui.label(ip.to_string());
            ui.add(
                egui::ProgressBar::new(status.persen() as f32 / 100.0)
                    .desired_width(260.0)
                    .text(status.teks()),
            );
            ui.end_row();
        }
    });
}
