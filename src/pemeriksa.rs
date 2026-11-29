//! Pemeriksa tipe (M3, langkah 4): lingkungan nama dan pemeriksaan ekspresi
//! dasar (literal, nama, operator, blok, `let`). Berhenti di kesalahan pertama.
//! Jenis ekspresi lain menyusul di langkah berikutnya.

use crate::kesalahan::Kesalahan;
use crate::parser::{Blok, Ekspr, JenisEkspr, Pernyataan, Posisi};
use crate::tipe::{tipe_biner, tipe_negasi, tipe_tidak, Tipe};
use std::collections::HashMap;

/// Tumpukan lingkup nama: tiap entri `(tipe, ubah)`. Lingkup terdalam dicari dulu.
pub struct Lingkungan {
    lingkup: Vec<HashMap<String, (Tipe, bool)>>,
}

impl Default for Lingkungan {
    fn default() -> Self {
        Self::baru()
    }
}

impl Lingkungan {
    /// Lingkungan dengan satu lingkup (global).
    pub fn baru() -> Self {
        Lingkungan {
            lingkup: vec![HashMap::new()],
        }
    }

    pub fn masuk(&mut self) {
        self.lingkup.push(HashMap::new());
    }

    /// Keluar dari lingkup terdalam; lingkup global tidak pernah dibuang.
    pub fn keluar(&mut self) {
        if self.lingkup.len() > 1 {
            self.lingkup.pop();
        }
    }

    /// Mendefinisikan nama di lingkup terdalam; nama lama di lingkup itu ditimpa.
    pub fn definisikan(&mut self, nama: &str, tipe: Tipe, ubah: bool) {
        if let Some(l) = self.lingkup.last_mut() {
            l.insert(nama.to_string(), (tipe, ubah));
        }
    }

    pub fn cari(&self, nama: &str) -> Option<(Tipe, bool)> {
        self.lingkup.iter().rev().find_map(|l| l.get(nama).copied())
    }
}

fn galat(pos: Posisi, pesan: impl Into<String>) -> Kesalahan {
    Kesalahan::baru(pesan, pos.baris, pos.kolom)
}

/// Tipe sebuah ekspresi, atau kesalahan berposisi.
pub fn periksa_ekspr(e: &Ekspr, env: &mut Lingkungan) -> Result<Tipe, Kesalahan> {
    match &e.jenis {
        JenisEkspr::Int(_) => Ok(Tipe::Int),
        JenisEkspr::Float(_) => Ok(Tipe::Float),
        JenisEkspr::Bool(_) => Ok(Tipe::Bool),
        JenisEkspr::Nama(n) => env
            .cari(n)
            .map(|(t, _)| t)
            .ok_or_else(|| galat(e.pos, format!("nama '{}' belum didefinisikan", n))),
        JenisEkspr::Negasi(x) => {
            let t = periksa_ekspr(x, env)?;
            tipe_negasi(t).map_err(|m| galat(e.pos, m))
        }
        JenisEkspr::Tidak(x) => {
            let t = periksa_ekspr(x, env)?;
            tipe_tidak(t).map_err(|m| galat(e.pos, m))
        }
        JenisEkspr::Biner { op, kiri, kanan } => {
            let k = periksa_ekspr(kiri, env)?;
            let r = periksa_ekspr(kanan, env)?;
            tipe_biner(*op, k, r).map_err(|m| galat(e.pos, m))
        }
        JenisEkspr::Blok(b) => periksa_blok(b, env),
        _ => Err(galat(
            e.pos,
            "ekspresi ini belum didukung oleh pemeriksa tipe",
        )),
    }
}

/// Tipe sebuah blok: tipe nilai akhirnya, atau `Unit` jika tidak ada.
pub fn periksa_blok(b: &Blok, env: &mut Lingkungan) -> Result<Tipe, Kesalahan> {
    env.masuk();
    let hasil = isi_blok(b, env);
    env.keluar();
    hasil
}

fn isi_blok(b: &Blok, env: &mut Lingkungan) -> Result<Tipe, Kesalahan> {
    for p in &b.pernyataan {
        match p {
            Pernyataan::Let {
                nama,
                ubah,
                tipe,
                nilai,
                ..
            } => {
                let tipe_nilai = periksa_ekspr(nilai, env)?;
                if let Some(anotasi) = tipe {
                    let tipe_anotasi = Tipe::dari_nama(&anotasi.nama).ok_or_else(|| {
                        galat(
                            anotasi.pos,
                            format!("tipe '{}' tidak dikenal", anotasi.nama),
                        )
                    })?;
                    if tipe_anotasi != tipe_nilai {
                        return Err(galat(
                            nilai.pos,
                            format!(
                                "anotasi bertipe {} tidak cocok dengan nilai bertipe {}",
                                tipe_anotasi, tipe_nilai
                            ),
                        ));
                    }
                }
                env.definisikan(nama, tipe_nilai, *ubah);
            }
            Pernyataan::Ekspresi(e) => {
                periksa_ekspr(e, env)?;
            }
        }
    }
    match &b.nilai {
        Some(e) => periksa_ekspr(e, env),
        None => Ok(Tipe::Unit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenisasi;
    use crate::parser::parse_ekspr;

    fn periksa(src: &str) -> Result<Tipe, Kesalahan> {
        let t = tokenisasi(src)?;
        let e = parse_ekspr(&t)?;
        periksa_ekspr(&e, &mut Lingkungan::baru())
    }

    fn galat_di(src: &str) -> (String, usize, usize) {
        let k = periksa(src).unwrap_err();
        (k.pesan, k.baris, k.kolom)
    }

    #[test]
    fn lingkungan_definisi_cari_bayangan_dan_keluar() {
        let mut env = Lingkungan::baru();
        assert_eq!(env.cari("x"), None);
        env.definisikan("x", Tipe::Int, false);
        env.masuk();
        assert_eq!(env.cari("x"), Some((Tipe::Int, false)));
        env.definisikan("x", Tipe::Bool, true);
        assert_eq!(env.cari("x"), Some((Tipe::Bool, true)));
        env.keluar();
        assert_eq!(env.cari("x"), Some((Tipe::Int, false)));
        env.keluar();
        assert_eq!(env.cari("x"), Some((Tipe::Int, false)));
    }

    #[test]
    fn literal_bertipe() {
        assert_eq!(periksa("1"), Ok(Tipe::Int));
        assert_eq!(periksa("1.5"), Ok(Tipe::Float));
        assert_eq!(periksa("true"), Ok(Tipe::Bool));
    }

    #[test]
    fn nama_tak_didefinisikan_berposisi() {
        let (pesan, b, k) = galat_di("{\n  y\n}");
        assert!(pesan.contains("'y' belum didefinisikan"), "{}", pesan);
        assert_eq!((b, k), (2, 3));
    }

    #[test]
    fn operator_valid() {
        assert_eq!(periksa("1 + 2"), Ok(Tipe::Int));
        assert_eq!(periksa("1.0 * 2.0"), Ok(Tipe::Float));
        assert_eq!(periksa("1 < 2"), Ok(Tipe::Bool));
        assert_eq!(periksa("true && false"), Ok(Tipe::Bool));
    }

    #[test]
    fn operator_tak_valid_berposisi() {
        let (pesan, b, k) = galat_di("{\n  1 + true\n}");
        assert!(!pesan.is_empty());
        assert_eq!((b, k), (2, 3));
        assert_eq!(galat_di("1 && 2").1, 1);
    }

    #[test]
    fn negasi_dan_tidak() {
        assert_eq!(periksa("-1"), Ok(Tipe::Int));
        assert_eq!(periksa("!true"), Ok(Tipe::Bool));
        assert_eq!(galat_di("!1").1, 1);
        assert_eq!((galat_di("  -true").1, galat_di("  -true").2), (1, 3));
    }

    #[test]
    fn let_beranotasi_cocok() {
        assert_eq!(periksa("{ let x: i32 = 1; x }"), Ok(Tipe::Int));
        assert_eq!(periksa("{ let x: f64 = 1.5; x }"), Ok(Tipe::Float));
    }

    #[test]
    fn let_anotasi_beda_ditandai_di_nilai() {
        let (pesan, b, k) = galat_di("{ let x: bool = 1; x }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (1, 17));
    }

    #[test]
    fn let_tipe_tak_dikenal_ditandai_di_nama_tipe() {
        let (pesan, b, k) = galat_di("{ let x: Foo = 1; x }");
        assert!(pesan.contains("'Foo' tidak dikenal"), "{}", pesan);
        assert_eq!((b, k), (1, 10));
    }

    #[test]
    fn bayangan_boleh_dan_nilai_dihitung_sebelum_definisi() {
        assert_eq!(periksa("{ let x = 1; let x = true; x }"), Ok(Tipe::Bool));
        assert_eq!(periksa("{ let x = 1; let x = x + 1; x }"), Ok(Tipe::Int));
        assert_eq!(
            periksa("{ let x = 1; { let x = true; x } }"),
            Ok(Tipe::Bool)
        );
    }

    #[test]
    fn variabel_blok_dalam_tidak_bocor() {
        let (pesan, _, _) = galat_di("{ { let y = 1; y }; y }");
        assert!(pesan.contains("'y' belum didefinisikan"), "{}", pesan);
    }

    #[test]
    fn blok_tanpa_nilai_unit_dan_nilai_akhir() {
        assert_eq!(periksa("{}"), Ok(Tipe::Unit));
        assert_eq!(periksa("{ let x = 1; }"), Ok(Tipe::Unit));
        assert_eq!(periksa("{ 1; true }"), Ok(Tipe::Bool));
    }

    #[test]
    fn jenis_belum_didukung_berposisi() {
        let (pesan, b, k) = galat_di("if true { 1 }");
        assert!(pesan.contains("belum didukung"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
        assert!(periksa("f(1)").is_err());
    }
}
