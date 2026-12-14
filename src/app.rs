use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};

use eframe::egui;

use crate::{
    config::Settings,
    network::{
        adapters::{self, Adapter},
        arp,
        discovery::{self, Device, DeviceFilter, DeviceSource, DiscoveryEvent},
        names,
    },
    transfer::{
        runner::{self, Tujuan},
        smb,
        status::TransferStatus,
    },
    ui,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Devices,
    Transfers,
}

pub struct ScanState {
    rx: Receiver<DiscoveryEvent>,
    pub done: usize,
    pub total: usize,
    pub iface_ip: Ipv4Addr,
}

pub struct FileBridgeApp {
    pub tab: Tab,
    pub settings: Settings,
    pub adapters: Vec<Adapter>,
    pub adapter_idx: Option<usize>,
    pub devices: Vec<Device>,
    pub selected_file: Option<PathBuf>,
    pub manual_ip: String,
    pub manual_error: Option<String>,
    pub scan: Option<ScanState>,
    pub status: String,
    pub hostname: String,
    pub names_rx: Option<Receiver<(Ipv4Addr, String)>>,
    pub transfers: Vec<(Ipv4Addr, TransferStatus)>,
    pub transfer_rx: Option<Receiver<(Ipv4Addr, TransferStatus)>>,
    pub filter: DeviceFilter,
}

impl FileBridgeApp {
    pub fn new(_cc: &eframe::CreationContext<'_>)-> Self { 
        let hostname = dns_lookup::get_hostname().unwrap_or_else(|_| "Komputer ini".to_string());
        let settings = Settings::load();
        let adapters = adapters::list_adapters();
        let adapter_idx = adapters::pick_default(&adapters, settings.adapter.as_deref());
        let status = match adapter_idx {
            Some(i) => format!("Siap. Adapter: {}", adapters[i].label),
            None => "Siap. Tidak ada adapter Ethernet aktif, pilih adapter di tab Perangkat.".to_string(),
        };
    Self {
            tab: Tab::Dashboard,
            settings,
            adapters,
            adapter_idx,
            devices: Vec::new(),
            selected_file: None,
            manual_ip: String::new(),
            manual_error: None,
            scan: None,
            status,
            hostname,
            names_rx: None,
            transfers: Vec::new(),
            transfer_rx: None,
            filter: DeviceFilter::Semua,
        }
    }

    /// Membaca ulang daftar adapter (misalnya setelah kabel LAN dicolok).
    pub fn refresh_adapters(&mut self) {
        let current = self.adapter_idx.and_then(|i| self.adapters.get(i)).map(|a| a.id.clone());
        self.adapters = adapters::list_adapters();
        let wanted = current.as_deref().or(self.settings.adapter.as_deref());
        self.adapter_idx = adapters::pick_default(&self.adapters, wanted);
    }

    /// Dipanggil saat pengguna memilih adapter; pilihannya disimpan ke settings.toml.
    pub fn select_adapter(&mut self, idx: usize) {
        self.adapter_idx = Some(idx);
        self.settings.adapter = Some(self.adapters[idx].id.clone());
        if let Err(e) = self.settings.save() {
            self.status = format!("Gagal menyimpan pengaturan: {e}");
        }
    }

    pub fn selected_devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| d.selected)
    }

    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        let Some(adapter) = self.adapter_idx.and_then(|i| self.adapters.get(i)).cloned() else {
            self.status = "Pilih adapter jaringan dulu (tab Perangkat).".to_string();
            return;
        };
        let local = adapter.ip;
        // Hasil scan sebelumnya diganti, tetapi perangkat manual dipertahankan.
        self.devices.retain(|d| d.source == DeviceSource::Manual);

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        discovery::scan_subnet(
            local,
            self.settings.smb_port,
            Duration::from_millis(self.settings.scan_timeout_ms),
            self.settings.scan_threads,
            tx,
            move || ctx.request_repaint(),
        );
        self.scan = Some(ScanState { rx, done: 0, total: 254, iface_ip: local });
        self.status = format!("Memindai subnet {}.{}.{}.0/24 ...", local.octets()[0], local.octets()[1], local.octets()[2]);
    }

    pub fn add_manual(&mut self) {
        match discovery::parse_ip(&self.manual_ip) {
            Ok(ip) => {
                self.manual_error = None;
                if let Some(existing) = self.devices.iter_mut().find(|d| d.ip == ip) {
                    existing.selected = true;
                } else {
                    self.devices.push(Device { ip, source: DeviceSource::Manual, selected: true, smb_open: true, name:None});
                    self.devices.sort_by_key(|d| d.ip);
                }
                self.manual_ip.clear();
            }
            Err(e) => self.manual_error = Some(e),
        }
    }

    pub fn start_transfer(&mut self, ctx: &egui::Context) {
        if self.transfer_rx.is_some() {
            return;
        }
        let Some(file) = self.selected_file.clone() else {
            self.status = "Pilih file dulu (tab Dashboard).".to_string();
            return;
        };
        let tujuan: Vec<Tujuan> = self
            .selected_devices()
            .map(|d| Tujuan { ip: d.ip, folder: smb::unc_path(d.ip, &self.settings.share_name) })
            .collect();
        if tujuan.is_empty() {
            self.status = "Centang minimal satu perangkat tujuan (tab Perangkat).".to_string();
            return;
        }

        self.transfers = tujuan.iter().map(|t| (t.ip, TransferStatus::Menunggu)).collect();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        runner::kirim_ke_semua(
            &file,
            tujuan,
            self.settings.max_concurrency,
            self.settings.verifikasi_hash,
            tx,
            move || ctx.request_repaint(),
        );
        self.transfer_rx = Some(rx);
        self.status = format!("Mengirim ke {} perangkat ...", self.transfers.len());
    }

    fn poll_transfers(&mut self) {
        let Some(rx) = &self.transfer_rx else { return };
        loop {
            match rx.try_recv() {
                Ok((ip, status)) => {
                    if let Some(entry) = self.transfers.iter_mut().find(|(i, _)| *i == ip) {
                        entry.1 = status;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.transfer_rx = None;
                    let gagal = self.transfers.iter()
                        .filter(|(_, s)| matches!(s, TransferStatus::Gagal(_)))
                        .count();
                    self.status = format!(
                        "Transfer selesai. {} berhasil, {} gagal.",
                        self.transfers.len() - gagal, gagal
                    );
                    break;
                }
            }
        }
    }

        /// Mencari nama semua perangkat yang belum bernama, di beberapa thread latar belakang.
    fn start_name_lookup(&mut self, ctx: &egui::Context) {
        let ips: Vec<Ipv4Addr> = self.devices.iter().filter(|d| d.name.is_none()).map(|d| d.ip).collect();
        if ips.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ips = Arc::new(ips);
        let next = Arc::new(AtomicUsize::new(0));
        for _ in 0..ips.len().min(8) {
            let (ips, next, tx, ctx) = (ips.clone(), next.clone(), tx.clone(), ctx.clone());
            thread::spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&ip) = ips.get(i) else { break };
                    if let Some(name) = names::resolve_name(ip) {
                        let _ = tx.send((ip, name));
                        ctx.request_repaint();
                    }
                }
            });
        }
        self.names_rx = Some(rx);
    }

    /// Menerima nama yang sudah ditemukan dan menaruhnya di daftar perangkat.
    fn poll_names(&mut self) {
        let Some(rx) = &self.names_rx else { return };
        loop {
            match rx.try_recv() {
                Ok((ip, name)) => {
                    if let Some(d) = self.devices.iter_mut().find(|d| d.ip == ip) {
                        d.name = Some(name);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.names_rx = None;
                    break;
                }
            }
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let Some(scan) = &mut self.scan else { return };
        let mut finished = false;
        while let Ok(event) = scan.rx.try_recv() {
            match event {
                DiscoveryEvent::Found(ip) => {
                    if !self.devices.iter().any(|d| d.ip == ip) {
                        self.devices.push(Device { ip, source: DeviceSource::Scan, selected: false, smb_open: true, name:None});
                    }
                }
                DiscoveryEvent::Progress { done, total } => {
                    scan.done = done;
                    scan.total = total;
                }
                DiscoveryEvent::Finished => finished = true,
            }
        }
        if finished {
            let iface_ip = scan.iface_ip;
            self.scan = None;
            for ip in arp::read_arp_table(iface_ip){
                if !self.devices.iter().any(|d| d.ip == ip){
                    self.devices.push(Device { ip, source: DeviceSource::Scan, selected: false, smb_open: false, name:None });
                }
            }
            self.devices.sort_by_key(|d| d.ip);
            
            let siap = self.devices.iter().filter(|d| d.smb_open).count();
            let tertutup = self.devices.len() - siap;
            self.status = format!("Scan selesai: {siap} siap dikirim,{tertutup} SMB tertutup");
            self.start_name_lookup(ctx);
        }
    }
}

impl eframe::App for FileBridgeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan(ctx);
        self.poll_names();
        self.poll_transfers();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("nav").resizable(false).exact_size(160.0).show(ui, |ui| {
            ui.add_space(8.0);
            ui.heading("FileBridge");
            ui.separator();
            ui.selectable_value(&mut self.tab, Tab::Dashboard, "Dashboard");
            ui.selectable_value(&mut self.tab, Tab::Devices, "Perangkat");
            ui.selectable_value(&mut self.tab, Tab::Transfers, "Transfer");
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(scan) = &self.scan {
                    ui.add(egui::ProgressBar::new(scan.done as f32 / scan.total.max(1) as f32).desired_width(160.0));
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Dashboard => ui::dashboard::show(ui, self),
            Tab::Devices => ui::devices::show(ui, self),
            Tab::Transfers => ui::transfers::show(ui, self),
        });
    }
}