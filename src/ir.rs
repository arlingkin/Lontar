//! IR sederhana (M4 langkah 1-6): pohon ekspresi berketik tanpa posisi, diturunkan dari AST
//! yang sudah lolos pemeriksa. Mencakup literal, nama, `-e`, `!e`, operator biner, blok dengan
//! `let`, `if`/`else`, `while`, `for` pada rentang, penugasan, `return`, panggilan fungsi, dan
//! program berisi `struct`, `enum`, dan fungsi tingkat atas (`turunkan`), literal struct, akses
//! medan, konstruksi varian `E::A`/`E::A(x)`, `match`, serta `impl` (metode dan fungsi terkait
//! beserta panggilannya); jenis lain ditolak berposisi.

use crate::kesalahan::Kesalahan;
use crate::parser::{
    Blok, Ekspr, Fungsi, JenisEkspr, JenisPola, Lengan, NamaTipe, Op, Pernyataan, Pola, Posisi,
    Program,
};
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
    /// `maka` berupa `Blok`; `lainnya` berupa `Blok` atau `Jika` (`else if`). Tipe = tipe
    /// `maka`; tanpa `lainnya` bertipe `()`.
    Jika {
        syarat: Box<Ir>,
        maka: Box<Ir>,
        lainnya: Option<Box<Ir>>,
    },
    Selama {
        syarat: Box<Ir>,
        badan: Box<Ir>,
    },
    /// `for nama in awal..akhir` (`termasuk`: `..=`); `nama` bertipe `Int` di `badan`.
    Untuk {
        nama: String,
        awal: Box<Ir>,
        akhir: Box<Ir>,
        termasuk: bool,
        badan: Box<Ir>,
    },
    Tugas {
        nama: String,
        nilai: Box<Ir>,
    },
    Balik(Option<Box<Ir>>),
    /// Panggilan fungsi tingkat atas; tipe = tipe balik fungsi.
    Panggil {
        fungsi: String,
        arg: Vec<Ir>,
    },
    /// `Nama { a: e, }`; `medan` menurut urutan penulisan (urutan evaluasi), tipe = `Tipe::Nama`.
    LiteralStruct {
        nama: String,
        medan: Vec<(String, Ir)>,
    },
    /// `objek.nama`; tipe = tipe medan.
    Medan {
        objek: Box<Ir>,
        nama: String,
    },
    /// `E::A` (`arg` kosong) atau `E::A(x, y)`; tipe = `Tipe::Nama(enumerasi)`.
    Varian {
        enumerasi: String,
        varian: String,
        arg: Vec<Ir>,
    },
    /// Panggilan metode atau fungsi terkait; tipe = tipe balik. `a.f(x)` menjadi `arg = [a, x]`
    /// (penerima = argumen pertama) dan `T::f(y)` menjadi `arg = [y]`.
    PanggilMetode {
        tipe: String,
        metode: String,
        arg: Vec<Ir>,
    },
    /// `match nilai { pola => badan, }`; `lengan` menurut urutan penulisan. Tipe = tipe badan
    /// lengan (semua sama), atau `()` bila tanpa lengan. Pengikat pola berlaku di badan lengan.
    Cocok {
        nilai: Box<Ir>,
        lengan: Vec<(PolaIr, Ir)>,
    },
}

/// Pola `match` dalam IR.
#[derive(Debug, Clone, PartialEq)]
pub enum PolaIr {
    /// Pola literal (`Int`, `Bool`, `Str`, `Char`) berupa `Ir` literal beserta tipenya.
    Literal(Ir),
    /// `_`.
    Bebas,
    /// Nama pengikat; tipenya = tipe bagian nilai yang dicocokkan.
    Ikat(String),
    /// `E::A` atau `E::A(p, q)`; `sub` kosong bila varian tanpa data.
    Varian {
        enumerasi: String,
        varian: String,
        sub: Vec<PolaIr>,
    },
}

/// Deklarasi `struct` dalam IR; `medan` menurut urutan deklarasi.
#[derive(Debug, Clone, PartialEq)]
pub struct StrukturIr {
    pub nama: String,
    pub medan: Vec<(String, Tipe)>,
}

/// Deklarasi `enum` dalam IR; `varian` menurut urutan deklarasi beserta tipe data tiap varian.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumIr {
    pub nama: String,
    pub varian: Vec<(String, Vec<Tipe>)>,
}

/// Fungsi tingkat atas dalam IR; `badan` berupa `Blok`.
#[derive(Debug, Clone, PartialEq)]
pub struct FungsiIr {
    pub nama: String,
    pub param: Vec<(String, Tipe)>,
    pub balik: Tipe,
    pub badan: Ir,
}

/// Metode (`penerima` = parameter pertama `fungsi` adalah `self` bertipe `tipe`) atau fungsi
/// terkait dari `impl tipe`. `fungsi.nama` = nama metode.
#[derive(Debug, Clone, PartialEq)]
pub struct MetodeIr {
    pub tipe: String,
    pub penerima: bool,
    pub fungsi: FungsiIr,
}

/// Program dalam IR (`struct`, `enum`, fungsi, dan metode dari `impl` menurut urutan penulisan).
#[derive(Debug, Clone, PartialEq)]
pub struct ProgramIr {
    pub struktur: Vec<StrukturIr>,
    pub enumerasi: Vec<EnumIr>,
    pub fungsi: Vec<FungsiIr>,
    pub metode: Vec<MetodeIr>,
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
        JenisEkspr::Jika {
            syarat,
            maka,
            lainnya,
        } => {
            let syarat = turunkan_bool(syarat, env, "if")?;
            let maka = blok_ir(maka, env)?;
            let (lainnya, tipe) = match lainnya {
                Some(l) => {
                    let l = turunkan_ekspr(l, env)?;
                    let t = if ir_berakhir_return(&maka) {
                        l.tipe.clone()
                    } else if ir_berakhir_return(&l) {
                        maka.tipe.clone()
                    } else if l.tipe != maka.tipe {
                        let pesan = format!(
                            "cabang else bertipe {} tidak cocok dengan cabang if bertipe {}",
                            l.tipe, maka.tipe
                        );
                        return Err(galat(e.pos, pesan));
                    } else {
                        maka.tipe.clone()
                    };
                    (Some(Box::new(l)), t)
                }
                None => (None, Tipe::Unit),
            };
            let (syarat, maka) = (Box::new(syarat), Box::new(maka));
            (
                JenisIr::Jika {
                    syarat,
                    maka,
                    lainnya,
                },
                tipe,
            )
        }
        JenisEkspr::Selama { syarat, badan } => {
            let syarat = Box::new(turunkan_bool(syarat, env, "while")?);
            let badan = Box::new(blok_ir(badan, env)?);
            (JenisIr::Selama { syarat, badan }, Tipe::Unit)
        }
        JenisEkspr::Untuk { nama, iter, badan } => {
            let (awal, akhir, termasuk) = match &iter.jenis {
                JenisEkspr::Rentang {
                    awal,
                    akhir,
                    termasuk,
                } => (awal, akhir, *termasuk),
                _ => {
                    let pesan = "for hanya dapat berulang pada rentang (a..b atau a..=b)";
                    return Err(galat(iter.pos, pesan));
                }
            };
            let awal = Box::new(turunkan_ekspr(awal, env)?);
            let akhir = Box::new(turunkan_ekspr(akhir, env)?);
            env.masuk();
            env.definisikan(nama, Tipe::Int, false);
            let badan = blok_ir(badan, env);
            env.keluar();
            let jenis = JenisIr::Untuk {
                nama: nama.clone(),
                awal,
                akhir,
                termasuk,
                badan: Box::new(badan?),
            };
            (jenis, Tipe::Unit)
        }
        JenisEkspr::Tugas { sasaran, nilai } => {
            let nama = match &sasaran.jenis {
                JenisEkspr::Nama(n) => n,
                _ => return Err(galat(sasaran.pos, "sasaran penugasan harus berupa nama")),
            };
            if env.cari(nama).is_none() {
                let pesan = format!("nama '{}' belum didefinisikan", nama);
                return Err(galat(sasaran.pos, pesan));
            }
            let nilai = Box::new(turunkan_ekspr(nilai, env)?);
            (
                JenisIr::Tugas {
                    nama: nama.clone(),
                    nilai,
                },
                Tipe::Unit,
            )
        }
        JenisEkspr::Balik(nilai) => {
            let nilai = match nilai {
                Some(n) => Some(Box::new(turunkan_ekspr(n, env)?)),
                None => None,
            };
            (JenisIr::Balik(nilai), Tipe::Unit)
        }
        JenisEkspr::Panggil { fungsi, arg } => {
            if let JenisEkspr::Jalur { tipe, nama } = &fungsi.jenis {
                if varian_data(fungsi.pos, tipe, nama, env).is_ok() {
                    let mut hasil = Vec::new();
                    for a in arg {
                        hasil.push(turunkan_ekspr(a, env)?);
                    }
                    let jenis = JenisIr::Varian {
                        enumerasi: tipe.clone(),
                        varian: nama.clone(),
                        arg: hasil,
                    };
                    let tipe = Tipe::Nama(tipe.clone());
                    return Ok(Ir { jenis, tipe });
                }
                if let Some((false, _, balik)) = env.cari_metode(tipe, nama) {
                    let mut hasil = Vec::new();
                    for a in arg {
                        hasil.push(turunkan_ekspr(a, env)?);
                    }
                    let jenis = JenisIr::PanggilMetode {
                        tipe: tipe.clone(),
                        metode: nama.clone(),
                        arg: hasil,
                    };
                    return Ok(Ir { jenis, tipe: balik });
                }
            }
            if let JenisEkspr::Akses { objek, nama } = &fungsi.jenis {
                let objek = turunkan_ekspr(objek, env)?;
                let tipe = match &objek.tipe {
                    Tipe::Nama(n) => n.clone(),
                    t => {
                        let pesan = format!("tipe {} tidak punya metode '{}'", t, nama);
                        return Err(galat(fungsi.pos, pesan));
                    }
                };
                let balik = match env.cari_metode(&tipe, nama) {
                    Some((true, _, balik)) => balik,
                    _ => {
                        let pesan = format!("tipe '{}' tidak punya metode '{}'", tipe, nama);
                        return Err(galat(fungsi.pos, pesan));
                    }
                };
                let mut hasil = vec![objek];
                for a in arg {
                    hasil.push(turunkan_ekspr(a, env)?);
                }
                let jenis = JenisIr::PanggilMetode {
                    tipe,
                    metode: nama.clone(),
                    arg: hasil,
                };
                return Ok(Ir { jenis, tipe: balik });
            }
            let nama = match &fungsi.jenis {
                JenisEkspr::Nama(n) => n,
                _ => return Err(galat(e.pos, "ekspresi ini belum dapat diturunkan ke IR")),
            };
            if nama.as_str() == "cetak" {
                let mut hasil = Vec::new();
                for a in arg {
                    hasil.push(turunkan_ekspr(a, env)?);
                }
                let jenis = JenisIr::Panggil {
                    fungsi: nama.clone(),
                    arg: hasil,
                };
                return Ok(Ir {
                    jenis,
                    tipe: Tipe::Unit,
                });
            }
            let (_, balik) = env.cari_fungsi(nama).ok_or_else(|| {
                galat(fungsi.pos, format!("fungsi '{}' belum didefinisikan", nama))
            })?;
            let mut hasil = Vec::new();
            for a in arg {
                hasil.push(turunkan_ekspr(a, env)?);
            }
            let jenis = JenisIr::Panggil {
                fungsi: nama.clone(),
                arg: hasil,
            };
            (jenis, balik)
        }
        JenisEkspr::LiteralStruct { nama, isi } => {
            if env.cari_struktur(nama).is_none() {
                return Err(galat(e.pos, format!("tipe '{}' tidak dikenal", nama)));
            }
            let mut medan = Vec::new();
            for (m, nilai) in isi {
                medan.push((m.clone(), turunkan_ekspr(nilai, env)?));
            }
            let jenis = JenisIr::LiteralStruct {
                nama: nama.clone(),
                medan,
            };
            (jenis, Tipe::Nama(nama.clone()))
        }
        JenisEkspr::Akses { objek, nama } => {
            let objek = turunkan_ekspr(objek, env)?;
            let medan = match &objek.tipe {
                Tipe::Nama(n) => env.cari_struktur(n),
                _ => None,
            };
            let medan = medan.ok_or_else(|| {
                let pesan = format!("akses '.' hanya untuk struct, bukan {}", objek.tipe);
                galat(e.pos, pesan)
            })?;
            let tipe = medan
                .into_iter()
                .find(|(m, _)| m == nama)
                .map(|(_, t)| t)
                .ok_or_else(|| {
                    let pesan = format!("struct '{}' tidak punya medan '{}'", objek.tipe, nama);
                    galat(e.pos, pesan)
                })?;
            let jenis = JenisIr::Medan {
                objek: Box::new(objek),
                nama: nama.clone(),
            };
            (jenis, tipe)
        }
        JenisEkspr::Jalur { tipe, nama } => {
            varian_data(e.pos, tipe, nama, env)?;
            let jenis = JenisIr::Varian {
                enumerasi: tipe.clone(),
                varian: nama.clone(),
                arg: Vec::new(),
            };
            (jenis, Tipe::Nama(tipe.clone()))
        }
        JenisEkspr::Cocok { nilai, lengan } => {
            let nilai = turunkan_ekspr(nilai, env)?;
            let mut hasil = Vec::new();
            let mut tipe_lengan: Option<Tipe> = None;
            for c in lengan {
                env.masuk();
                let r = turunkan_lengan(c, &nilai.tipe, env);
                env.keluar();
                let (pola, badan) = r?;
                if !ir_berakhir_return(&badan) {
                    match &tipe_lengan {
                        None => tipe_lengan = Some(badan.tipe.clone()),
                        Some(t) if *t != badan.tipe => {
                            let pesan = format!(
                                "cabang match bertipe {} tidak cocok dengan cabang pertama bertipe {}",
                                badan.tipe, t
                            );
                            return Err(galat(c.badan.pos, pesan));
                        }
                        Some(_) => {}
                    }
                }
                hasil.push((pola, badan));
            }
            let tipe = tipe_lengan.unwrap_or(Tipe::Unit);
            let jenis = JenisIr::Cocok {
                nilai: Box::new(nilai),
                lengan: hasil,
            };
            (jenis, tipe)
        }
        _ => return Err(galat(e.pos, "ekspresi ini belum dapat diturunkan ke IR")),
    };
    Ok(Ir { jenis, tipe })
}

/// Apakah ekspresi IR pasti berakhir dengan `return`.
pub(crate) fn ir_berakhir_return(ir: &Ir) -> bool {
    match &ir.jenis {
        JenisIr::Balik(_) => true,
        JenisIr::Blok { pernyataan, nilai } => match (nilai.as_deref(), pernyataan.last()) {
            (Some(n), _) => ir_berakhir_return(n),
            (None, Some(PernyataanIr::Ekspresi(e))) => ir_berakhir_return(e),
            _ => false,
        },
        JenisIr::Jika {
            maka,
            lainnya: Some(l),
            ..
        } => ir_berakhir_return(maka) && ir_berakhir_return(l),
        JenisIr::Cocok { lengan, .. } => {
            !lengan.is_empty() && lengan.iter().all(|(_, b)| ir_berakhir_return(b))
        }
        _ => false,
    }
}

/// Tipe data varian `tipe::nama`; kesalahan bila `tipe` bukan `enum` atau tanpa varian itu.
fn varian_data(
    pos: Posisi,
    tipe: &str,
    nama: &str,
    env: &Lingkungan,
) -> Result<Vec<Tipe>, Kesalahan> {
    let varian = match env.cari_enum(tipe) {
        Some(v) => v,
        None => return Err(galat(pos, format!("tipe '{}' bukan enum", tipe))),
    };
    for (n, data) in varian {
        if n == nama {
            return Ok(data);
        }
    }
    Err(galat(
        pos,
        format!("enum '{}' tidak punya varian '{}'", tipe, nama),
    ))
}

/// Pola terhadap tipe nilai `t`; pengikatnya didefinisikan di `env` (tidak `mut`).
fn turunkan_pola(p: &Pola, t: &Tipe, env: &mut Lingkungan) -> Result<PolaIr, Kesalahan> {
    let literal = |jenis: JenisIr, tipe: Tipe| PolaIr::Literal(Ir { jenis, tipe });
    Ok(match &p.jenis {
        JenisPola::Semua => PolaIr::Bebas,
        JenisPola::Int(n) => literal(JenisIr::Int(*n), Tipe::Int),
        JenisPola::Bool(b) => literal(JenisIr::Bool(*b), Tipe::Bool),
        JenisPola::Str(s) => literal(JenisIr::Str(s.clone()), Tipe::Str),
        JenisPola::Char(c) => literal(JenisIr::Char(*c), Tipe::Char),
        JenisPola::Nama(n) => {
            env.definisikan(n, t.clone(), false);
            PolaIr::Ikat(n.clone())
        }
        JenisPola::Varian { tipe, nama, isi } => {
            let data = varian_data(p.pos, tipe, nama, env)?;
            let mut sub = Vec::new();
            for (sp, d) in isi.iter().zip(&data) {
                sub.push(turunkan_pola(sp, d, env)?);
            }
            PolaIr::Varian {
                enumerasi: tipe.clone(),
                varian: nama.clone(),
                sub,
            }
        }
    })
}

/// Satu lengan `match`: pola (pengikat berlaku di badan), lalu badan.
fn turunkan_lengan(c: &Lengan, t: &Tipe, env: &mut Lingkungan) -> Result<(PolaIr, Ir), Kesalahan> {
    let pola = turunkan_pola(&c.pola, t, env)?;
    let badan = turunkan_ekspr(&c.badan, env)?;
    Ok((pola, badan))
}

/// Tipe dasar dulu, lalu `struct`/`enum` terdaftar; selain itu kesalahan di posisi nama tipe.
fn selesaikan(n: &NamaTipe, env: &Lingkungan) -> Result<Tipe, Kesalahan> {
    if let Some(t) = Tipe::dari_nama(&n.nama) {
        return Ok(t);
    }
    if env.punya_tipe(&n.nama) {
        return Ok(Tipe::Nama(n.nama.clone()));
    }
    Err(galat(n.pos, format!("tipe '{}' tidak dikenal", n.nama)))
}

fn tanda_tangan(f: &Fungsi, env: &Lingkungan) -> Result<(Vec<Tipe>, Tipe), Kesalahan> {
    let mut param = Vec::new();
    for p in &f.param {
        param.push(selesaikan(&p.tipe, env)?);
    }
    let balik = match &f.balik {
        Some(n) => selesaikan(n, env)?,
        None => Tipe::Unit,
    };
    Ok((param, balik))
}

/// Fungsi atau metode: `penerima` (tipe `self`) didefinisikan dulu dan menjadi parameter pertama.
fn turunkan_fungsi(
    f: &Fungsi,
    tanda: (Vec<Tipe>, Tipe),
    penerima: Option<Tipe>,
    env: &mut Lingkungan,
) -> Result<FungsiIr, Kesalahan> {
    let (tipe_param, balik) = tanda;
    env.masuk();
    let mut param = Vec::new();
    if let Some(t) = penerima {
        env.definisikan("self", t.clone(), false);
        param.push(("self".to_string(), t));
    }
    for (q, t) in f.param.iter().zip(tipe_param) {
        env.definisikan(&q.nama, t.clone(), false);
        param.push((q.nama.clone(), t));
    }
    let badan = blok_ir(&f.badan, env);
    env.keluar();
    Ok(FungsiIr {
        nama: f.nama.clone(),
        param,
        balik,
        badan: badan?,
    })
}

/// Menurunkan program yang sudah lolos `periksa_program`. Nama `struct`/`enum` didaftarkan dulu,
/// lalu medan `struct` dan varian `enum`. Tanda tangan semua fungsi dan metode dikumpulkan dulu,
/// sehingga panggilan boleh mendahului definisi dan rekursi sah.
pub fn turunkan(p: &Program) -> Result<ProgramIr, Kesalahan> {
    let mut env = Lingkungan::baru();
    for st in &p.struktur {
        env.definisikan_tipe(&st.nama);
    }
    for en in &p.enumerasi {
        env.definisikan_tipe(&en.nama);
    }
    let mut struktur = Vec::new();
    for st in &p.struktur {
        let mut medan = Vec::new();
        for m in &st.medan {
            medan.push((m.nama.clone(), selesaikan(&m.tipe, &env)?));
        }
        env.definisikan_struktur(&st.nama, medan.clone());
        struktur.push(StrukturIr {
            nama: st.nama.clone(),
            medan,
        });
    }
    let mut enumerasi = Vec::new();
    for en in &p.enumerasi {
        let mut varian = Vec::new();
        for v in &en.varian {
            let mut data = Vec::new();
            for d in &v.data {
                data.push(selesaikan(d, &env)?);
            }
            varian.push((v.nama.clone(), data));
        }
        env.definisikan_enum(&en.nama, varian.clone());
        enumerasi.push(EnumIr {
            nama: en.nama.clone(),
            varian,
        });
    }
    let mut tanda = Vec::new();
    for f in &p.fungsi {
        let t = tanda_tangan(f, &env)?;
        env.definisikan_fungsi(&f.nama, t.0.clone(), t.1.clone());
        tanda.push(t);
    }
    let mut tanda_impl = Vec::new();
    for im in &p.impls {
        let untuk = &im.untuk.nama;
        if !env.punya_tipe(untuk) {
            let pesan = format!("tipe '{}' tidak dikenal", untuk);
            return Err(galat(im.untuk.pos, pesan));
        }
        let mut ttd = Vec::new();
        for f in &im.fungsi {
            let t = tanda_tangan(f, &env)?;
            env.definisikan_metode(untuk, &f.nama, f.penerima, t.0.clone(), t.1.clone());
            ttd.push(t);
        }
        tanda_impl.push(ttd);
    }
    let mut fungsi = Vec::new();
    for (f, t) in p.fungsi.iter().zip(tanda) {
        fungsi.push(turunkan_fungsi(f, t, None, &mut env)?);
    }
    let mut metode = Vec::new();
    for (im, ttd) in p.impls.iter().zip(tanda_impl) {
        for (f, t) in im.fungsi.iter().zip(ttd) {
            let penerima = f.penerima.then(|| Tipe::Nama(im.untuk.nama.clone()));
            metode.push(MetodeIr {
                tipe: im.untuk.nama.clone(),
                penerima: f.penerima,
                fungsi: turunkan_fungsi(f, t, penerima, &mut env)?,
            });
        }
    }
    Ok(ProgramIr {
        struktur,
        enumerasi,
        fungsi,
        metode,
    })
}

/// Syarat `if`/`while`: harus bertipe `Bool`.
fn turunkan_bool(e: &Ekspr, env: &mut Lingkungan, apa: &str) -> Result<Ir, Kesalahan> {
    let ir = turunkan_ekspr(e, env)?;
    if ir.tipe != Tipe::Bool {
        let pesan = format!("syarat {} harus Bool, bukan {}", apa, ir.tipe);
        return Err(galat(e.pos, pesan));
    }
    Ok(ir)
}

/// Blok sebagai `Ir` (jenis `Blok` beserta tipenya).
fn blok_ir(b: &Blok, env: &mut Lingkungan) -> Result<Ir, Kesalahan> {
    let (jenis, tipe) = turunkan_blok(b, env)?;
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
        let pesan = "ekspresi ini belum dapat diturunkan ke IR";
        for src in ["f(1)(2)", "E::f(1)", "1..2"] {
            assert_eq!(ir(src).unwrap_err().pesan, pesan, "{}", src);
        }
        assert_eq!(salah("f(1)(2)"), (pesan.to_string(), 1, 1));
        assert_eq!(salah("1 + (2..3)").2, 5);
    }

    fn dalam_blok(src: &str) -> Result<Ir, Kesalahan> {
        ir(&format!("{{ let mut x = 0; {} }}", src))
    }

    fn nilai_blok(hasil: Ir) -> Ir {
        match hasil.jenis {
            JenisIr::Blok { nilai, .. } => *nilai.expect("blok tanpa nilai"),
            lain => panic!("bukan blok: {:?}", lain),
        }
    }

    #[test]
    fn jika_dengan_else_bertipe_cabang() {
        let h = ir("if true { 1 } else { 2 }").unwrap();
        assert_eq!(h.tipe, Tipe::Int);
        match h.jenis {
            JenisIr::Jika {
                syarat,
                maka,
                lainnya,
            } => {
                assert_eq!(syarat.tipe, Tipe::Bool);
                assert!(matches!(maka.jenis, JenisIr::Blok { .. }));
                assert!(matches!(lainnya.unwrap().jenis, JenisIr::Blok { .. }));
            }
            lain => panic!("bukan jika: {:?}", lain),
        }
    }

    #[test]
    fn jika_tanpa_else_unit_dan_else_if_bersarang() {
        assert_eq!(ir("if true { }").unwrap().tipe, Tipe::Unit);
        let h = ir("if false { 1 } else if true { 2 } else { 3 }").unwrap();
        assert_eq!(h.tipe, Tipe::Int);
        match h.jenis {
            JenisIr::Jika { lainnya, .. } => {
                assert!(matches!(lainnya.unwrap().jenis, JenisIr::Jika { .. }))
            }
            lain => panic!("bukan jika: {:?}", lain),
        }
    }

    #[test]
    fn jika_syarat_bukan_bool_atau_cabang_beda_tipe_ditolak() {
        let (pesan, b, k) = salah("if 1 { 2 } else { 3 }");
        assert_eq!(pesan, "syarat if harus Bool, bukan Int");
        assert_eq!((b, k), (1, 4));
        let (pesan, b, k) = salah("if true { 1 } else { 2.5 }");
        assert!(pesan.contains("cabang else bertipe Float"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn selama_bertipe_unit_dan_syarat_diperiksa() {
        let h = dalam_blok("while x < 3 { x = x + 1 }").unwrap();
        assert_eq!(h.tipe, Tipe::Unit);
        let (pesan, _, _) = salah("while 1 { }");
        assert_eq!(pesan, "syarat while harus Bool, bukan Int");
    }

    #[test]
    fn untuk_rentang_variabel_int_dan_tidak_bocor() {
        let h = dalam_blok("for i in 0..=3 { x = x + i }; x").unwrap();
        assert_eq!(h.tipe, Tipe::Int);
        let untuk = match &h.jenis {
            JenisIr::Blok { pernyataan, .. } => match &pernyataan[1] {
                PernyataanIr::Ekspresi(e) => e.clone(),
                lain => panic!("bukan ekspresi: {:?}", lain),
            },
            lain => panic!("bukan blok: {:?}", lain),
        };
        assert_eq!(untuk.tipe, Tipe::Unit);
        assert!(matches!(
            untuk.jenis,
            JenisIr::Untuk { ref nama, termasuk: true, .. } if nama == "i"
        ));
        let (pesan, _, _) = salah("{ for i in 0..2 { }; i }");
        assert_eq!(pesan, "nama 'i' belum didefinisikan");
    }

    #[test]
    fn untuk_bukan_rentang_ditolak() {
        let (pesan, b, k) = salah("for i in 5 { }");
        assert!(
            pesan.starts_with("for hanya dapat berulang pada rentang"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 10));
    }

    #[test]
    fn tugas_bertipe_unit_dan_nama_harus_ada() {
        let h = dalam_blok("x = x + 1;").unwrap();
        match h.jenis {
            JenisIr::Blok { pernyataan, .. } => match &pernyataan[1] {
                PernyataanIr::Ekspresi(e) => {
                    assert_eq!(e.tipe, Tipe::Unit);
                    assert!(matches!(&e.jenis, JenisIr::Tugas { nama, .. } if nama == "x"));
                }
                lain => panic!("bukan ekspresi: {:?}", lain),
            },
            lain => panic!("bukan blok: {:?}", lain),
        }
        let (pesan, b, k) = salah("y = 1");
        assert_eq!(pesan, "nama 'y' belum didefinisikan");
        assert_eq!((b, k), (1, 1));
    }

    #[test]
    fn balik_dengan_dan_tanpa_nilai() {
        let h = ir("return 5").unwrap();
        assert_eq!(h.tipe, Tipe::Unit);
        assert!(matches!(h.jenis, JenisIr::Balik(Some(ref n)) if n.tipe == Tipe::Int));
        assert!(matches!(ir("return").unwrap().jenis, JenisIr::Balik(None)));
    }

    #[test]
    fn kontrol_alur_bersarang_dalam_blok() {
        let h = dalam_blok("for i in 0..4 { if i % 2 == 0 { x = x + i } else { x = x - 1 } }; x")
            .unwrap();
        assert_eq!(nilai_blok(h).tipe, Tipe::Int);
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
            "{ let mut x = 0; while x < 3 { x = x + 1 }; x }",
            "{ let mut s = 0; for i in 1..=3 { s = s + i }; s }",
            "if 1 < 2 { 1.5 } else { 2.5 }",
            "if true { }",
        ];
        for src in sumber {
            let e = parse_ekspr(&tokenisasi(src).unwrap()).unwrap();
            let periksa = periksa_ekspr(&e, &mut Lingkungan::baru()).unwrap();
            let turun = turunkan_ekspr(&e, &mut Lingkungan::baru()).unwrap();
            assert_eq!(periksa, turun.tipe, "{}", src);
        }
    }

    fn program(src: &str) -> Result<ProgramIr, Kesalahan> {
        let p = crate::parser::parse_program(&tokenisasi(src)?)?;
        crate::pemeriksa::periksa_program(&p)?;
        turunkan(&p)
    }

    #[test]
    fn fungsi_tanpa_dan_dengan_parameter() {
        let h = program("fn nol() { } fn tambah(a: i32, b: i32) -> i32 { a + b }").unwrap();
        assert_eq!(h.fungsi.len(), 2);
        assert_eq!(h.fungsi[0].nama, "nol");
        assert!(h.fungsi[0].param.is_empty());
        assert_eq!(h.fungsi[0].balik, Tipe::Unit);
        assert_eq!(h.fungsi[0].badan.tipe, Tipe::Unit);
        let t = &h.fungsi[1];
        let param = vec![("a".to_string(), Tipe::Int), ("b".to_string(), Tipe::Int)];
        assert_eq!(t.param, param);
        assert_eq!(t.balik, Tipe::Int);
        assert_eq!(t.badan.tipe, Tipe::Int);
    }

    fn nilai_badan(f: &FungsiIr) -> &Ir {
        match &f.badan.jenis {
            JenisIr::Blok { nilai, .. } => nilai.as_deref().expect("badan tanpa nilai"),
            lain => panic!("bukan blok: {:?}", lain),
        }
    }

    #[test]
    fn panggilan_bertipe_balik_fungsi() {
        let h = program("fn dua() -> i32 { 2 } fn f() -> i32 { dua() + 1 }").unwrap();
        match &nilai_badan(&h.fungsi[1]).jenis {
            JenisIr::Biner { kiri, .. } => {
                assert_eq!(kiri.tipe, Tipe::Int);
                assert!(matches!(&kiri.jenis, JenisIr::Panggil { fungsi, arg }
                    if fungsi == "dua" && arg.is_empty()));
            }
            lain => panic!("bukan biner: {:?}", lain),
        }
    }

    #[test]
    fn panggilan_membawa_argumen_bertipe() {
        let h =
            program("fn g(a: f64, b: bool) -> f64 { a } fn f() -> f64 { g(1.5, true) }").unwrap();
        let n = nilai_badan(&h.fungsi[1]);
        assert_eq!(n.tipe, Tipe::Float);
        match &n.jenis {
            JenisIr::Panggil { arg, .. } => {
                assert_eq!(arg[0].tipe, Tipe::Float);
                assert_eq!(arg[1].tipe, Tipe::Bool);
            }
            lain => panic!("bukan panggilan: {:?}", lain),
        }
    }

    #[test]
    fn rekursi_dan_panggilan_sebelum_definisi() {
        let h = program(
            "fn utama() -> i32 { fakt(3) } \
             fn fakt(n: i32) -> i32 { if n <= 1 { return 1 }; n * fakt(n - 1) }",
        )
        .unwrap();
        assert_eq!(h.fungsi[0].badan.tipe, Tipe::Int);
        assert_eq!(h.fungsi[1].balik, Tipe::Int);
    }

    #[test]
    fn parameter_terlihat_di_badan() {
        let h = program("fn f(x: i32) -> i32 { let y = x * 2; y }").unwrap();
        assert_eq!(nilai_badan(&h.fungsi[0]).tipe, Tipe::Int);
    }

    #[test]
    fn tipe_ir_program_sama_dengan_pemeriksa() {
        let h = program("fn a(x: i32) -> bool { x > 0 } fn b() -> bool { a(1) && !a(2) }").unwrap();
        for f in &h.fungsi {
            assert_eq!(f.badan.tipe, f.balik);
        }
    }

    #[test]
    fn struct_didaftarkan_dengan_medan_bertipe() {
        let h = program("struct Q { b: bool }\nstruct P { a: i32, q: Q, x: f64 }").unwrap();
        assert_eq!(h.struktur.len(), 2);
        assert_eq!(h.struktur[1].nama, "P");
        let medan = vec![
            ("a".to_string(), Tipe::Int),
            ("q".to_string(), Tipe::Nama("Q".into())),
            ("x".to_string(), Tipe::Float),
        ];
        assert_eq!(h.struktur[1].medan, medan);
    }

    #[test]
    fn tipe_pengguna_pada_parameter_dan_balik() {
        let h = program(
            "fn buat() -> P { P { a: 1 } } fn ambil(p: P) -> i32 { p.a } struct P { a: i32 }",
        )
        .unwrap();
        assert_eq!(h.fungsi[0].balik, Tipe::Nama("P".into()));
        assert_eq!(h.fungsi[1].param[0].1, Tipe::Nama("P".into()));
        assert_eq!(nilai_badan(&h.fungsi[0]).tipe, Tipe::Nama("P".into()));
        assert_eq!(nilai_badan(&h.fungsi[1]).tipe, Tipe::Int);
    }

    #[test]
    fn literal_struct_menurut_urutan_penulisan() {
        let h =
            program("struct P { a: i32, b: bool } fn f() -> P { P { b: true, a: 1 } }").unwrap();
        match &nilai_badan(&h.fungsi[0]).jenis {
            JenisIr::LiteralStruct { nama, medan } => {
                assert_eq!(nama, "P");
                assert_eq!(medan[0].0, "b");
                assert_eq!(medan[0].1.tipe, Tipe::Bool);
                assert_eq!(medan[1].0, "a");
                assert_eq!(medan[1].1.tipe, Tipe::Int);
            }
            lain => panic!("bukan literal struct: {:?}", lain),
        }
    }

    #[test]
    fn akses_medan_bersarang() {
        let h = program(
            "struct Q { b: f64 } struct P { q: Q } \
             fn f(p: P) -> f64 { let q = p.q; q.b + p.q.b }",
        )
        .unwrap();
        assert_eq!(nilai_badan(&h.fungsi[0]).tipe, Tipe::Float);
        let h =
            program("struct Q { b: f64 } struct P { q: Q } fn f(p: P) -> f64 { p.q.b }").unwrap();
        match &nilai_badan(&h.fungsi[0]).jenis {
            JenisIr::Medan { objek, nama } => {
                assert_eq!(nama, "b");
                assert_eq!(objek.tipe, Tipe::Nama("Q".into()));
            }
            lain => panic!("bukan akses medan: {:?}", lain),
        }
    }

    #[test]
    fn tipe_ir_struct_sama_dengan_pemeriksa() {
        let h = program(
            "struct P { a: i32 } fn f(p: P) -> i32 { p.a + 1 } fn g() -> P { P { a: f(P { a: 2 }) } }",
        )
        .unwrap();
        for f in &h.fungsi {
            assert_eq!(f.badan.tipe, f.balik);
        }
    }

    #[test]
    fn enum_didaftarkan_dengan_varian_bertipe() {
        let h = program("enum E { A, B(i32, bool) }\nenum F { X(E) }").unwrap();
        assert_eq!(h.enumerasi.len(), 2);
        assert_eq!(h.enumerasi[0].nama, "E");
        let varian = vec![
            ("A".to_string(), vec![]),
            ("B".to_string(), vec![Tipe::Int, Tipe::Bool]),
        ];
        assert_eq!(h.enumerasi[0].varian, varian);
        let data = vec![Tipe::Nama("E".into())];
        assert_eq!(h.enumerasi[1].varian, vec![("X".to_string(), data)]);
    }

    #[test]
    fn enum_bebas_urutan_deklarasi_dan_dipakai_struct() {
        let h = program("fn f(p: P) -> E { p.e } struct P { e: E } enum E { A }").unwrap();
        assert_eq!(h.fungsi[0].balik, Tipe::Nama("E".into()));
        assert_eq!(h.struktur[0].medan[0].1, Tipe::Nama("E".into()));
    }

    #[test]
    fn konstruksi_varian_tanpa_dan_dengan_data() {
        let src = "enum E { A, B(i32) } fn a() -> E { E::A } fn b() -> E { E::B(7) }";
        let h = program(src).unwrap();
        let a = nilai_badan(&h.fungsi[0]);
        assert_eq!(a.tipe, Tipe::Nama("E".into()));
        assert!(
            matches!(&a.jenis, JenisIr::Varian { enumerasi, varian, arg }
            if enumerasi == "E" && varian == "A" && arg.is_empty())
        );
        let b = nilai_badan(&h.fungsi[1]);
        assert_eq!(b.tipe, Tipe::Nama("E".into()));
        match &b.jenis {
            JenisIr::Varian { varian, arg, .. } => {
                assert_eq!(varian, "B");
                assert_eq!(arg[0], lit(JenisIr::Int(7), Tipe::Int));
            }
            lain => panic!("bukan varian: {:?}", lain),
        }
    }

    #[test]
    fn match_dengan_pola_varian_dan_pengikat() {
        let h = program(
            "enum E { A, B(i32) } \
             fn f(e: E) -> i32 { match e { E::A => 0, E::B(1) => 1, E::B(n) => n, } }",
        )
        .unwrap();
        let m = nilai_badan(&h.fungsi[0]);
        assert_eq!(m.tipe, Tipe::Int);
        let (nilai, lengan) = match &m.jenis {
            JenisIr::Cocok { nilai, lengan } => (nilai, lengan),
            lain => panic!("bukan match: {:?}", lain),
        };
        assert_eq!(nilai.tipe, Tipe::Nama("E".into()));
        assert_eq!(lengan.len(), 3);
        assert!(matches!(&lengan[0].0, PolaIr::Varian { varian, sub, .. }
            if varian == "A" && sub.is_empty()));
        assert!(matches!(&lengan[1].0, PolaIr::Varian { sub, .. }
            if matches!(&sub[0], PolaIr::Literal(l) if l.jenis == JenisIr::Int(1))));
        assert!(matches!(&lengan[2].0, PolaIr::Varian { sub, .. }
            if sub[0] == PolaIr::Ikat("n".into())));
        assert_eq!(lengan[2].1, lit(JenisIr::Nama("n".into()), Tipe::Int));
    }

    #[test]
    fn match_pola_literal_pengikat_dan_bebas() {
        let h = program("fn f(n: i32) -> bool { match n { 0 => true, x => x > 5, } }").unwrap();
        let m = nilai_badan(&h.fungsi[0]);
        assert_eq!(m.tipe, Tipe::Bool);
        match &m.jenis {
            JenisIr::Cocok { lengan, .. } => {
                let nol = PolaIr::Literal(lit(JenisIr::Int(0), Tipe::Int));
                assert_eq!(lengan[0].0, nol);
                assert_eq!(lengan[1].0, PolaIr::Ikat("x".into()));
                assert_eq!(lengan[1].1.tipe, Tipe::Bool);
            }
            lain => panic!("bukan match: {:?}", lain),
        }
        let h = program("fn g(s: str) -> i32 { match s { \"a\" => 1, _ => 2, } }").unwrap();
        match &nilai_badan(&h.fungsi[0]).jenis {
            JenisIr::Cocok { lengan, .. } => {
                let a = PolaIr::Literal(lit(JenisIr::Str("a".into()), Tipe::Str));
                assert_eq!(lengan[0].0, a);
                assert_eq!(lengan[1].0, PolaIr::Bebas);
            }
            lain => panic!("bukan match: {:?}", lain),
        }
    }

    #[test]
    fn pengikat_match_tidak_bocor_dan_tipe_lengan() {
        let mut env = Lingkungan::baru();
        let e = parse_ekspr(&tokenisasi("match 1 { x => x, }").unwrap()).unwrap();
        let h = turunkan_ekspr(&e, &mut env).unwrap();
        assert_eq!(h.tipe, Tipe::Int);
        assert!(env.cari("x").is_none());
    }

    #[test]
    fn lengan_beda_tipe_ditolak_berposisi() {
        let (pesan, baris, kolom) = salah("match 1 { 0 => 1, _ => 2.5, }");
        assert!(pesan.starts_with("cabang match bertipe"));
        assert_eq!((baris, kolom), (1, 24));
    }

    #[test]
    fn jalur_dan_varian_tak_dikenal_ditolak() {
        assert_eq!(salah("E::A"), ("tipe 'E' bukan enum".to_string(), 1, 1));
        let mut env = Lingkungan::baru();
        env.definisikan_tipe("E");
        env.definisikan_enum("E", vec![("A".to_string(), vec![])]);
        let e = parse_ekspr(&tokenisasi("E::Z").unwrap()).unwrap();
        let k = turunkan_ekspr(&e, &mut env).unwrap_err();
        assert_eq!(k.pesan, "enum 'E' tidak punya varian 'Z'");
    }

    #[test]
    fn tipe_ir_enum_sama_dengan_pemeriksa() {
        let src = "enum E { A, B(i32) } \
                   fn f(e: E) -> i32 { match e { E::A => 0, E::B(n) => n, } } \
                   fn g() -> i32 { f(E::B(2)) + f(E::A) }";
        let h = program(src).unwrap();
        for f in &h.fungsi {
            assert_eq!(f.badan.tipe, f.balik);
        }
    }

    fn panggilan(i: &Ir) -> (&str, &str, &Vec<Ir>) {
        match &i.jenis {
            JenisIr::PanggilMetode { tipe, metode, arg } => (tipe, metode, arg),
            lain => panic!("bukan panggilan metode: {:?}", lain),
        }
    }

    #[test]
    fn metode_berpenerima_dan_panggilannya() {
        let h = program(
            "struct P { a: i32 } impl P { fn ambil(self) -> i32 { self.a } } \
             fn f(p: P) -> i32 { p.ambil() }",
        )
        .unwrap();
        assert_eq!(h.metode.len(), 1);
        let m = &h.metode[0];
        assert_eq!((m.tipe.as_str(), m.penerima), ("P", true));
        assert_eq!(m.fungsi.nama, "ambil");
        assert_eq!(
            m.fungsi.param,
            vec![("self".to_string(), Tipe::Nama("P".into()))]
        );
        assert_eq!(m.fungsi.balik, Tipe::Int);
        assert_eq!(m.fungsi.badan.tipe, Tipe::Int);
        let c = nilai_badan(&h.fungsi[0]);
        assert_eq!(c.tipe, Tipe::Int);
        let (tipe, metode, arg) = panggilan(c);
        assert_eq!((tipe, metode, arg.len()), ("P", "ambil", 1));
        assert_eq!(arg[0].tipe, Tipe::Nama("P".into()));
    }

    #[test]
    fn metode_dengan_argumen_penerima_jadi_argumen_pertama() {
        let h = program(
            "struct P { a: i32 } impl P { fn tambah(self, n: i32) -> i32 { self.a + n } } \
             fn f(p: P) -> i32 { p.tambah(2) }",
        )
        .unwrap();
        let param = &h.metode[0].fungsi.param;
        assert_eq!(param[0].0, "self");
        assert_eq!(param[1], ("n".to_string(), Tipe::Int));
        let (_, _, arg) = panggilan(nilai_badan(&h.fungsi[0]));
        assert_eq!(arg.len(), 2);
        assert_eq!(arg[0].jenis, JenisIr::Nama("p".into()));
        assert_eq!(arg[1], lit(JenisIr::Int(2), Tipe::Int));
    }

    #[test]
    fn fungsi_terkait_tanpa_penerima() {
        let h = program(
            "struct P { a: i32 } impl P { fn baru(a: i32) -> P { P { a: a } } } \
             fn f() -> P { P::baru(3) }",
        )
        .unwrap();
        let m = &h.metode[0];
        assert!(!m.penerima);
        assert_eq!(m.fungsi.param, vec![("a".to_string(), Tipe::Int)]);
        let c = nilai_badan(&h.fungsi[0]);
        assert_eq!(c.tipe, Tipe::Nama("P".into()));
        let (tipe, metode, arg) = panggilan(c);
        assert_eq!((tipe, metode, arg.len()), ("P", "baru", 1));
        assert_eq!(arg[0], lit(JenisIr::Int(3), Tipe::Int));
    }

    #[test]
    fn metode_pada_enum_dengan_match_self() {
        let h = program(
            "enum E { A, B(i32) } \
             impl E { fn nilai(self) -> i32 { match self { E::A => 0, E::B(n) => n, } } } \
             fn f() -> i32 { E::B(4).nilai() }",
        )
        .unwrap();
        assert_eq!(h.metode[0].fungsi.badan.tipe, Tipe::Int);
        let (tipe, metode, arg) = panggilan(nilai_badan(&h.fungsi[0]));
        assert_eq!((tipe, metode), ("E", "nilai"));
        assert!(matches!(&arg[0].jenis, JenisIr::Varian { varian, .. } if varian == "B"));
    }

    #[test]
    fn metode_saling_memanggil_dan_panggilan_sebelum_definisi() {
        let h = program(
            "fn f(p: P) -> i32 { p.satu() } struct P { a: i32 } struct Q { b: bool } \
             impl P { fn satu(self) -> i32 { self.dua() } fn dua(self) -> i32 { self.a } } \
             impl Q { fn ya(self) -> bool { self.b } }",
        )
        .unwrap();
        let nama: Vec<_> = h
            .metode
            .iter()
            .map(|m| (&m.tipe[..], &m.fungsi.nama[..]))
            .collect();
        assert_eq!(nama, vec![("P", "satu"), ("P", "dua"), ("Q", "ya")]);
        assert_eq!(h.metode[0].fungsi.badan.tipe, Tipe::Int);
        assert_eq!(nilai_badan(&h.fungsi[0]).tipe, Tipe::Int);
    }

    #[test]
    fn metode_pada_non_struct_ditolak_berposisi() {
        let mut env = Lingkungan::baru();
        env.definisikan("a", Tipe::Int, false);
        let e = parse_ekspr(&tokenisasi("a.f(1)").unwrap()).unwrap();
        let k = turunkan_ekspr(&e, &mut env).unwrap_err();
        assert!(k.pesan.contains("tidak punya metode 'f'"), "{}", k.pesan);
        assert_eq!((k.baris, k.kolom), (1, 1));
    }

    #[test]
    fn tipe_ir_metode_sama_dengan_pemeriksa() {
        let h = program(
            "struct P { a: i32 } \
             impl P { fn baru(a: i32) -> P { P { a: a } } fn dua(self) -> i32 { self.a * 2 } } \
             fn f() -> i32 { P::baru(1).dua() }",
        )
        .unwrap();
        assert_eq!(h.fungsi[0].badan.tipe, h.fungsi[0].balik);
        for m in &h.metode {
            assert_eq!(m.fungsi.badan.tipe, m.fungsi.balik);
        }
    }
}
