#[derive(Clone, Debug, PartialEq)]
pub enum TransferStatus {
    Menunggu,
    Menyalin {
        selesai: u64,
        total: u64
    },
    Memverifikasi,
    Selesai,
    Gagal(String),
    HashBeda,
}

impl TransferStatus {
        /// true bila transfer ini sudah tidak berjalan lagi (berhasil atau gagal).
    pub fn sudah_berakhir(&self) -> bool {
        matches!(self, TransferStatus::Selesai | TransferStatus::Gagal(_) | TransferStatus::HashBeda ) 
    }

    /// Teks untuk ditampilkan di UI: "Menunggu", "Menyalin 50%", "Selesai", "Gagal: ...".
    pub fn teks(&self) -> String {
        match self{            
            TransferStatus::Menunggu => "Menunggu".to_string(),
            TransferStatus::Menyalin {..}=> format!("Menyalin {}%", self.persen()),
            TransferStatus::Memverifikasi => "Memverifikasi".to_string(),
            TransferStatus::Selesai => "Selesai".to_string(),
            TransferStatus::Gagal(alasan) => format!("Gagal: {alasan}"),
            TransferStatus::HashBeda => "Gagal: hash tidak cocok".to_string(),
        }
    }

    /// Persentase 0 sampai 100 untuk progress bar.
    pub fn persen(&self) -> u8 {
        match self{            
            TransferStatus::Menunggu | TransferStatus::Gagal(_) | TransferStatus::HashBeda => 0,
            TransferStatus::Menyalin {selesai, total }=>{
                if *total == 0 {
                    0
                }else{
                    (*selesai as u128 * 100 / *total as u128) as u8
                }
            } ,
            TransferStatus::Memverifikasi => 100,
            TransferStatus::Selesai => 100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    fn menyalin(selesai: u64, total: u64) -> TransferStatus {
        TransferStatus::Menyalin {
            selesai,
            total
        }
    }

    #[test]
    fn berakhir_hanya_selesai_atau_gagal(){
        assert!(TransferStatus::Selesai.sudah_berakhir());
        assert!(TransferStatus::Gagal("x".to_string()).sudah_berakhir());
        assert!(!TransferStatus::Menunggu.sudah_berakhir());
        assert!(!menyalin(1, 2).sudah_berakhir());
    }

    #[test]
    fn teks_tiap_status() {
        assert_eq!(TransferStatus::Menunggu.teks(), "Menunggu");
        assert_eq!(menyalin(50, 100).teks(), "Menyalin 50%");
        assert_eq!(TransferStatus::Selesai.teks(), "Selesai");
        assert_eq!(TransferStatus::Gagal("disk penuh".to_string()).teks(), "Gagal: disk penuh");
    }

    #[test]
    fn persen_dasar() {
        assert_eq!(TransferStatus::Menunggu.persen(), 0);
        assert_eq!(menyalin(50, 100).persen(), 50);
        assert_eq!(TransferStatus::Selesai.persen(), 100);
        assert_eq!(TransferStatus::Gagal("x".to_string()).persen(), 0);
    }

    #[test]
    fn persen_dibulatkan_ke_bawah() {
        assert_eq!(menyalin(1, 3).persen(), 33);
        assert_eq!(menyalin(2, 3).persen(), 66);
    }

    #[test]
    fn persen_tidak_error_bila_total_nol() {
        assert_eq!(menyalin(0, 0).persen(), 0);
    }

    #[test]
    fn persen_aman_untuk_file_sangat_besar() {
        let sepuluh_gb: u64 = 10 * 1024 * 1024 * 1024;
        assert_eq!(menyalin(sepuluh_gb / 2, sepuluh_gb).persen(), 50);
    }

    #[test]
    fn status_verifikasi() {
        assert_eq!(TransferStatus::Memverifikasi.teks(), "Memverifikasi");
        assert_eq!(TransferStatus::Memverifikasi.persen(), 100);
        assert!(!TransferStatus::Memverifikasi.sudah_berakhir());

        assert_eq!(TransferStatus::HashBeda.teks(), "Gagal: hash tidak cocok");
        assert_eq!(TransferStatus::HashBeda.persen(), 0);
        assert!(TransferStatus::HashBeda.sudah_berakhir());
    }
}