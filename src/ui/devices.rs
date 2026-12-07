use eframe::egui;

use crate::{app::FileBridgeApp, network::discovery::{DeviceFilter, DeviceSource}};

pub fn show(ui: &mut egui::Ui, app: &mut FileBridgeApp) {
   ui.heading("Perangkat");
   ui.group(|ui| {
   ui.strong("Perangkat pengirim");
        match app.adapter_idx.and_then(|i| app.adapters.get(i)) {
            Some(a) => ui.label(format!("{}  -  {}", app.hostname, a.ip)),
            None => ui.weak(format!("{}  -  (adapter belum dipilih)", app.hostname)),
        };
    });
   ui.add_space(8.0);

   ui.horizontal(|ui| {
   ui.label("Adapter:");
        let current = app
            .adapter_idx
            .and_then(|i| app.adapters.get(i))
            .map(|a| a.display())
            .unwrap_or_else(|| "(pilih adapter)".to_string());
        let mut chosen = None;
        egui::ComboBox::from_id_salt("adapter_combo")
            .width(360.0)
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (i, a) in app.adapters.iter().enumerate() {
                    if ui.selectable_label(app.adapter_idx == Some(i), a.display()).clicked() {
                        chosen = Some(i);
                    }
                }
            });
        if let Some(i) = chosen {
            app.select_adapter(i);
        }
        if ui.button("Segarkan").clicked() {
            app.refresh_adapters();
        }
    });

    ui.add_space(4.0);

    ui.horizontal(|ui| {
        let scanning = app.scan.is_some();
        if ui.add_enabled(!scanning, egui::Button::new("Cari perangkat")).clicked() {
            let ctx = ui.ctx().clone();
            app.start_scan(&ctx);
        }
        ui.separator();
        ui.label("IP manual:");
        let resp = ui.add(egui::TextEdit::singleline(&mut app.manual_ip).desired_width(140.0).hint_text("192.168.1.20"));
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button("Tambah").clicked() || enter {
            app.add_manual();
        }
    });
    if let Some(err) = &app.manual_error {
        ui.colored_label(ui.visuals().error_fg_color, err);
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Tampilkan:");
        ui.selectable_value(&mut app.filter, DeviceFilter::Semua, "Semua");
        ui.selectable_value(&mut app.filter, DeviceFilter::SmbTerbuka, "SMB Terbuka");
        ui.selectable_value(&mut app.filter, DeviceFilter::SmbTertutup, "SMB Tertutup");
   
        let filter = app.filter; 
            app.devices.iter_mut().filter(|d| d.smb_open).for_each(|d| d.selected = true);
        if ui.button("Kosongkan pilihan").clicked() {
            app.devices.iter_mut().for_each(|d| d.selected = false);
        }
    });
    ui.separator();

    if app.devices.is_empty() {
        ui.weak("Belum ada perangkat. Klik \"Cari perangkat\" atau tambahkan IP manual.");
        return;
    }

    let mut remove = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("device_grid").striped(true).num_columns(5).spacing([24.0, 6.0]).show(ui, |ui| {
            ui.strong("Pilih");
            ui.strong("Alamat IP");
            ui.strong("Nama");
            ui.strong("Sumber");
            ui.strong("");
            ui.end_row();
            for (i, d) in app.devices.iter_mut().enumerate() {
                if !app.filter.cocok(d){
                    continue;
                }
                ui.add_enabled(d.smb_open, egui::Checkbox::new(&mut d.selected, ""));
                let ip_text = egui::RichText::new(d.ip.to_string());
                ui.label(if d.smb_open { ip_text } else { ip_text.weak() });
                ui.label(d.name.as_deref().unwrap_or("-"));
                ui.label(match (d.source, d.smb_open) {
                    (_, false) => "SMB tertutup",
                    (DeviceSource::Scan, true) => "Scan",
                    (DeviceSource::Manual, true) => "Manual",
                });
                if ui.small_button("Hapus").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    });
    if let Some(i) = remove {
        app.devices.remove(i);
    }
}
