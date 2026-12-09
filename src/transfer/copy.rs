use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub fn copy_with_progress(
    src: &Path,
    dst: &Path,
    mut on_progress: impl FnMut(u64, u64),
) -> io::Result<()> {

    let mut input = File::open(src)?;
    let total = input.metadata()?.len();
    let mut output = File::create(dst)?;

    let mut buf = vec![0u8; 1024 * 1024];
    let mut selesai: u64 = 0;
  
    loop{
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n])?;
        selesai += n as u64;
        on_progress(selesai, total);
    }

    output.flush()?;
    Ok(())
}

pub fn nama_sementara(tujuan: &Path) -> PathBuf {
    let mut nama = tujuan.as_os_str().to_owned();   
    nama.push(".part");                              
    PathBuf::from(nama)                             
}

pub fn nama_bebas(tujuan: &Path) -> PathBuf {
    // 1. Kalau file belum ada, kembalikan apa adanya.
    if !tujuan.exists() {
        return tujuan.to_path_buf();
    }

    // 2. Pecah jadi: folder, nama tanpa ekstensi, ekstensi.
    let folder = tujuan.parent().unwrap_or(Path::new(""));
    let nama = tujuan.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ekstensi = tujuan.extension().map(|e| e.to_string_lossy().to_string());

    let mut n = 1;
    loop {
        let baru: String = match &ekstensi {
            Some(e) => format!("{nama} ({n}).{e}"),
            None => format!("{nama} ({n})"),
        };
        
        let calon = folder.join(baru);
        if !calon.exists(){
            return calon;
        }
        n += 1;
        
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // fn folder_uji(nama: &str) -> std::path::PathBuf {
    //     let p = std::env::temp_dir().join(format!("filebridge_copy_{nama}"));
    //     let _ = fs::remove_dir_all(&p);
    //     fs::create_dir_all(&p).unwrap();
    //     p
    // }

    fn folder_uji(nama: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("fb_{}_{}", nama, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn isi_file_sama_persis() {
        let dir = folder_uji("isi");
        let src = dir.join("a.bin");
        let dst = dir.join("b.bin");
        // 2,5 MB: lebih dari dua potongan 1 MB.
        let data: Vec<u8> = (0..2_500_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(&src, &data).unwrap();

        copy_with_progress(&src, &dst, |_, _| {}).unwrap();

        assert_eq!(fs::read(&dst).unwrap(), data);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn progres_naik_dan_berakhir_di_total() {
        let dir = folder_uji("progres");
        let src = dir.join("a.bin");
        let dst = dir.join("b.bin");
        fs::write(&src, vec![7u8; 2_500_000]).unwrap();

        let mut catatan: Vec<(u64, u64)> = Vec::new();
        copy_with_progress(&src, &dst, |selesai, total| catatan.push((selesai, total))).unwrap();

        assert!(catatan.len() >= 2, "harus dilaporkan lebih dari sekali");
        assert!(catatan.iter().all(|&(_, total)| total == 2_500_000));
        assert!(catatan.windows(2).all(|w| w[0].0 <= w[1].0), "progres tidak boleh mundur");
        assert_eq!(*catatan.last().unwrap(), (2_500_000, 2_500_000));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_kosong_berhasil() {
        let dir = folder_uji("kosong");
        let src = dir.join("a.bin");
        let dst = dir.join("b.bin");
        fs::write(&src, b"").unwrap();

        copy_with_progress(&src, &dst, |_, _| {}).unwrap();

        assert_eq!(fs::metadata(&dst).unwrap().len(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sumber_tidak_ada_menghasilkan_error() {
        let dir = folder_uji("hilang");
        let hasil = copy_with_progress(&dir.join("tidak_ada.bin"), &dir.join("b.bin"), |_, _| {});
        assert!(hasil.is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn menambah_part_di_belakang_ekstensi() {
        let hasil = nama_sementara(Path::new("kelas/foto.jpg"));
        assert_eq!(hasil.file_name().unwrap(), "foto.jpg.part");
    }

    #[test]
    fn file_tanpa_ekstensi() {
        let hasil = nama_sementara(Path::new("kelas/catatan"));
        assert_eq!(hasil.file_name().unwrap(), "catatan.part");
    }

    #[test]
    fn ekstensi_ganda_tetap_utuh() {
        let hasil = nama_sementara(Path::new("kelas/arsip.tar.gz"));
        assert_eq!(hasil.file_name().unwrap(), "arsip.tar.gz.part");
    }

    #[test]
    fn folder_tidak_berubah() {
        let asal = Path::new("kelas/foto.jpg");
        let hasil = nama_sementara(asal);
        assert_eq!(hasil.parent(), asal.parent());
    }


    #[test]
    fn nama_belum_dipakai_tidak_berubah() {
        let dir = folder_uji("belum");
        let tujuan = dir.join("foto.jpg");
        assert_eq!(nama_bebas(&tujuan), tujuan);
    }

    #[test]
    fn nama_sudah_ada_jadi_satu() {
        let dir = folder_uji("sudah");
        std::fs::write(dir.join("foto.jpg"), b"x").unwrap();
        let hasil = nama_bebas(&dir.join("foto.jpg"));
        assert_eq!(hasil.file_name().unwrap(), "foto (1).jpg");
    }

    #[test]
    fn satu_juga_ada_jadi_dua() {
        let dir = folder_uji("dua");
        std::fs::write(dir.join("foto.jpg"), b"x").unwrap();
        std::fs::write(dir.join("foto (1).jpg"), b"x").unwrap();
        let hasil = nama_bebas(&dir.join("foto.jpg"));
        assert_eq!(hasil.file_name().unwrap(), "foto (2).jpg");
    }

    #[test]
    fn tanpa_ekstensi() {
        let dir = folder_uji("polos");
        std::fs::write(dir.join("catatan"), b"x").unwrap();
        let hasil = nama_bebas(&dir.join("catatan"));
        assert_eq!(hasil.file_name().unwrap(), "catatan (1)");
    }
}