//! Daftar adapter jaringan (kartu LAN / Wi-Fi) milik komputer ini.
//!
//! Kenapa perlu? Scan hanya boleh berjalan di jaringan yang kita maksud.
//! Di lab, itu kabel Ethernet ke switch. Di rumah, komputer hanya punya Wi-Fi,
//! dan scan lewat Wi-Fi akan menangkap perangkat keluarga.

use std::net::Ipv4Addr;

use netdev::interface::types::InterfaceType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterKind {
    Ethernet,
    WiFi,
    Other,
}

#[derive(Clone, Debug)]
pub struct Adapter {
    /// Pengenal tetap dari sistem operasi. Inilah yang disimpan di settings.toml.
    pub id: String,
    /// Nama yang ramah dibaca, misalnya "Ethernet" atau "Wi-Fi".
    pub label: String,
    pub ip: Ipv4Addr,
    pub kind: AdapterKind,
    /// false untuk adapter virtual (VirtualBox, VMware, Hyper-V, dsb).
    pub physical: bool,
}

impl Adapter {
    /// Teks yang tampil di dropdown, misalnya "Ethernet - 192.168.1.5 [Ethernet]".
    pub fn display(&self) -> String {
        let kind = match self.kind {
            AdapterKind::Ethernet => "Ethernet",
            AdapterKind::WiFi => "Wi-Fi",
            AdapterKind::Other => "Lainnya",
        };
        let virt = if self.physical { "" } else { ", virtual" };
        format!("{} - {} [{kind}{virt}]", self.label, self.ip)
    }
}

pub fn classify(t: &InterfaceType) -> AdapterKind {
    match t {
        InterfaceType::Ethernet
        | InterfaceType::Ethernet3Megabit
        | InterfaceType::FastEthernetT
        | InterfaceType::FastEthernetFx
        | InterfaceType::GigabitEthernet => AdapterKind::Ethernet,
        InterfaceType::Wireless80211 => AdapterKind::WiFi,
        _ => AdapterKind::Other,
    }
}

/// Alamat yang masuk akal untuk dipindai. 169.254.x.x (link-local) muncul saat
/// kabel terpasang tetapi tidak ada DHCP, jadi tidak berguna untuk scan.
pub fn usable_ipv4(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local()
}

/// Mengambil semua adapter yang aktif dan punya alamat IPv4 yang dapat dipakai.
/// Ethernet ditaruh paling atas.
pub fn list_adapters() -> Vec<Adapter> {
    let mut out: Vec<Adapter> = netdev::get_interfaces()
        .into_iter()
        .filter(|i| i.is_up() && !i.is_loopback())
        .filter_map(|i| {
            let ip = i.ipv4.iter().map(|n| n.addr()).find(|ip| usable_ipv4(*ip))?;
            Some(Adapter {
                label: i.friendly_name.clone().unwrap_or_else(|| i.name.clone()),
                kind: classify(&i.if_type),
                physical: i.is_physical(),
                id: i.name,
                ip,
            })
        })
        .collect();
    out.sort_by_key(|a| (a.kind != AdapterKind::Ethernet, a.label.clone()));
    out
}

/// Memilih adapter awal.
///
/// Urutan: (1) adapter yang terakhir dipilih pengguna (jika masih ada),
/// (2) Ethernet fisik pertama. Selain itu `None`, dan pengguna harus memilih sendiri.
///
/// Wi-Fi sengaja TIDAK dipilih otomatis: aplikasi ini ditujukan untuk kabel LAN
/// di lab, dan scan Wi-Fi rumah akan menangkap perangkat yang bukan tujuan.
pub fn pick_default(adapters: &[Adapter], saved_id: Option<&str>) -> Option<usize> {
    saved_id
        .and_then(|id| adapters.iter().position(|a| a.id == id))
        .or_else(|| {
            adapters
                .iter()
                .position(|a| a.kind == AdapterKind::Ethernet && a.physical)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(id: &str, kind: AdapterKind, physical: bool) -> Adapter {
        Adapter {
            id: id.to_string(),
            label: id.to_string(),
            ip: Ipv4Addr::new(192, 168, 1, 10),
            kind,
            physical,
        }
    }

    #[test]
    fn classify_maps_types() {
        assert_eq!(classify(&InterfaceType::Ethernet), AdapterKind::Ethernet);
        assert_eq!(classify(&InterfaceType::GigabitEthernet), AdapterKind::Ethernet);
        assert_eq!(classify(&InterfaceType::Wireless80211), AdapterKind::WiFi);
        assert_eq!(classify(&InterfaceType::Loopback), AdapterKind::Other);
    }

    #[test]
    fn usable_ipv4_rejects_special_addresses() {
        assert!(usable_ipv4(Ipv4Addr::new(192, 168, 1, 10)));
        assert!(!usable_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(!usable_ipv4(Ipv4Addr::new(169, 254, 3, 4)));
        assert!(!usable_ipv4(Ipv4Addr::UNSPECIFIED));
    }

    #[test]
    fn default_prefers_physical_ethernet() {
        let list = [
            adapter("wifi", AdapterKind::WiFi, true),
            adapter("vbox", AdapterKind::Ethernet, false),
            adapter("eth", AdapterKind::Ethernet, true),
        ];
        assert_eq!(pick_default(&list, None), Some(2));
    }

    #[test]
    fn default_does_not_autoselect_wifi() {
        let list = [adapter("wifi", AdapterKind::WiFi, true)];
        assert_eq!(pick_default(&list, None), None);
    }

    #[test]
    fn saved_choice_wins_over_ethernet() {
        let list = [
            adapter("eth", AdapterKind::Ethernet, true),
            adapter("wifi", AdapterKind::WiFi, true),
        ];
        assert_eq!(pick_default(&list, Some("wifi")), Some(1));
    }

    #[test]
    fn unknown_saved_choice_falls_back() {
        let list = [adapter("eth", AdapterKind::Ethernet, true)];
        assert_eq!(pick_default(&list, Some("hilang")), Some(0));
    }

    #[test]
    fn list_adapters_does_not_panic() {
        // Hasilnya bergantung pada komputer, jadi hanya memastikan tidak crash
        // dan semua alamatnya layak dipindai.
        for a in list_adapters() {
            assert!(usable_ipv4(a.ip));
        }
    }
}