use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
    thread,
};

use super::{
    copy::{copy_with_progress, nama_bebas, nama_sementara},
    status::TransferStatus,
};

use crate::integrity::checksum::sha256_file;

#[derive(Clone, Debug)]
pub struct Tujuan {
    pub ip: Ipv4Addr,
    pub folder: PathBuf,
}
// 
pub fn kirim_ke_semua(
    file: &Path,
    tujuan: Vec<Tujuan>,
    maks_paralel: usize,
    verifikasi: bool,
    tx: Sender<(Ipv4Addr, TransferStatus)>,
    notify: impl Fn() + Send + Sync + 'static + std::clone::Clone,
){
    let file = Arc::new(file.to_path_buf());
    let tujuan = Arc::new(tujuan);
    let notify = Arc::new(notify);

    for t in tujuan.iter() {
        let _ = tx.send((t.ip, TransferStatus::Menunggu));
    }
    notify();

    thread::spawn(move || {
        // Hash file sumber dihitung SEKALI, dipakai bersama oleh semua pekerja.
        let hash_sumber: Option<String> = if verifikasi {
            match sha256_file(&file) {
                Ok(h) => Some(h),
                Err(e) => {
                    // sumber tidak terbaca -> semua tujuan gagal
                    for t in tujuan.iter() {
                        let alasan = format!("Gagal membaca file sumber: {e}");
                        let _ = tx.send((t.ip, TransferStatus::Gagal(alasan)));
                    }
                    notify();
                    return;
                }
            }
        } else {
            None                       // tanpa verifikasi: tidak ada hash (Some atau None?)
        };

        let hash_sumber = Arc::new(hash_sumber);
        let next = Arc::new(AtomicUsize::new(0));

    let pekerja = maks_paralel.clamp(1, tujuan.len().max(1));
    for _ in 0..pekerja {
        let (file, tujuan, notify, next, tx, hash_sumber) =
            (file.clone(), tujuan.clone(), notify.clone(), next.clone(), tx.clone(), hash_sumber.clone(),);
        thread::spawn(move || {
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(t) = tujuan.get(i) else { break };
                kirim_satu(&file, t, hash_sumber.as_deref(), &tx, &*notify);

                }
            });
        }
    });
}

fn kirim_satu(
    file: &Path, 
    t: &Tujuan, 
    hash_sumber: Option<&str>,
    tx: &Sender<(Ipv4Addr, TransferStatus)>, 
    notify: &dyn Fn()
) {
    // Fungsi kecil untuk melapor: kirim status ke channel, lalu minta UI digambar ulang.
    let lapor = |status: TransferStatus| {
        let _ = tx.send((t.ip, status));
        notify();
    };

    let Some(nama) = file.file_name() else {
        lapor(TransferStatus::Gagal("Nama file tidak valid".to_string()));
        return;
    };

    let file_akhir = nama_bebas(&t.folder.join(nama));      
    let file_part = nama_sementara(&file_akhir); 

    let hasil = copy_with_progress(file, &file_part, |selesai, total| {
        lapor(TransferStatus::Menyalin { selesai, total });
    })
    .and_then(|()| std::fs::rename(&file_part, &file_akhir));

    if hasil.is_err() {
        let _ = std::fs::remove_file(&file_part);              
    }

    // Tahap 1: salinan gagal -> berhenti.
    if let Err(e) = hasil {
        lapor(TransferStatus::Gagal(e.to_string()));
        return;
    }

    // Tahap 2: tidak diminta verifikasi -> selesai.
    let Some(hash_asli) = hash_sumber else {
        lapor(TransferStatus::Selesai);          // Selesai
        return;
    };

    // Tahap 3: verifikasi.
    lapor(TransferStatus::Memverifikasi);
    match sha256_file(&file_akhir) {
        Ok(hash_salinan) if hash_salinan == hash_asli => lapor(TransferStatus::Selesai),   // cocok
        Ok(_) => {
            // beda: hapus salinan rusak supaya tidak dikira file utuh
            let _ = std::fs::remove_file(&file_akhir);                                          // hapus file
            lapor(TransferStatus::HashBeda);                                                 // HashBeda
        }
        Err(e) => lapor(TransferStatus::Gagal(e.to_string())),
    }
    

}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use super::*;
    use std::{collections::HashMap, fs, sync::mpsc};

    fn folder_uji(nama: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("filebridge_runner_{nama}"));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn ip(n: u8) -> Ipv4Addr {
        Ipv4Addr::new(10, 0, 0, n)
    }

    /// Menjalankan pengiriman dan mengumpulkan semua status per perangkat.
    fn jalankan(file: &Path, tujuan: Vec<Tujuan>, paralel: usize) -> HashMap<Ipv4Addr, Vec<TransferStatus>> {
        jalankan_dengan(file, tujuan, paralel, false)
    }

    fn jalankan_dengan(
        file: &Path,
        tujuan: Vec<Tujuan>,
        paralel: usize,
        verifikasi: bool,
    ) -> HashMap<Ipv4Addr, Vec<TransferStatus>> {
        let (tx, rx) = mpsc::channel();
        kirim_ke_semua(file, tujuan, paralel, verifikasi, tx, || {});
        let mut hasil: HashMap<Ipv4Addr, Vec<TransferStatus>> = HashMap::new();
        for (ip, status) in rx {
            hasil.entry(ip).or_default().push(status);
        }
        hasil
    }

    #[test]
    fn semua_tujuan_menerima_file_dan_selesai() {
        let dir = folder_uji("semua");
        let file = dir.join("data.bin");
        let isi: Vec<u8> = (0..1_500_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(&file, &isi).unwrap();

        let tujuan: Vec<Tujuan> = (1..=3u8)
            .map(|n| {
                let folder = dir.join(format!("pc{n}"));
                fs::create_dir_all(&folder).unwrap();
                Tujuan { ip: ip(n), folder }
            })
            .collect();

        let hasil = jalankan(&file, tujuan.clone(), 2);

        for t in &tujuan {
            let riwayat = &hasil[&t.ip];
            assert_eq!(riwayat.first(), Some(&TransferStatus::Menunggu));
            assert_eq!(riwayat.last(), Some(&TransferStatus::Selesai));
            assert_eq!(fs::read(t.folder.join("data.bin")).unwrap(), isi);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn satu_tujuan_rusak_tidak_menghentikan_yang_lain() {
        let dir = folder_uji("rusak");
        let file = dir.join("data.bin");
        fs::write(&file, vec![1u8; 100_000]).unwrap();

        let bagus = dir.join("bagus");
        fs::create_dir_all(&bagus).unwrap();
        let tujuan = vec![
            Tujuan { ip: ip(1), folder: dir.join("tidak_ada") },
            Tujuan { ip: ip(2), folder: bagus },
        ];

        let hasil = jalankan(&file, tujuan, 1);

        assert!(matches!(hasil[&ip(1)].last(), Some(TransferStatus::Gagal(_))));
        assert_eq!(hasil[&ip(2)].last(), Some(&TransferStatus::Selesai));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn progres_dilaporkan_dengan_total_yang_benar() {
        let dir = folder_uji("progres");
        let file = dir.join("data.bin");
        fs::write(&file, vec![7u8; 2_500_000]).unwrap();
        let folder = dir.join("pc");
        fs::create_dir_all(&folder).unwrap();

        let hasil = jalankan(&file, vec![Tujuan { ip: ip(1), folder }], 1);

        let menyalin = hasil[&ip(1)]
            .iter()
            .filter(|s| matches!(s, TransferStatus::Menyalin { total: 2_500_000, .. }))
            .count();
        assert!(menyalin >= 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tanpa_tujuan_langsung_selesai() {
        let dir = folder_uji("kosong");
        let file = dir.join("data.bin");
        fs::write(&file, b"x").unwrap();
        assert!(jalankan(&file, vec![], 4).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kirim_dua_kali_tidak_menimpa() {
        let asal = folder_uji("tanpa_timpa_asal");
        let dst = folder_uji("tanpa_timpa_dst");
        let file = asal.join("laporan.txt");
        fs::write(&file, b"isi").unwrap();

        let tujuan = || vec![Tujuan { ip: ip(1), folder: dst.clone() }];
        jalankan(&file, tujuan(), 1);
        jalankan(&file, tujuan(), 1);

        assert!(dst.join("laporan.txt").exists());
        assert!(dst.join("laporan (1).txt").exists());
    }

    #[test]
    fn tidak_ada_sisa_part_setelah_selesai() {
        let asal = folder_uji("sisa_part_asal");
        let dst = folder_uji("sisa_part_dst");
        let file = asal.join("data.bin");
        fs::write(&file, vec![7u8; 3000]).unwrap();

        jalankan(&file, vec![Tujuan { ip: ip(1), folder: dst.clone() }], 1);

        let nama: Vec<String> = fs::read_dir(&dst)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(nama, vec!["data.bin".to_string()]);
    }

        fn kirim_satu_uji(file: &Path, folder: PathBuf, hash: Option<&str>) -> Vec<TransferStatus> {
        let (tx, rx) = mpsc::channel();
        let t = Tujuan { ip: ip(1), folder };
        kirim_satu(file, &t, hash, &tx, &|| {});
        drop(tx);
        rx.iter().map(|(_, s)| s).collect()
    }

    fn buat_file(dir: &Path, nama: &str, isi: &[u8]) -> PathBuf {
        let p = dir.join(nama);
        fs::write(&p, isi).unwrap();
        p
    }

    #[test]
    fn tanpa_hash_langsung_selesai_tanpa_verifikasi() {
        let asal = folder_uji("v_none_asal");
        let dst = folder_uji("v_none_dst");
        let file = buat_file(&asal, "a.txt", b"abc");
        let hasil = kirim_satu_uji(&file, dst, None);
        assert_eq!(hasil.last(), Some(&TransferStatus::Selesai));
        assert!(!hasil.contains(&TransferStatus::Memverifikasi));
    }

    #[test]
    fn hash_cocok_lewat_verifikasi_lalu_selesai() {
        let asal = folder_uji("v_ok_asal");
        let dst = folder_uji("v_ok_dst");
        let file = buat_file(&asal, "a.txt", b"abc");
        let hash = sha256_file(&file).unwrap();
        let hasil = kirim_satu_uji(&file, dst.clone(), Some(&hash));
        assert!(hasil.contains(&TransferStatus::Memverifikasi));
        assert_eq!(hasil.last(), Some(&TransferStatus::Selesai));
        assert!(dst.join("a.txt").exists());
    }

    #[test]
    fn hash_salah_jadi_hash_beda_dan_file_dihapus() {
        let asal = folder_uji("v_bad_asal");
        let dst = folder_uji("v_bad_dst");
        let file = buat_file(&asal, "a.txt", b"abc");
        let hasil = kirim_satu_uji(&file, dst.clone(), Some("bukan-hash-yang-benar"));
        assert_eq!(hasil.last(), Some(&TransferStatus::HashBeda));
        assert!(!dst.join("a.txt").exists());
    }

        #[test]
    fn verifikasi_aktif_semua_tujuan_terverifikasi() {
        let dir = folder_uji("v_semua");
        let file = dir.join("data.bin");
        fs::write(&file, vec![9u8; 200_000]).unwrap();
        let tujuan: Vec<Tujuan> = (1..=3u8)
            .map(|n| {
                let folder = dir.join(format!("pc{n}"));
                fs::create_dir_all(&folder).unwrap();
                Tujuan { ip: ip(n), folder }
            })
            .collect();

        let hasil = jalankan_dengan(&file, tujuan, 2, true);

        assert_eq!(hasil.len(), 3);
        for (_, riwayat) in &hasil {
            assert!(riwayat.contains(&TransferStatus::Memverifikasi));
            assert_eq!(riwayat.last(), Some(&TransferStatus::Selesai));
        }
    }

    #[test]
    fn verifikasi_mati_tidak_ada_tahap_verifikasi() {
        let dir = folder_uji("v_mati");
        let file = dir.join("data.bin");
        fs::write(&file, b"halo").unwrap();
        let folder = dir.join("pc1");
        fs::create_dir_all(&folder).unwrap();

        let hasil = jalankan_dengan(&file, vec![Tujuan { ip: ip(1), folder }], 1, false);

        assert!(!hasil[&ip(1)].contains(&TransferStatus::Memverifikasi));
        assert_eq!(hasil[&ip(1)].last(), Some(&TransferStatus::Selesai));
    }

    #[test]
    fn sumber_tidak_terbaca_semua_tujuan_gagal() {
        let dir = folder_uji("v_hilang");
        let file = dir.join("tidak_ada.bin");
        let tujuan: Vec<Tujuan> = (1..=2u8)
            .map(|n| {
                let folder = dir.join(format!("pc{n}"));
                fs::create_dir_all(&folder).unwrap();
                Tujuan { ip: ip(n), folder }
            })
            .collect();

        let hasil = jalankan_dengan(&file, tujuan, 2, true);

        assert_eq!(hasil.len(), 2);
        for (_, riwayat) in &hasil {
            assert!(matches!(riwayat.last(), Some(TransferStatus::Gagal(_))));
        }
    }
}