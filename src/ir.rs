//! IR sederhana (M4 langkah 1): pohon ekspresi berketik tanpa posisi, diturunkan dari AST
//! yang sudah lolos pemeriksa. Baru mencakup literal, nama, `-e`, `!e`, operator biner, dan
//! blok dengan `let`; jenis ekspresi lain ditolak dengan kesalahan berposisi.

use crate::kesalahan::Kesalahan;
use crate::parser::{Blok, Ekspr, JenisEkspr, Op, Pernyataan, Posisi};
use crate::pemeriksa::Lingkungan;
use crate::tipe::{tipe_biner, tipe_negasi, tipe_tidak, Tipe};

/// Ekspresi IR beserta tipenya.
#[derive(Debug, Clone, PartialEq)]
pub struct Ir {
    pub jenis: JenisIr,
    pub tipe: Tipe,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JenisIr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Char(char),
    Nama(String),
    Negasi(Box<Ir>),
    Tidak(Box<Ir>),
    Biner {
        op: Op,
        kiri: Box<Ir>,
        kanan: Box<Ir>,
    },
    /// Tipe blok = tipe `nilai`, atau `()` bila tidak ada.
    Blok {
        pernyataan: Vec<PernyataanIr>,
        nilai: Option<Box<Ir>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum PernyataanIr {
    Let { nama: String, ubah: bool, nilai: Ir },
    Ekspresi(Ir),
}

fn galat(pos: Posisi, pesan: impl Into<String>) -> Kesalahan {
    Kesalahan::baru(pesan, pos.baris, pos.kolom)
}

/// Menurunkan ekspresi yang sudah diperiksa. `env` menyimpan tipe nama di luar ekspresi;
/// `let` di dalam blok hanya berlaku di blok itu.
pub fn turunkan_ekspr(e: &Ekspr, env: &mut Lingkungan) -> Result<Ir, Kesalahan> {
    let (jenis, tipe) = match &e.jenis {
        JenisEkspr::Int(n) => (JenisIr::Int(*n), Tipe::Int),
        JenisEkspr::Float(x) => (JenisIr::Float(*x), Tipe::Float),
        JenisEkspr::Bool(b) => (JenisIr::Bool(*b), Tipe::Bool),
        JenisEkspr::Str(s) => (JenisIr::Str(s.clone()), Tipe::Str),
        JenisEkspr::Char(c) => (JenisIr::Char(*c), Tipe::Char),
        JenisEkspr::Nama(n) => {
            let (t, _) = env
                .cari(n)
                .ok_or_else(|| galat(e.pos, format!("nama '{}' belum didefinisikan", n)))?;
            (JenisIr::Nama(n.clone()), t)
        }
        JenisEkspr::Negasi(x) => {
            let x = turunkan_ekspr(x, env)?;
            let t = tipe_negasi(x.tipe.clone()).map_err(|m| galat(e.pos, m))?;
            (JenisIr::Negasi(Box::new(x)), t)
        }
        JenisEkspr::Tidak(x) => {
            let x = turunkan_ekspr(x, env)?;
            let t = tipe_tidak(x.tipe.clone()).map_err(|m| galat(e.pos, m))?;
            (JenisIr::Tidak(Box::new(x)), t)
        }
        JenisEkspr::Biner { op, kiri, kanan } => {
            let kiri = turunkan_ekspr(kiri, env)?;
            let kanan = turunkan_ekspr(kanan, env)?;
            let t = tipe_biner(*op, kiri.tipe.clone(), kanan.tipe.clone())
                .map_err(|m| galat(e.pos, m))?;
            let (kiri, kanan) = (Box::new(kiri), Box::new(kanan));
            (
                JenisIr::Biner {
                    op: *op,
                    kiri,
                    kanan,
                },
                t,
            )
        }
        JenisEkspr::Blok(b) => turunkan_blok(b, env)?,
        _ => return Err(galat(e.pos, "ekspresi ini belum dapat diturunkan ke IR")),
    };
    Ok(Ir { jenis, tipe })
}

fn turunkan_blok(b: &Blok, env: &mut Lingkungan) -> Result<(JenisIr, Tipe), Kesalahan> {
    env.masuk();
    let hasil = isi_blok(b, env);
    env.keluar();
    hasil
}

fn isi_blok(b: &Blok, env: &mut Lingkungan) -> Result<(JenisIr, Tipe), Kesalahan> {
    let mut pernyataan = Vec::new();
    for p in &b.pernyataan {
        match p {
            Pernyataan::Let {
                nama, ubah, nilai, ..
            } => {
                let nilai = turunkan_ekspr(nilai, env)?;
                env.definisikan(nama, nilai.tipe.clone(), *ubah);
                pernyataan.push(PernyataanIr::Let {
                    nama: nama.clone(),
                    ubah: *ubah,
                    nilai,
                });
            }
            Pernyataan::Ekspresi(x) => {
                pernyataan.push(PernyataanIr::Ekspresi(turunkan_ekspr(x, env)?))
            }
        }
    }
    let nilai = match &b.nilai {
        Some(x) => Some(Box::new(turunkan_ekspr(x, env)?)),
        None => None,
    };
    let tipe = nilai.as_ref().map_or(Tipe::Unit, |n| n.tipe.clone());
    Ok((JenisIr::Blok { pernyataan, nilai }, tipe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenisasi;
    use crate::parser::parse_ekspr;
    use crate::pemeriksa::periksa_ekspr;

    fn ir(src: &str) -> Result<Ir, Kesalahan> {
        let e = parse_ekspr(&tokenisasi(src)?)?;
        turunkan_ekspr(&e, &mut Lingkungan::baru())
    }

    fn salah(src: &str) -> (String, usize, usize) {
        let k = ir(src).unwrap_err();
        (k.pesan, k.baris, k.kolom)
    }

    fn lit(jenis: JenisIr, tipe: Tipe) -> Ir {
        Ir { jenis, tipe }
    }

    #[test]
    fn literal_membawa_tipe() {
        assert_eq!(ir("1").unwrap(), lit(JenisIr::Int(1), Tipe::Int));
        assert_eq!(ir("2.5").unwrap(), lit(JenisIr::Float(2.5), Tipe::Float));
        assert_eq!(ir("true").unwrap(), lit(JenisIr::Bool(true), Tipe::Bool));
        assert_eq!(
            ir("\"a\"").unwrap(),
            lit(JenisIr::Str("a".into()), Tipe::Str)
        );
        assert_eq!(ir("'c'").unwrap(), lit(JenisIr::Char('c'), Tipe::Char));
    }

    #[test]
    fn nama_diambil_dari_lingkungan() {
        let e = parse_ekspr(&tokenisasi("x").unwrap()).unwrap();
        let mut env = Lingkungan::baru();
        env.definisikan("x", Tipe::Float, false);
        let hasil = turunkan_ekspr(&e, &mut env).unwrap();
        assert_eq!(hasil, lit(JenisIr::Nama("x".into()), Tipe::Float));
    }

    #[test]
    fn nama_tak_ada_ditolak_berposisi() {
        let (pesan, b, k) = salah("1 + y");
        assert_eq!(pesan, "nama 'y' belum didefinisikan");
        assert_eq!((b, k), (1, 5));
    }

    #[test]
    fn negasi_dan_tidak() {
        let n = ir("-3").unwrap();
        assert_eq!(n.tipe, Tipe::Int);
        assert!(matches!(n.jenis, JenisIr::Negasi(_)));
        let t = ir("!false").unwrap();
        assert_eq!(t.tipe, Tipe::Bool);
        assert!(matches!(t.jenis, JenisIr::Tidak(_)));
        assert_eq!(salah("-true").0, "negasi '-' tidak dapat dipakai pada Bool");
        assert_eq!(salah("!1").0, "'!' tidak dapat dipakai pada Int");
    }

    #[test]
    fn biner_bersarang_mengikuti_presedensi() {
        let hasil = ir("1 + 2 * 3").unwrap();
        let satu = lit(JenisIr::Int(1), Tipe::Int);
        let kali = Ir {
            jenis: JenisIr::Biner {
                op: Op::Kali,
                kiri: Box::new(lit(JenisIr::Int(2), Tipe::Int)),
                kanan: Box::new(lit(JenisIr::Int(3), Tipe::Int)),
            },
            tipe: Tipe::Int,
        };
        let harap = Ir {
            jenis: JenisIr::Biner {
                op: Op::Tambah,
                kiri: Box::new(satu),
                kanan: Box::new(kali),
            },
            tipe: Tipe::Int,
        };
        assert_eq!(hasil, harap);
    }

    #[test]
    fn tipe_biner_perbandingan_dan_logika() {
        assert_eq!(ir("1 < 2").unwrap().tipe, Tipe::Bool);
        assert_eq!(ir("1.5 + 2.5").unwrap().tipe, Tipe::Float);
        assert_eq!(ir("1 == 1 && true").unwrap().tipe, Tipe::Bool);
        assert_eq!(ir("\"a\" == \"b\"").unwrap().tipe, Tipe::Bool);
    }

    #[test]
    fn biner_tipe_salah_ditolak() {
        let (pesan, b, k) = salah("1 + 2.0");
        assert!(
            pesan.contains("Int") && pesan.contains("Float"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn blok_dengan_let_dan_nilai() {
        let hasil = ir("{ let mut x = 1; x + 1 }").unwrap();
        assert_eq!(hasil.tipe, Tipe::Int);
        match hasil.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                assert_eq!(pernyataan.len(), 1);
                assert!(matches!(
                    &pernyataan[0],
                    PernyataanIr::Let { nama, ubah: true, .. } if nama == "x"
                ));
                assert_eq!(nilai.unwrap().tipe, Tipe::Int);
            }
            lain => panic!("bukan blok: {:?}", lain),
        }
    }

    #[test]
    fn blok_tanpa_nilai_bertipe_unit_dan_let_tidak_bocor() {
        assert_eq!(ir("{ }").unwrap().tipe, Tipe::Unit);
        assert_eq!(ir("{ 1; }").unwrap().tipe, Tipe::Unit);
        let e = parse_ekspr(&tokenisasi("{ let x = 1; x }").unwrap()).unwrap();
        let mut env = Lingkungan::baru();
        turunkan_ekspr(&e, &mut env).unwrap();
        assert_eq!(env.cari("x"), None);
    }

    #[test]
    fn blok_bersarang_bayangan_nama() {
        let hasil = ir("{ let x = 1; { let x = 2.5; x } }").unwrap();
        assert_eq!(hasil.tipe, Tipe::Float);
    }

    #[test]
    fn jenis_belum_didukung_ditolak_berposisi() {
        for src in ["if true { 1 } else { 2 }", "a.b", "f(1)", "1..2", "x = 1"] {
            let k = ir(src).unwrap_err();
            assert_eq!(
                k.pesan, "ekspresi ini belum dapat diturunkan ke IR",
                "{}",
                src
            );
        }
        assert_eq!(
            salah("if true { 1 } else { 2 }"),
            (
                "ekspresi ini belum dapat diturunkan ke IR".to_string(),
                1,
                1
            )
        );
        assert_eq!(salah("1 + (2..3)").2, 5);
    }

    #[test]
    fn tipe_ir_sama_dengan_hasil_pemeriksa() {
        let sumber = [
            "1 + 2 * 3",
            "-1.5",
            "!(1 < 2)",
            "{ let a = 2; let b = 3; a * b }",
            "\"x\" == \"y\"",
            "{ }",
        ];
        for src in sumber {
            let e = parse_ekspr(&tokenisasi(src).unwrap()).unwrap();
            let periksa = periksa_ekspr(&e, &mut Lingkungan::baru()).unwrap();
            let turun = turunkan_ekspr(&e, &mut Lingkungan::baru()).unwrap();
            assert_eq!(periksa, turun.tipe, "{}", src);
        }
    }
}
