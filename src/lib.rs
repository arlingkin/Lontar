//! Inti kompiler Lontar. Tahap lexer, parser, dst. ditambahkan bertahap.

pub mod c;
pub mod ir;
pub mod js;
pub mod kesalahan;
pub mod kompilasi;
pub mod lexer;
pub mod parser;
pub mod pemeriksa;
pub mod py;
pub mod tipe;
pub mod wasm;

pub const NAMA: &str = "Lontar";
pub const VERSI: &str = env!("CARGO_PKG_VERSION");

/// Teks identitas kompiler, mis. `Lontar v0.2.0`.
pub fn salam() -> String {
    format!("{} v{}", NAMA, VERSI)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salam_memuat_nama_dan_versi() {
        assert_eq!(salam(), format!("Lontar v{}", VERSI));
    }
}
