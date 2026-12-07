//! Pemeriksaan integritas file dengan SHA-256 (dibaca per potongan, aman untuk file besar).

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

use sha2::{Digest, Sha256};

/// Menghitung SHA-256 sebuah file dan mengembalikannya sebagai string hex.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn hash_known_value() {
        let dir = std::env::temp_dir().join("filebridge_test_hash");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("abc.txt");
        File::create(&path).unwrap().write_all(b"abc").unwrap();
        // SHA-256("abc") adalah vektor uji standar.
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
