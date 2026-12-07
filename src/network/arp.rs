//! Membaca tabel ARP Windows (hasil `arp -a`) untuk mengetahui perangkat yang
//! hidup di jaringan, termasuk yang port SMB-nya tertutup.

use std::{net::Ipv4Addr, process::Command};

/// Mengambil daftar IP perangkat dari teks hasil `arp -a`,
/// hanya dari bagian "Interface" milik `iface_ip`.

pub fn parse_arp(output: &str, iface_ip: Ipv4Addr) -> Vec<Ipv4Addr> {
    let mut hasil = Vec::new();
    // Apakah baris yang sedang dibaca berada di bagian "Interface" milik iface_ip?
    let mut di_bagian_ini = false;

    for line in output.lines() {
        let line = line.trim();

        // Baris judul bagian, misalnya "Interface: 192.168.111.15 --- 0x8".
        if line.contains("---") {
            // TODO 1: ambil IP pertama di baris ini (petunjuk: split_whitespace + parse)
            //         lalu isi di_bagian_ini = true bila sama dengan iface_ip.
            let first_ip = line.split_whitespace().find_map(|w| w.parse::<Ipv4Addr>().ok());
            di_bagian_ini = first_ip == Some(iface_ip);
            continue;
        }

        // Baris di bagian interface lain tidak kita butuhkan.
        if !di_bagian_ini {
            continue;
        }

        // Baris perangkat: kata pertama IP, kata kedua alamat fisik (MAC).
        let mut kata = line.split_whitespace();
        let (Some(ip_teks), Some(mac)) = (kata.next(), kata.next()) else {
            continue;
        };

        // TODO 2: ubah ip_teks menjadi Ipv4Addr. Kalau gagal (misalnya baris judul
        //         "Internet Address"), lewati baris ini dengan `continue`.
        let Ok(ip) = ip_teks.parse::<Ipv4Addr>() else {
            continue;
        };

        // TODO 3: lewati bila MAC-nya "ff-ff-ff-ff-ff-ff" (broadcast), "00-00-00-00-00-00"
        //         (tidak lengkap), atau diawali "01-00-5e" (multicast). Bandingkan huruf
        //         kecil saja (mac.to_ascii_lowercase()).
        let mac = mac.to_ascii_lowercase();
        if mac == "ff-ff-ff-ff-ff-ff" || mac == "00-00-00-00-00-00" || mac.starts_with("01-00-5e") {
            continue;
        }

        hasil.push(ip);
    }

    hasil
}

/// Menjalankan `arp -a` dan mengembalikan IP perangkat yang hidup pada adapter `iface_ip`.
/// Bila perintahnya gagal dijalankan, hasilnya kosong (fitur ini hanya pelengkap).
pub fn read_arp_table(iface_ip: Ipv4Addr) -> Vec<Ipv4Addr> {
    let mut cmd = Command::new("arp");
    cmd.arg("-a");

    // Tanpa ini, build release memunculkan jendela hitam sekilas setiap kali dijalankan.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    match cmd.output() {
        Ok(out) => parse_arp(&String::from_utf8_lossy(&out.stdout), iface_ip),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const REAL: &str = "
    Interface: 192.168.111.15 --- 0x8
  Internet Address      Physical Address      Type
  192.168.111.1         d4-ca-6d-55-25-93     dynamic
  192.168.111.6         4c-72-b9-41-e2-16     dynamic
  192.168.111.8         78-20-51-44-02-dd     dynamic
  192.168.111.255       ff-ff-ff-ff-ff-ff     static
  224.0.0.22            01-00-5e-00-00-16     static
  239.255.255.250       01-00-5e-7f-ff-fa     static
  255.255.255.255       ff-ff-ff-ff-ff-ff     static
    ";

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    #[test]
    fn real_output(){
        assert_eq!(
         parse_arp(REAL, ip("192.168.111.15")),
          vec![ip("192.168.111.1"), ip("192.168.111.6"), ip("192.168.111.8")]
        );
    }

        #[test]
        fn indonesian_windows() {
            let id = "
    Antarmuka: 192.168.111.15 --- 0x8
        Alamat Internet       Alamat Fisik          Jenis
        192.168.111.6         4c-72-b9-41-e2-16     dinamis
        192.168.111.255       ff-ff-ff-ff-ff-ff     statis
        224.0.0.22            01-00-5e-00-00-16     statis
    ";

            assert_eq!(parse_arp(id, ip("192.168.111.15")), vec![ip("192.168.111.6")]);
        
        }

        #[test]
    fn only_selected_interface() {
            let two = "
    Interface: 192.168.111.15 --- 0x8
      192.168.111.6         4c-72-b9-41-e2-16     dynamic

    Interface: 192.168.1.13 --- 0x4
      192.168.1.20          aa-bb-cc-dd-ee-ff     dynamic
    ";
        assert_eq!(parse_arp(two, ip("192.168.1.13")), vec![ip("192.168.1.20")]);
        assert_eq!(parse_arp(two, ip("192.168.111.15")), vec![ip("192.168.111.6")]);
    }

        #[test]
        fn skips_incomplete_entries() {
            let inc = "
    Interface: 192.168.111.15 --- 0x8
      192.168.111.9         00-00-00-00-00-00     invalid
      192.168.111.6         4c-72-b9-41-e2-16     dynamic
    ";
            assert_eq!(parse_arp(inc, ip("192.168.111.15")), vec![ip("192.168.111.6")]);
        }

    #[test]
    fn empty_input(){
        assert!(parse_arp("", ip("192.168.111.15")).is_empty());
    }
}