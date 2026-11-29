//! Pemeriksa tipe (M3, langkah 4-6): lingkungan nama dan fungsi, pemeriksaan
//! ekspresi (literal, nama, operator, blok, `let`, `if`, `while`, `for`, rentang,
//! penugasan, panggilan, `return`) dan `periksa_program`. Berhenti di kesalahan pertama.

use crate::kesalahan::Kesalahan;
use crate::parser::{Blok, Ekspr, Fungsi, JenisEkspr, NamaTipe, Pernyataan, Posisi, Program};
use crate::tipe::{tipe_biner, tipe_negasi, tipe_tidak, Tipe};
use std::collections::HashMap;

/// Tumpukan lingkup nama: tiap entri `(tipe, ubah)`. Lingkup terdalam dicari dulu.
pub struct Lingkungan {
    lingkup: Vec<HashMap<String, (Tipe, bool)>>,
    fungsi: HashMap<String, (Vec<Tipe>, Tipe)>,
    balik: Option<Tipe>,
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
            fungsi: HashMap::new(),
            balik: None,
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

    /// Mendefinisikan fungsi tingkat atas: tipe parameter dan tipe balik.
    pub fn definisikan_fungsi(&mut self, nama: &str, param: Vec<Tipe>, balik: Tipe) {
        self.fungsi.insert(nama.to_string(), (param, balik));
    }

    pub fn cari_fungsi(&self, nama: &str) -> Option<(Vec<Tipe>, Tipe)> {
        self.fungsi.get(nama).cloned()
    }

    /// Mengatur tipe balik fungsi yang sedang diperiksa (`None` = di luar fungsi);
    /// mengembalikan nilai lamanya agar pemanggil dapat memulihkannya.
    pub fn atur_balik(&mut self, balik: Option<Tipe>) -> Option<Tipe> {
        std::mem::replace(&mut self.balik, balik)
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
        JenisEkspr::Jika {
            syarat,
            maka,
            lainnya,
        } => {
            harus_bool(syarat, env, "syarat if")?;
            let tipe_maka = periksa_blok(maka, env)?;
            match lainnya {
                Some(l) => {
                    let tipe_lain = periksa_ekspr(l, env)?;
                    if tipe_lain != tipe_maka {
                        return Err(galat(
                            l.pos,
                            format!(
                                "cabang else bertipe {} tidak cocok dengan cabang if bertipe {}",
                                tipe_lain, tipe_maka
                            ),
                        ));
                    }
                    Ok(tipe_maka)
                }
                None => {
                    if tipe_maka != Tipe::Unit {
                        return Err(galat(
                            e.pos,
                            format!("if tanpa else harus bertipe (), bukan {}", tipe_maka),
                        ));
                    }
                    Ok(Tipe::Unit)
                }
            }
        }
        JenisEkspr::Selama { syarat, badan } => {
            harus_bool(syarat, env, "syarat while")?;
            periksa_blok(badan, env)?;
            Ok(Tipe::Unit)
        }
        JenisEkspr::Rentang { .. } => Err(galat(e.pos, "rentang hanya dapat dipakai pada for")),
        JenisEkspr::Untuk { nama, iter, badan } => {
            match &iter.jenis {
                JenisEkspr::Rentang { awal, akhir, .. } => {
                    periksa_ujung(awal, env)?;
                    periksa_ujung(akhir, env)?;
                }
                _ => {
                    return Err(galat(
                        iter.pos,
                        "for hanya dapat berulang pada rentang (a..b atau a..=b)",
                    ))
                }
            }
            env.masuk();
            env.definisikan(nama, Tipe::Int, false);
            let hasil = periksa_blok(badan, env);
            env.keluar();
            hasil?;
            Ok(Tipe::Unit)
        }
        JenisEkspr::Tugas { sasaran, nilai } => {
            let nama = match &sasaran.jenis {
                JenisEkspr::Nama(n) => n,
                _ => return Err(galat(sasaran.pos, "sasaran penugasan harus berupa nama")),
            };
            let (tipe_sasaran, ubah) = env.cari(nama).ok_or_else(|| {
                galat(sasaran.pos, format!("nama '{}' belum didefinisikan", nama))
            })?;
            if !ubah {
                return Err(galat(
                    sasaran.pos,
                    format!("'{}' tidak dapat diubah; tambahkan 'mut'", nama),
                ));
            }
            let tipe_nilai = periksa_ekspr(nilai, env)?;
            if tipe_nilai != tipe_sasaran {
                return Err(galat(
                    nilai.pos,
                    format!(
                        "nilai bertipe {} tidak cocok dengan '{}' bertipe {}",
                        tipe_nilai, nama, tipe_sasaran
                    ),
                ));
            }
            Ok(Tipe::Unit)
        }
        JenisEkspr::Balik(nilai) => {
            let balik = env
                .atur_balik(None)
                .ok_or_else(|| galat(e.pos, "return hanya dapat dipakai di dalam fungsi"))?;
            env.atur_balik(Some(balik));
            match nilai {
                Some(n) => {
                    let t = periksa_ekspr(n, env)?;
                    if t != balik {
                        return Err(galat(
                            n.pos,
                            format!(
                                "nilai return bertipe {} tidak cocok dengan tipe balik {}",
                                t, balik
                            ),
                        ));
                    }
                }
                None => {
                    if balik != Tipe::Unit {
                        return Err(galat(
                            e.pos,
                            format!("return tanpa nilai, padahal tipe balik fungsi {}", balik),
                        ));
                    }
                }
            }
            Ok(Tipe::Unit)
        }
        JenisEkspr::Panggil { fungsi, arg } => {
            let nama = match &fungsi.jenis {
                JenisEkspr::Nama(n) => n,
                _ => return Err(galat(fungsi.pos, "hanya nama fungsi yang dapat dipanggil")),
            };
            let (param, balik) = env.cari_fungsi(nama).ok_or_else(|| {
                galat(fungsi.pos, format!("fungsi '{}' belum didefinisikan", nama))
            })?;
            if arg.len() != param.len() {
                return Err(galat(
                    e.pos,
                    format!(
                        "fungsi '{}' butuh {} argumen, diberi {}",
                        nama,
                        param.len(),
                        arg.len()
                    ),
                ));
            }
            for (a, p) in arg.iter().zip(&param) {
                let t = periksa_ekspr(a, env)?;
                if t != *p {
                    return Err(galat(
                        a.pos,
                        format!(
                            "argumen bertipe {} tidak cocok dengan parameter bertipe {}",
                            t, p
                        ),
                    ));
                }
            }
            Ok(balik)
        }
    }
}

fn harus_bool(e: &Ekspr, env: &mut Lingkungan, bagian: &str) -> Result<(), Kesalahan> {
    let t = periksa_ekspr(e, env)?;
    if t != Tipe::Bool {
        return Err(galat(
            e.pos,
            format!("{} harus bertipe Bool, bukan {}", bagian, t),
        ));
    }
    Ok(())
}

fn periksa_ujung(e: &Ekspr, env: &mut Lingkungan) -> Result<(), Kesalahan> {
    let t = periksa_ekspr(e, env)?;
    if t != Tipe::Int {
        return Err(galat(
            e.pos,
            format!("ujung rentang harus bertipe Int, bukan {}", t),
        ));
    }
    Ok(())
}

fn selesaikan_tipe(n: &NamaTipe) -> Result<Tipe, Kesalahan> {
    Tipe::dari_nama(&n.nama).ok_or_else(|| galat(n.pos, format!("tipe '{}' tidak dikenal", n.nama)))
}

type TandaTangan = (Vec<Tipe>, Tipe);

/// Tipe parameter dan tipe balik sebuah fungsi (tanpa `->`: `()`).
fn tanda_tangan(f: &Fungsi) -> Result<TandaTangan, Kesalahan> {
    let mut param = Vec::new();
    for (i, p) in f.param.iter().enumerate() {
        if f.param[..i].iter().any(|q| q.nama == p.nama) {
            return Err(galat(p.pos, format!("parameter '{}' ganda", p.nama)));
        }
        param.push(selesaikan_tipe(&p.tipe)?);
    }
    let balik = match &f.balik {
        Some(n) => selesaikan_tipe(n)?,
        None => Tipe::Unit,
    };
    Ok((param, balik))
}

/// Blok berakhir dengan `return` (sementara menggantikan tipe never).
fn berakhir_dengan_return(b: &Blok) -> bool {
    let balik = |e: &Ekspr| matches!(e.jenis, JenisEkspr::Balik(_));
    match (&b.nilai, b.pernyataan.last()) {
        (Some(e), _) => balik(e),
        (None, Some(Pernyataan::Ekspresi(e))) => balik(e),
        _ => false,
    }
}

fn periksa_fungsi(f: &Fungsi, ttd: &TandaTangan, env: &mut Lingkungan) -> Result<(), Kesalahan> {
    env.masuk();
    let lama = env.atur_balik(Some(ttd.1));
    for (p, t) in f.param.iter().zip(&ttd.0) {
        env.definisikan(&p.nama, *t, false);
    }
    let hasil = periksa_blok(&f.badan, env).and_then(|t| {
        if t == ttd.1 || berakhir_dengan_return(&f.badan) {
            return Ok(());
        }
        let pos = f.badan.nilai.as_ref().map_or(f.pos, |n| n.pos);
        Err(galat(
            pos,
            format!(
                "badan fungsi '{}' bertipe {} tidak cocok dengan tipe balik {}",
                f.nama, t, ttd.1
            ),
        ))
    });
    env.atur_balik(lama);
    env.keluar();
    hasil
}

/// Memeriksa seluruh fungsi tingkat atas (panggilan boleh mendahului definisi).
/// `struct`, `enum`, dan `impl` belum diperiksa.
pub fn periksa_program(p: &Program) -> Result<(), Kesalahan> {
    let mut env = Lingkungan::baru();
    let mut tanda = Vec::new();
    for f in &p.fungsi {
        if env.cari_fungsi(&f.nama).is_some() {
            return Err(galat(
                f.pos,
                format!("fungsi '{}' sudah didefinisikan", f.nama),
            ));
        }
        let t = tanda_tangan(f)?;
        env.definisikan_fungsi(&f.nama, t.0.clone(), t.1);
        tanda.push(t);
    }
    for (f, t) in p.fungsi.iter().zip(&tanda) {
        periksa_fungsi(f, t, &mut env)?;
    }
    Ok(())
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
                    let tipe_anotasi = selesaikan_tipe(anotasi)?;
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
    use crate::parser::{parse_ekspr, parse_program};

    fn periksa(src: &str) -> Result<Tipe, Kesalahan> {
        let t = tokenisasi(src)?;
        let e = parse_ekspr(&t)?;
        periksa_ekspr(&e, &mut Lingkungan::baru())
    }

    fn periksa_prog(src: &str) -> Result<(), Kesalahan> {
        let t = tokenisasi(src)?;
        let p = parse_program(&t)?;
        periksa_program(&p)
    }

    fn galat_prog(src: &str) -> (String, usize, usize) {
        let k = periksa_prog(src).unwrap_err();
        (k.pesan, k.baris, k.kolom)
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
    fn jika_tanpa_else_unit() {
        assert_eq!(periksa("if true { }"), Ok(Tipe::Unit));
        assert_eq!(periksa("if true { let x = 1; }"), Ok(Tipe::Unit));
    }

    #[test]
    fn jika_syarat_bukan_bool_berposisi() {
        let (pesan, b, k) = galat_di("if 1 { }");
        assert!(pesan.contains("Bool"), "{}", pesan);
        assert_eq!((b, k), (1, 4));
    }

    #[test]
    fn jika_tanpa_else_bernilai_ditolak_di_posisi_if() {
        let (pesan, b, k) = galat_di("if true { 1 }");
        assert!(pesan.contains("tanpa else"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn jika_else_tipe_sama_jadi_nilai() {
        assert_eq!(periksa("if true { 1 } else { 2 }"), Ok(Tipe::Int));
        assert_eq!(
            periksa("{ let c = true; let x = if c { 1 } else { 2 }; x }"),
            Ok(Tipe::Int)
        );
    }

    #[test]
    fn jika_else_tipe_beda_ditandai_di_else() {
        let (pesan, b, k) = galat_di("if true { 1 } else { false }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (1, 20));
    }

    #[test]
    fn else_if_berantai() {
        assert_eq!(
            periksa("if false { 1 } else if true { 2 } else { 3 }"),
            Ok(Tipe::Int)
        );
        let (pesan, b, k) = galat_di("if false { 1 } else if true { 2 }");
        assert!(pesan.contains("tanpa else"), "{}", pesan);
        assert_eq!((b, k), (1, 21));
    }

    #[test]
    fn selama_unit_dan_syarat_bool() {
        assert_eq!(periksa("while true { }"), Ok(Tipe::Unit));
        let (pesan, b, k) = galat_di("while 1 { }");
        assert!(pesan.contains("Bool"), "{}", pesan);
        assert_eq!((b, k), (1, 7));
    }

    #[test]
    fn rentang_di_luar_for_ditolak() {
        let (pesan, b, k) = galat_di("1..2");
        assert!(pesan.contains("hanya dapat dipakai pada for"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn untuk_rentang_unit_dan_variabel_tidak_bocor() {
        assert_eq!(periksa("for i in 1..=3 { i + 1 }"), Ok(Tipe::Unit));
        let (pesan, _, _) = galat_di("{ for i in 1..3 { }; i }");
        assert!(pesan.contains("'i' belum didefinisikan"), "{}", pesan);
    }

    #[test]
    fn untuk_ujung_bukan_int_ditandai_di_ujung() {
        let (pesan, b, k) = galat_di("for i in 1..true { }");
        assert!(pesan.contains("Int"), "{}", pesan);
        assert_eq!((b, k), (1, 13));
        assert_eq!(galat_di("for i in true..3 { }").2, 10);
    }

    #[test]
    fn untuk_iter_bukan_rentang_ditolak() {
        let (pesan, b, k) = galat_di("for i in 5 { }");
        assert!(pesan.contains("rentang"), "{}", pesan);
        assert_eq!((b, k), (1, 10));
    }

    #[test]
    fn variabel_for_tidak_dapat_diubah() {
        let (pesan, b, k) = galat_di("for i in 1..3 { i = 2 }");
        assert!(pesan.contains("tidak dapat diubah"), "{}", pesan);
        assert_eq!((b, k), (1, 17));
    }

    #[test]
    fn tugas_pada_mut_unit() {
        assert_eq!(periksa("{ let mut x = 1; x = 2 }"), Ok(Tipe::Unit));
        assert_eq!(periksa("{ let mut x = 1; x = x + 1; x }"), Ok(Tipe::Int));
    }

    #[test]
    fn tugas_non_mut_ditandai_di_sasaran() {
        let (pesan, b, k) = galat_di("{ let x = 1; x = 2 }");
        assert!(pesan.contains("'x' tidak dapat diubah"), "{}", pesan);
        assert!(pesan.contains("mut"), "{}", pesan);
        assert_eq!((b, k), (1, 14));
    }

    #[test]
    fn tugas_nama_tak_ada_dan_tipe_beda() {
        let (pesan, b, k) = galat_di("y = 1");
        assert!(pesan.contains("'y' belum didefinisikan"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
        let (pesan, b, k) = galat_di("{ let mut x = 1; x = true }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (1, 22));
    }

    #[test]
    fn lingkungan_fungsi_dan_tipe_balik() {
        let mut env = Lingkungan::baru();
        assert_eq!(env.cari_fungsi("f"), None);
        env.definisikan_fungsi("f", vec![Tipe::Int, Tipe::Bool], Tipe::Float);
        assert_eq!(
            env.cari_fungsi("f"),
            Some((vec![Tipe::Int, Tipe::Bool], Tipe::Float))
        );
        assert_eq!(env.atur_balik(Some(Tipe::Int)), None);
        assert_eq!(env.atur_balik(None), Some(Tipe::Int));
    }

    #[test]
    fn program_valid_dan_rekursi() {
        assert_eq!(
            periksa_prog(
                "fn tambah(a: i32, b: i32) -> i32 { a + b }\nfn main() { let x = tambah(1, 2); }"
            ),
            Ok(())
        );
        assert_eq!(
            periksa_prog("fn fak(n: i32) -> i32 { if n < 2 { return 1 }; n * fak(n - 1) }"),
            Ok(())
        );
    }

    #[test]
    fn panggilan_boleh_mendahului_definisi() {
        assert_eq!(
            periksa_prog("fn a() -> i32 { b() }\nfn b() -> i32 { 1 }"),
            Ok(())
        );
    }

    #[test]
    fn hasil_panggilan_bertipe_balik() {
        assert_eq!(
            periksa_prog("fn f() -> i32 { 1 }\nfn g() -> bool { f() > 0 }"),
            Ok(())
        );
        let (pesan, b, k) = galat_prog("fn f() -> i32 { 1 }\nfn g() -> bool { f() }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (2, 18));
    }

    #[test]
    fn fungsi_ganda_ditandai_di_fungsi_kedua() {
        let (pesan, b, k) = galat_prog("fn a() { }\nfn a() { }");
        assert!(pesan.contains("'a' sudah didefinisikan"), "{}", pesan);
        assert_eq!((b, k), (2, 1));
    }

    #[test]
    fn parameter_tidak_dapat_diubah_dan_tidak_bocor() {
        let (pesan, b, k) = galat_prog("fn f(a: i32) { a = 1 }");
        assert!(pesan.contains("'a' tidak dapat diubah"), "{}", pesan);
        assert_eq!((b, k), (1, 16));
        let (pesan, b, k) = galat_prog("fn f(a: i32) { }\nfn g() -> i32 { a }");
        assert!(pesan.contains("'a' belum didefinisikan"), "{}", pesan);
        assert_eq!((b, k), (2, 17));
    }

    #[test]
    fn parameter_ganda_dan_tipe_tak_dikenal() {
        let (pesan, b, k) = galat_prog("fn f(a: i32, a: i32) { }");
        assert!(pesan.contains("parameter 'a' ganda"), "{}", pesan);
        assert_eq!((b, k), (1, 14));
        let (pesan, b, k) = galat_prog("fn f(a: Foo) { }");
        assert!(pesan.contains("'Foo' tidak dikenal"), "{}", pesan);
        assert_eq!((b, k), (1, 9));
    }

    #[test]
    fn return_di_luar_fungsi_ditolak() {
        let (pesan, b, k) = galat_di("return 1");
        assert!(
            pesan.contains("hanya dapat dipakai di dalam fungsi"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn return_tipe_beda_ditandai_di_nilai() {
        let (pesan, b, k) = galat_prog("fn f() -> i32 { return true }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (1, 24));
    }

    #[test]
    fn return_tanpa_nilai() {
        assert_eq!(periksa_prog("fn f() { return }"), Ok(()));
        let (pesan, b, k) = galat_prog("fn f() -> i32 { return }");
        assert!(pesan.contains("return tanpa nilai"), "{}", pesan);
        assert_eq!((b, k), (1, 17));
    }

    #[test]
    fn badan_berakhir_return_diterima() {
        assert_eq!(periksa_prog("fn f() -> i32 { return 1; }"), Ok(()));
        assert_eq!(periksa_prog("fn f() -> i32 { return 1 }"), Ok(()));
    }

    #[test]
    fn badan_beda_tipe_balik_berposisi() {
        let (pesan, b, k) = galat_prog("fn f() -> i32 { true }");
        assert!(pesan.contains("badan fungsi 'f'"), "{}", pesan);
        assert_eq!((b, k), (1, 17));
        assert_eq!(galat_prog("fn f() -> i32 { }").1, 1);
    }

    #[test]
    fn panggilan_jumlah_dan_tipe_argumen() {
        let (pesan, b, k) = galat_prog("fn f(a: i32) { }\nfn g() { f(1, 2) }");
        assert!(pesan.contains("butuh 1 argumen, diberi 2"), "{}", pesan);
        assert_eq!((b, k), (2, 10));
        let (pesan, b, k) = galat_prog("fn f(a: i32) { }\nfn g() { f(true) }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (2, 12));
    }

    #[test]
    fn panggilan_fungsi_tak_ada_atau_bukan_nama() {
        let (pesan, b, k) = galat_prog("fn g() { h() }");
        assert!(
            pesan.contains("fungsi 'h' belum didefinisikan"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 10));
        let (pesan, _, k) = galat_prog("fn g() { (1)(2) }");
        assert!(pesan.contains("hanya nama fungsi"), "{}", pesan);
        assert_eq!(k, 10);
    }
}
