//! Transfer ke folder SMB (Phase 3).
//!
//! Di Windows, share SMB dapat diakses langsung sebagai path UNC
//! (`\\192.168.1.10\Share`) lewat `std::fs`, tanpa library SMB tambahan.
//! Keputusan final akan diambil setelah diuji di jaringan sekolah.

use std::{net::Ipv4Addr, path::PathBuf};

/// Membentuk path UNC ke sebuah share di komputer tujuan.
pub fn unc_path(ip: Ipv4Addr, share: &str) -> PathBuf {
    PathBuf::from(format!(r"\\{ip}\{}", share.trim_matches(['\\', '/'])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_unc_path() {
        let p = unc_path(Ipv4Addr::new(192, 168, 1, 10), "Lab");
        assert_eq!(p.to_string_lossy(), r"\\192.168.1.10\Lab");
    }

    #[test]
    fn trims_slashes_in_share_name() {
        let p = unc_path(Ipv4Addr::new(10, 0, 0, 5), r"\Lab\");
        assert_eq!(p.to_string_lossy(), r"\\10.0.0.5\Lab");
    }
}
