//! Jembatan WASM untuk playground: ekspor C-ABI tanpa dependensi (tanpa wasm-bindgen).
//! Input: sumber UTF-8 di memori WASM + kode target; output: [status u8][panjang u32 LE][teks].
//! Batasan: satu pemanggilan = satu hasil; pemanggil wajib membebaskan hasil dengan `lontar_bebas`.

use crate::kompilasi::{kompilasi, Target};

/// Status hasil: kode berhasil dikompilasi.
pub const STATUS_OK: u8 = 0;
/// Status hasil: teks kesalahan berbahasa Indonesia.
pub const STATUS_GALAT: u8 = 1;
/// Ukuran header hasil: 1 byte status + 4 byte panjang.
pub const UKURAN_HEADER: usize = 5;

/// Kode target dari sisi JS: 0 = js, 1 = py, 2 = c.
fn target_dari_kode(kode: u32) -> Option<Target> {
    match kode {
        0 => Some(Target::Js),
        1 => Some(Target::Py),
        2 => Some(Target::C),
        _ => None,
    }
}

/// Membungkus `status` + `teks` ke format `[status][panjang LE][teks]`.
fn bungkus(status: u8, teks: &str) -> Vec<u8> {
    let mut hasil = Vec::with_capacity(UKURAN_HEADER + teks.len());
    hasil.push(status);
    hasil.extend_from_slice(&(teks.len() as u32).to_le_bytes());
    hasil.extend_from_slice(teks.as_bytes());
    hasil
}

/// Mengompilasi dan membungkus hasil ke format `[status][panjang LE][teks]`.
pub fn kompilasi_berbungkus(sumber: &str, kode_target: u32) -> Vec<u8> {
    match target_dari_kode(kode_target) {
        None => bungkus(
            STATUS_GALAT,
            &format!("target tidak dikenal (kode {})", kode_target),
        ),
        Some(t) => match kompilasi(sumber, t) {
            Ok(keluaran) => bungkus(STATUS_OK, &keluaran),
            Err(k) => bungkus(STATUS_GALAT, &k.to_string()),
        },
    }
}

#[cfg(target_arch = "wasm32")]
mod ekspor {
    use super::{bungkus, kompilasi_berbungkus, STATUS_GALAT};

    /// Menyerahkan kepemilikan buffer ke JS sebagai pointer mentah.
    fn serahkan(buf: Vec<u8>) -> *mut u8 {
        Box::into_raw(buf.into_boxed_slice()) as *mut u8
    }

    /// Meminta `panjang` byte di memori WASM untuk menaruh sumber dari JS.
    #[no_mangle]
    pub extern "C" fn lontar_alokasi(panjang: usize) -> *mut u8 {
        serahkan(vec![0u8; panjang])
    }

    /// Membebaskan buffer dari `lontar_alokasi` (panjang yang sama) atau hasil `lontar_kompilasi`.
    ///
    /// # Safety
    /// `ptr` dan `panjang` harus persis pasangan yang dikembalikan/diminta sebelumnya.
    #[no_mangle]
    pub unsafe extern "C" fn lontar_bebas(ptr: *mut u8, panjang: usize) {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            ptr, panjang,
        )));
    }

    /// Mengompilasi sumber (ptr, panjang) ke `kode_target`; mengembalikan ptr hasil
    /// (ukuran = header + panjang di header). Sumber bukan UTF-8 dilaporkan sebagai galat.
    ///
    /// # Safety
    /// `ptr` harus menunjuk `panjang` byte valid dari `lontar_alokasi`.
    #[no_mangle]
    pub unsafe extern "C" fn lontar_kompilasi(
        ptr: *const u8,
        panjang: usize,
        kode_target: u32,
    ) -> *mut u8 {
        let byte = std::slice::from_raw_parts(ptr, panjang);
        let hasil = match std::str::from_utf8(byte) {
            Ok(s) => kompilasi_berbungkus(s, kode_target),
            Err(_) => bungkus(STATUS_GALAT, "sumber bukan UTF-8 yang valid"),
        };
        serahkan(hasil)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bongkar(hasil: &[u8]) -> (u8, String) {
        let panjang = u32::from_le_bytes([hasil[1], hasil[2], hasil[3], hasil[4]]) as usize;
        assert_eq!(hasil.len(), UKURAN_HEADER + panjang);
        (
            hasil[0],
            String::from_utf8(hasil[UKURAN_HEADER..].to_vec()).unwrap(),
        )
    }

    #[test]
    fn sukses_membawa_kode_js() {
        let (status, teks) = bongkar(&kompilasi_berbungkus("fn main() -> i32 { 0 }", 0));
        assert_eq!(status, STATUS_OK);
        assert!(teks.contains("function main"));
    }

    #[test]
    fn tiga_target_dikenal() {
        for kode in 0..3 {
            let (status, _) = bongkar(&kompilasi_berbungkus("fn main() -> i32 { 0 }", kode));
            assert_eq!(status, STATUS_OK, "kode {}", kode);
        }
    }

    #[test]
    fn galat_kompilasi_berposisi() {
        let (status, teks) = bongkar(&kompilasi_berbungkus("fn main() -> i32 { @ }", 0));
        assert_eq!(status, STATUS_GALAT);
        assert!(teks.starts_with("kesalahan di baris 1, kolom "));
    }

    #[test]
    fn target_tak_dikenal_menjadi_galat() {
        let (status, teks) = bongkar(&kompilasi_berbungkus("fn main() -> i32 { 0 }", 9));
        assert_eq!(status, STATUS_GALAT);
        assert!(teks.contains("target tidak dikenal"));
    }

    #[test]
    fn teks_non_ascii_dihitung_dalam_byte() {
        let (status, teks) = bongkar(&kompilasi_berbungkus(
            "fn main() -> i32 { cetak(\"é\")\n 0 }",
            0,
        ));
        assert_eq!(status, STATUS_OK);
        assert!(teks.contains('é'));
    }
}
