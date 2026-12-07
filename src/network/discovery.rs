//! Discovery perangkat di LAN.
//!
//! Metode: memindai subnet /24 milik komputer ini dengan koneksi TCP ke port SMB (445).
//! Komputer yang membuka port 445 dianggap kandidat tujuan. Cara ini tidak butuh
//! aplikasi client di komputer tujuan, sesuai ruang lingkup proyek.
//! Bila jaringan memblokir scan, pengguna dapat menambah IP secara manual.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceSource {
    Scan,
    Manual,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub ip: Ipv4Addr,
    pub source: DeviceSource,
    pub selected: bool,
    pub smb_open: bool,
    pub name: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DeviceFilter {
    Semua,
    SmbTerbuka,
    SmbTertutup,
}

impl DeviceFilter {
    pub fn cocok(self, d: &Device) -> bool {
        match self {
            DeviceFilter::Semua => true,
            DeviceFilter::SmbTerbuka => d.smb_open,
            DeviceFilter::SmbTertutup => !d.smb_open,
        }
    }
}

pub enum DiscoveryEvent {
    Found(Ipv4Addr),
    Progress { done: usize, total: usize },
    Finished,
}

/// Mencari alamat IPv4 lokal. Soket UDP "connect" tidak mengirim paket apa pun;
/// ia hanya meminta OS memilih antarmuka keluar.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

/// Memeriksa apakah `ip:port` menerima koneksi TCP.
pub fn probe(ip: Ipv4Addr, port: u16, timeout: Duration) -> bool {
    TcpStream::connect_timeout(&SocketAddr::from((ip, port)), timeout).is_ok()
}

/// Memindai host 1..=254 pada subnet /24 dari `local`, memakai beberapa thread.
/// Hasil dikirim lewat `tx`; `notify` dipanggil agar UI digambar ulang.
pub fn scan_subnet(
    local: Ipv4Addr,
    port: u16,
    timeout: Duration,
    threads: usize,
    tx: Sender<DiscoveryEvent>,
    notify: impl Fn() + Send + Sync + 'static,
) {
    let [a, b, c, _] = local.octets();
    let total = 254usize;
    let next = Arc::new(AtomicUsize::new(1));
    let done = Arc::new(AtomicUsize::new(0));
    let notify = Arc::new(notify);
    let workers = threads.clamp(1, 254);

    let handles: Vec<_> = (0..workers)
        .map(|_| {
            let (next, done, tx, notify) = (next.clone(), done.clone(), tx.clone(), notify.clone());
            thread::spawn(move || {
                loop {
                    let host = next.fetch_add(1, Ordering::Relaxed);
                    if host > total {
                        break;
                    }
                    let ip = Ipv4Addr::new(a, b, c, host as u8);
                    if ip != local && probe(ip, port, timeout) {
                        let _ = tx.send(DiscoveryEvent::Found(ip));
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = tx.send(DiscoveryEvent::Progress { done: d, total });
                    notify();
                }
            })
        })
        .collect();

    thread::spawn(move || {
        for h in handles {
            let _ = h.join();
        }
        let _ = tx.send(DiscoveryEvent::Finished);
        notify();
    });
}

/// Mengurai input IP manual dari pengguna.
pub fn parse_ip(input: &str) -> Result<Ipv4Addr, String> {
    input
        .trim()
        .parse::<Ipv4Addr>()
        .map_err(|_| "Format IP tidak valid (contoh: 192.168.1.20)".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parse_ip_accepts_valid_and_rejects_invalid() {
        assert_eq!(parse_ip(" 192.168.1.20 ").unwrap(), Ipv4Addr::new(192, 168, 1, 20));
        assert!(parse_ip("192.168.1").is_err());
        assert!(parse_ip("abc").is_err());
    }

    #[test]
    fn probe_detects_open_and_closed_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = Duration::from_millis(500);
        assert!(probe(Ipv4Addr::LOCALHOST, port, t));
        drop(listener);
        assert!(!probe(Ipv4Addr::LOCALHOST, port, t));
    }

    fn perangkat(smb_open: bool) -> Device {
        Device {
            ip: Ipv4Addr::new(192, 168, 111, 6),
            source: DeviceSource::Scan,
            selected: false,
            smb_open,
            name: None,
        }
    }

    #[test]
    fn filter_semua_menampilkan_semuanya(){
        assert!(DeviceFilter::Semua.cocok(&perangkat(true)));
        assert!(DeviceFilter::Semua.cocok(&perangkat(false)));
    }

    #[test]
    fn filter_smb_terbuka(){
        assert!(DeviceFilter::SmbTerbuka.cocok(&perangkat(true)));
        assert!(!DeviceFilter::SmbTerbuka.cocok(&perangkat(false)));
    }
    
    #[test]
    fn filter_smb_tertutup(){
        assert!(!DeviceFilter::SmbTertutup.cocok(&perangkat(true)));
        assert!(DeviceFilter::SmbTertutup.cocok(&perangkat(false)));
    }
}
