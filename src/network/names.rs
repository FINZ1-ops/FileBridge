use std::net::{IpAddr, Ipv4Addr};

pub fn bersihkan_nama(mentah: &str, ip: Ipv4Addr) -> Option<String> {
    let nama = mentah.trim().trim_end_matches('.');
        if nama.parse::<Ipv4Addr>().is_ok(){
            return None;
        }

    let pendek = nama.split('.').next().unwrap_or("");

    if pendek.is_empty(){
        None
    }else{
        Some(pendek.to_string())
    }
}

pub fn resolve_name(ip: Ipv4Addr) -> Option<String> {
    let mentah = dns_lookup::lookup_addr(&IpAddr::V4(ip)).ok()?;
    bersihkan_nama(&mentah, ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip() -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 111, 9)
    }

    #[test]
    fn buang_akhiran_domain() {
        assert_eq!(bersihkan_nama("FINZZ28.lan", ip()), Some("FINZZ28".to_string()));
    }
    #[test]
    fn nama_tanpa_domain() {
        assert_eq!(bersihkan_nama("LAPTOP-AB12", ip()), Some("LAPTOP-AB12".to_string()));
    }
    #[test]
    fn domain_panjang() {
        assert_eq!(bersihkan_nama("host.example.co.id", ip()), Some("host".to_string()));
    }
    #[test]
    fn titik_di_akhir() {
        assert_eq!(bersihkan_nama("pc1.local.", ip()), Some("pc1".to_string()));
    }
    #[test]
    fn spasi_dibuang() {
        assert_eq!(bersihkan_nama("  pc2.lan  ", ip()), Some("pc2".to_string()));
    }
    #[test]
    fn kosong() {
        assert_eq!(bersihkan_nama("", ip()), None);
        assert_eq!(bersihkan_nama("   ", ip()), None);
    }
    #[test]
    fn hanya_ip() {
        assert_eq!(bersihkan_nama("192.168.111.9", ip()), None);
    }
    #[test]
    fn diawali_titik() {
        assert_eq!(bersihkan_nama(".lan", ip()), None);
    }
}