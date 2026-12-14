//! Pengaturan aplikasi yang disimpan sebagai TOML.
//!
//! Catatan prinsip pengembangan: kredensial SMB TIDAK disimpan di sini
//! (tidak ada field password). Kredensial akan memakai Windows Credential
//! Manager pada Phase 3.

use std::{fs, io, path::PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Port SMB yang diperiksa saat discovery.
    pub smb_port: u16,
    /// Batas waktu koneksi per host saat scan (milidetik).
    pub scan_timeout_ms: u64,
    /// Jumlah thread yang dipakai saat scan subnet.
    pub scan_threads: usize,
    /// Jumlah transfer paralel maksimum (dipakai di Phase 3).
    pub max_concurrency: usize,
    /// Pengenal adapter jaringan yang terakhir dipilih (kosong = pilih otomatis Ethernet).
    pub adapter: Option<String>,
    pub share_name: String,

    pub verifikasi_hash: bool, 
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            smb_port: 445,
            scan_timeout_ms: 400,
            scan_threads: 64,
            max_concurrency: 4,
            adapter: None,
            share_name: "Share".to_string(),
            verifikasi_hash: true,
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        ProjectDirs::from("", "", "FileBridge").map(|d| d.config_dir().join("settings.toml"))
    }

    /// Memuat pengaturan; bila file tidak ada atau rusak, pakai nilai bawaan.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path().ok_or_else(|| io::Error::other("folder konfigurasi tidak ditemukan"))?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip() {
        let s = Settings::default();
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.smb_port, 445);
        assert_eq!(back.max_concurrency, 4);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let s: Settings = toml::from_str("smb_port = 4455").unwrap();
        assert_eq!(s.smb_port, 4455);
        assert_eq!(s.scan_timeout_ms, 400);
    }

        #[test]
    fn verifikasi_hash_bawaannya_menyala() {
        assert!(Settings::default().verifikasi_hash);
    }

    #[test]
    fn pengaturan_lama_tanpa_verifikasi_tetap_menyala() {
        let s: Settings = toml::from_str("smb_port = 445").unwrap();
        assert!(s.verifikasi_hash);
    }

    #[test]
    fn pilihan_verifikasi_dimatikan_tersimpan() {
        let s = Settings { verifikasi_hash: false, ..Settings::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(!back.verifikasi_hash);
    }
}
