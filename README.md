# FileBridge

Aplikasi desktop native Windows (Rust + egui/eframe) untuk mendistribusikan file ke beberapa komputer di LAN laboratorium melalui SMB.

## Status

| Phase | Isi | Status |
|---|---|-----|--------|
| 1 | Foundation (proyek eframe, struktur modul, navigasi) | Selesai |
| 2 | Device Discovery (scan port 445, pemilih adapter, IP manual) | Selesai (perlu uji di jaringan lab) |
| 3 | File Transfer via SMB | Belum |
| 4 | Verification (SHA-256 sudah ada, belum dipakai) + riwayat | Belum |
| 5 | Testing | Belum |

Rencana berikutnya: nama perangkat (reverse DNS / NetBIOS), pemakaian prefix subnet
yang sebenarnya (bukan selalu /24), lalu transfer SMB.

## Menjalankan

Prasyarat: Rust (rustup) dan Visual Studio Build Tools (komponen
"Desktop development with C++") di Windows 10/11.

```powershell
cargo run               # mode debug
cargo test              # unit test
cargo build --release   # hasil: target\release\filebridge.exe
```

## Cara kerja discovery

1. Pilih adapter jaringan di tab Perangkat. Ethernet fisik dipilih otomatis bila
   ada; Wi-Fi tidak pernah dipilih otomatis supaya scan di rumah tidak menangkap
   perangkat yang bukan tujuan. Pilihan terakhir disimpan di `settings.toml`.
2. Klik "Cari perangkat". FileBridge mencoba koneksi TCP ke port 445 (SMB) pada
   host 1-254 di subnet /24 milik adapter yang dipilih.
3. Host yang merespons ditampilkan sebagai perangkat. Jika jaringan memblokir
   scan, tambahkan IP secara manual.

### Batasan discovery

- Hanya perangkat dengan port 445 terbuka yang terdeteksi, yaitu PC Windows
  dengan berbagi file aktif. HP, TV, printer, dan perangkat lain biasanya
  tidak muncul.
- PC yang firewall-nya memblokir port 445, atau yang profil jaringannya
  "Public", juga tidak muncul. Gunakan IP manual untuk kasus ini.
- Scan saat ini selalu mengasumsikan subnet /24 (255.255.255.0). Subnet lain
  (misalnya /16) belum didukung dengan benar.
- Perangkat belum menampilkan nama, hanya alamat IP.

## Konfigurasi

Disimpan sebagai TOML di `%APPDATA%\FileBridge\config\settings.toml` (opsional;
bila tidak ada, nilai bawaan dipakai):

```toml
smb_port = 445
scan_timeout_ms = 400
scan_threads = 64
max_concurrency = 4
adapter = "..."   # dibuat otomatis saat memilih adapter di aplikasi
```

Kredensial tidak pernah disimpan di file ini.

## Struktur

```text
src/
├── main.rs        titik masuk, jendela eframe
├── app.rs         state aplikasi, navigasi, scan, pemilihan adapter
├── ui/            dashboard.rs, devices.rs, transfers.rs
├── network/       adapters.rs (daftar adapter), discovery.rs (scan port 445)
├── transfer/      smb.rs (Phase 3)
├── integrity/     checksum.rs (SHA-256)
└── config/        settings.rs (TOML)
```