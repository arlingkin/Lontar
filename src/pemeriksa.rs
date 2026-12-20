//! Pemeriksa tipe (M3, langkah 4-7): lingkungan nama, fungsi, dan tipe pengguna,
//! pemeriksaan ekspresi (literal, nama, operator, blok, `let`, `if`, `while`, `for`,
//! rentang, penugasan, panggilan, `return`) dan `periksa_program` (fungsi, `struct`,
//! `enum`, `impl`). Berhenti di kesalahan pertama.

use crate::kesalahan::Kesalahan;
use crate::parser::{
    Blok, Ekspr, Fungsi, Impl, JenisEkspr, JenisPola, Lengan, NamaTipe, Pernyataan, Pola, Posisi,
    Program,
};
use crate::tipe::{tipe_biner, tipe_negasi, tipe_tidak, Tipe};
use std::collections::{HashMap, HashSet};

/// Tanda tangan metode: `(punya penerima self, tipe parameter tanpa self, tipe balik)`.
type Metode = (bool, Vec<Tipe>, Tipe);

/// Tumpukan lingkup nama: tiap entri `(tipe, ubah)`. Lingkup terdalam dicari dulu.
pub struct Lingkungan {
    lingkup: Vec<HashMap<String, (Tipe, bool)>>,
    fungsi: HashMap<String, (Vec<Tipe>, Tipe)>,
    metode: HashMap<(String, String), Metode>,
    tipe_pengguna: HashSet<String>,
    struktur: HashMap<String, Vec<(String, Tipe)>>,
    enumerasi: HashMap<String, Vec<(String, Vec<Tipe>)>>,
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
            metode: HashMap::new(),
            tipe_pengguna: HashSet::new(),
            struktur: HashMap::new(),
            enumerasi: HashMap::new(),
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
        self.lingkup.iter().rev().find_map(|l| l.get(nama).cloned())
    }

    /// Mendefinisikan fungsi tingkat atas: tipe parameter dan tipe balik.
    pub fn definisikan_fungsi(&mut self, nama: &str, param: Vec<Tipe>, balik: Tipe) {
        self.fungsi.insert(nama.to_string(), (param, balik));
    }

    pub fn cari_fungsi(&self, nama: &str) -> Option<(Vec<Tipe>, Tipe)> {
        self.fungsi.get(nama).cloned()
    }

    /// Mendefinisikan metode atau fungsi terkait `tipe::nama` (`penerima` = punya `self`).
    pub fn definisikan_metode(
        &mut self,
        tipe: &str,
        nama: &str,
        penerima: bool,
        param: Vec<Tipe>,
        balik: Tipe,
    ) {
        self.metode.insert(
            (tipe.to_string(), nama.to_string()),
            (penerima, param, balik),
        );
    }

    pub fn cari_metode(&self, tipe: &str, nama: &str) -> Option<(bool, Vec<Tipe>, Tipe)> {
        self.metode
            .get(&(tipe.to_string(), nama.to_string()))
            .cloned()
    }

    /// Mendaftarkan nama `struct`/`enum`; `false` jika nama itu sudah terdaftar.
    pub fn definisikan_tipe(&mut self, nama: &str) -> bool {
        self.tipe_pengguna.insert(nama.to_string())
    }

    /// Menyimpan medan `struct` (urutan deklarasi) setelah tipenya diselesaikan.
    pub fn definisikan_struktur(&mut self, nama: &str, medan: Vec<(String, Tipe)>) {
        self.struktur.insert(nama.to_string(), medan);
    }

    pub fn cari_struktur(&self, nama: &str) -> Option<Vec<(String, Tipe)>> {
        self.struktur.get(nama).cloned()
    }

    /// Menyimpan varian `enum` (urutan deklarasi) beserta tipe datanya.
    pub fn definisikan_enum(&mut self, nama: &str, varian: Vec<(String, Vec<Tipe>)>) {
        self.enumerasi.insert(nama.to_string(), varian);
    }

    pub fn cari_enum(&self, nama: &str) -> Option<Vec<(String, Vec<Tipe>)>> {
        self.enumerasi.get(nama).cloned()
    }

    pub fn punya_tipe(&self, nama: &str) -> bool {
        self.tipe_pengguna.contains(nama)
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
        JenisEkspr::Str(_) => Ok(Tipe::Str),
        JenisEkspr::Char(_) => Ok(Tipe::Char),
        JenisEkspr::Akses { objek, nama } => {
            let t = periksa_ekspr(objek, env)?;
            let medan = match &t {
                Tipe::Nama(n) => env.cari_struktur(n),
                _ => None,
            }
            .ok_or_else(|| galat(e.pos, format!("akses '.' hanya untuk struct, bukan {}", t)))?;
            medan
                .into_iter()
                .find(|(m, _)| m == nama)
                .map(|(_, tm)| tm)
                .ok_or_else(|| {
                    galat(
                        e.pos,
                        format!("struct '{}' tidak punya medan '{}'", t, nama),
                    )
                })
        }
        JenisEkspr::LiteralStruct { nama, isi } => {
            let medan = env.cari_struktur(nama).ok_or_else(|| {
                if env.punya_tipe(nama) {
                    galat(e.pos, format!("'{}' bukan struct", nama))
                } else {
                    galat(e.pos, format!("tipe '{}' tidak dikenal", nama))
                }
            })?;
            let mut terisi: HashSet<&str> = HashSet::new();
            for (m, nilai) in isi {
                let tipe_medan = medan
                    .iter()
                    .find(|(n, _)| n == m)
                    .map(|(_, t)| t)
                    .ok_or_else(|| {
                        galat(
                            nilai.pos,
                            format!("struct '{}' tidak punya medan '{}'", nama, m),
                        )
                    })?;
                if !terisi.insert(m.as_str()) {
                    return Err(galat(
                        nilai.pos,
                        format!("medan '{}' pada literal struct '{}' ganda", m, nama),
                    ));
                }
                let t = periksa_ekspr(nilai, env)?;
                if t != *tipe_medan {
                    return Err(galat(
                        nilai.pos,
                        format!(
                            "nilai medan '{}' bertipe {} tidak cocok dengan tipe medan {}",
                            m, t, tipe_medan
                        ),
                    ));
                }
            }
            if let Some((m, _)) = medan.iter().find(|(m, _)| !terisi.contains(m.as_str())) {
                return Err(galat(
                    e.pos,
                    format!("medan '{}' pada literal struct '{}' belum diisi", m, nama),
                ));
            }
            Ok(Tipe::Nama(nama.clone()))
        }
        JenisEkspr::Jalur { tipe, nama } => {
            let data = varian_enum(e.pos, tipe, nama, env, false)?;
            if !data.is_empty() {
                return Err(galat(
                    e.pos,
                    format!(
                        "varian '{0}::{1}' berdata; gunakan '{0}::{1}(..)'",
                        tipe, nama
                    ),
                ));
            }
            Ok(Tipe::Nama(tipe.clone()))
        }
        JenisEkspr::Cocok { nilai, lengan } => {
            let t = periksa_ekspr(nilai, env)?;
            let mut hasil: Option<Tipe> = None;
            for c in lengan {
                env.masuk();
                let r = periksa_lengan(c, &t, env);
                env.keluar();
                let tb = r?;
                if ekspr_berakhir_return(&c.badan) {
                    continue;
                }
                match &hasil {
                    None => hasil = Some(tb),
                    Some(h) if *h != tb => {
                        return Err(galat(
                            c.badan.pos,
                            format!(
                            "cabang match bertipe {} tidak cocok dengan cabang pertama bertipe {}",
                            tb, h
                        ),
                        ))
                    }
                    Some(_) => {}
                }
            }
            periksa_lengkap(e.pos, &t, lengan, env)?;
            Ok(hasil.unwrap_or(Tipe::Unit))
        }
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
                    if berakhir_dengan_return(maka) {
                        return Ok(tipe_lain);
                    }
                    if ekspr_berakhir_return(l) {
                        return Ok(tipe_maka);
                    }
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
                    if tipe_maka != Tipe::Unit && !berakhir_dengan_return(maka) {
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
            env.atur_balik(Some(balik.clone()));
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
            if let JenisEkspr::Akses { objek, nama } = &fungsi.jenis {
                let t = periksa_ekspr(objek, env)?;
                let tipe = match &t {
                    Tipe::Nama(n) => n.clone(),
                    _ => {
                        return Err(galat(
                            fungsi.pos,
                            format!("tipe {} tidak punya metode '{}'", t, nama),
                        ))
                    }
                };
                return match env.cari_metode(&tipe, nama) {
                    Some((true, param, balik)) => {
                        let label = format!("metode '{}::{}'", tipe, nama);
                        periksa_argumen(&label, e.pos, arg, &param, env)?;
                        Ok(balik)
                    }
                    _ => {
                        let jenis = if env.cari_enum(&tipe).is_some() {
                            "enum"
                        } else {
                            "struct"
                        };
                        Err(galat(
                            fungsi.pos,
                            format!("{} '{}' tidak punya metode '{}'", jenis, tipe, nama),
                        ))
                    }
                };
            }
            if let JenisEkspr::Jalur { tipe, nama } = &fungsi.jenis {
                let punya_varian = env
                    .cari_enum(tipe)
                    .map_or(false, |v| v.iter().any(|(n, _)| n == nama));
                if !punya_varian {
                    if let Some((penerima, param, balik)) = env.cari_metode(tipe, nama) {
                        if penerima {
                            return Err(galat(
                                fungsi.pos,
                                format!(
                                    "metode '{0}::{1}' butuh penerima; panggil sebagai a.{1}(..)",
                                    tipe, nama
                                ),
                            ));
                        }
                        let label = format!("metode '{}::{}'", tipe, nama);
                        periksa_argumen(&label, e.pos, arg, &param, env)?;
                        return Ok(balik);
                    }
                }
                let data = varian_enum(fungsi.pos, tipe, nama, env, false)?;
                if arg.len() != data.len() {
                    return Err(galat(
                        e.pos,
                        format!(
                            "varian '{}::{}' butuh {} data, diberi {}",
                            tipe,
                            nama,
                            data.len(),
                            arg.len()
                        ),
                    ));
                }
                for (a, d) in arg.iter().zip(&data) {
                    let t = periksa_ekspr(a, env)?;
                    if t != *d {
                        return Err(galat(
                            a.pos,
                            format!(
                                "argumen bertipe {} tidak cocok dengan data varian bertipe {}",
                                t, d
                            ),
                        ));
                    }
                }
                return Ok(Tipe::Nama(tipe.clone()));
            }
            let nama = match &fungsi.jenis {
                JenisEkspr::Nama(n) => n,
                _ => return Err(galat(fungsi.pos, "hanya nama fungsi yang dapat dipanggil")),
            };
            if nama.as_str() == "cetak" {
                if arg.len() != 1 {
                    let pesan = format!("'cetak' butuh 1 argumen, diberi {}", arg.len());
                    return Err(galat(e.pos, pesan));
                }
                let t = periksa_ekspr(&arg[0], env)?;
                if !matches!(
                    t,
                    Tipe::Int | Tipe::Float | Tipe::Bool | Tipe::Str | Tipe::Char
                ) {
                    let pesan = format!("'cetak' belum mendukung tipe {}", t);
                    return Err(galat(arg[0].pos, pesan));
                }
                return Ok(Tipe::Unit);
            }
            let (param, balik) = env.cari_fungsi(nama).ok_or_else(|| {
                galat(fungsi.pos, format!("fungsi '{}' belum didefinisikan", nama))
            })?;
            periksa_argumen(&format!("fungsi '{}'", nama), e.pos, arg, &param, env)?;
            Ok(balik)
        }
    }
}

/// Jumlah dan tipe argumen panggilan terhadap parameter (`label` = `fungsi 'f'` / `metode 'P::f'`).
fn periksa_argumen(
    label: &str,
    pos: Posisi,
    arg: &[Ekspr],
    param: &[Tipe],
    env: &mut Lingkungan,
) -> Result<(), Kesalahan> {
    if arg.len() != param.len() {
        return Err(galat(
            pos,
            format!(
                "{} butuh {} argumen, diberi {}",
                label,
                param.len(),
                arg.len()
            ),
        ));
    }
    for (a, p) in arg.iter().zip(param) {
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
    Ok(())
}

/// Tipe data varian `tipe::nama`. Non-enum: di pola (`pola` = true) = bukan enum; di
/// ekspresi = tidak punya varian/fungsi terkait itu.
fn varian_enum(
    pos: Posisi,
    tipe: &str,
    nama: &str,
    env: &Lingkungan,
    pola: bool,
) -> Result<Vec<Tipe>, Kesalahan> {
    if let Some(varian) = env.cari_enum(tipe) {
        return varian
            .into_iter()
            .find(|(n, _)| n == nama)
            .map(|(_, d)| d)
            .ok_or_else(|| {
                galat(
                    pos,
                    format!("enum '{}' tidak punya varian '{}'", tipe, nama),
                )
            });
    }
    let dikenal = Tipe::dari_nama(tipe).is_some() || env.punya_tipe(tipe);
    Err(galat(
        pos,
        match (dikenal, pola) {
            (true, true) => format!("'{}' bukan enum", tipe),
            (true, false) => format!("tipe '{}' tidak punya fungsi terkait '{}'", tipe, nama),
            (false, _) => format!("tipe '{}' tidak dikenal", tipe),
        },
    ))
}

/// Memeriksa pola terhadap tipe nilai dan mendefinisikan pengikatnya (tidak `mut`).
fn periksa_pola(
    p: &Pola,
    t: &Tipe,
    env: &mut Lingkungan,
    ikat: &mut Vec<String>,
) -> Result<(), Kesalahan> {
    let salah = |tp: &dyn std::fmt::Display| {
        galat(
            p.pos,
            format!("pola bertipe {} tidak cocok dengan nilai bertipe {}", tp, t),
        )
    };
    let literal = |tp: Tipe| if *t == tp { Ok(()) } else { Err(salah(&tp)) };
    match &p.jenis {
        JenisPola::Semua => Ok(()),
        JenisPola::Int(_) => literal(Tipe::Int),
        JenisPola::Bool(_) => literal(Tipe::Bool),
        JenisPola::Str(_) => literal(Tipe::Str),
        JenisPola::Char(_) => literal(Tipe::Char),
        JenisPola::Nama(n) => {
            if ikat.contains(n) {
                return Err(galat(p.pos, format!("nama '{}' ganda dalam pola", n)));
            }
            ikat.push(n.clone());
            env.definisikan(n, t.clone(), false);
            Ok(())
        }
        JenisPola::Varian {
            tipe,
            nama: varian,
            isi,
        } => {
            let data = varian_enum(p.pos, tipe, varian, env, true)?;
            if *t != Tipe::Nama(tipe.clone()) {
                return Err(salah(tipe));
            }
            if isi.len() != data.len() {
                return Err(galat(
                    p.pos,
                    format!(
                        "varian '{}::{}' butuh {} data, diberi {}",
                        tipe,
                        varian,
                        data.len(),
                        isi.len()
                    ),
                ));
            }
            for (sp, d) in isi.iter().zip(&data) {
                periksa_pola(sp, d, env, ikat)?;
            }
            Ok(())
        }
    }
}

/// Satu cabang `match`: pola (pengikat berlaku di badan), lalu tipe badan.
fn periksa_lengan(c: &Lengan, t: &Tipe, env: &mut Lingkungan) -> Result<Tipe, Kesalahan> {
    let mut ikat = Vec::new();
    periksa_pola(&c.pola, t, env, &mut ikat)?;
    periksa_ekspr(&c.badan, env)
}

/// Kelengkapan sederhana: ada `_`/pengikat; atau `true` dan `false`; atau tiap varian enum
/// punya cabang dengan sub-pola `_`/pengikat saja.
fn periksa_lengkap(
    pos: Posisi,
    t: &Tipe,
    lengan: &[Lengan],
    env: &Lingkungan,
) -> Result<(), Kesalahan> {
    let baris: Vec<Vec<Option<&Pola>>> = lengan.iter().map(|c| vec![Some(&c.pola)]).collect();
    pola_baris_lengkap(std::slice::from_ref(t), &baris, env)
        .map_err(|hilang| galat(pos, format!("match tidak lengkap: {}", hilang)))
}

fn pola_sembarang(p: Option<&Pola>) -> bool {
    match p {
        None => true,
        Some(pola) => matches!(pola.jenis, JenisPola::Semua | JenisPola::Nama(_)),
    }
}

fn pola_baris_lengkap(
    tipe_list: &[Tipe],
    baris: &[Vec<Option<&Pola>>],
    env: &Lingkungan,
) -> Result<(), String> {
    if tipe_list.is_empty() {
        return if baris.is_empty() {
            Err("tambahkan cabang '_'".to_string())
        } else {
            Ok(())
        };
    }
    let t0 = &tipe_list[0];
    let sisa_tipe = &tipe_list[1..];
    match t0 {
        Tipe::Bool => {
            for b in [true, false] {
                let sub: Vec<Vec<Option<&Pola>>> = baris
                    .iter()
                    .filter(|r| {
                        pola_sembarang(r[0])
                            || matches!(r[0], Some(p) if p.jenis == JenisPola::Bool(b))
                    })
                    .map(|r| r[1..].to_vec())
                    .collect();
                if sub.is_empty() {
                    return Err(format!("nilai '{}' belum tercakup", b));
                }
                pola_baris_lengkap(sisa_tipe, &sub, env)?;
            }
            Ok(())
        }
        Tipe::Nama(n) => match env.cari_enum(n) {
            Some(varian) => {
                for (v, data_types) in varian {
                    let mut sub = Vec::new();
                    for r in baris {
                        if pola_sembarang(r[0]) {
                            let mut baru = vec![None; data_types.len()];
                            baru.extend_from_slice(&r[1..]);
                            sub.push(baru);
                        } else if let Some(p) = r[0] {
                            if let JenisPola::Varian { nama, isi, .. } = &p.jenis {
                                if nama == &v {
                                    let mut baru: Vec<Option<&Pola>> =
                                        isi.iter().map(Some).collect();
                                    baru.extend_from_slice(&r[1..]);
                                    sub.push(baru);
                                }
                            }
                        }
                    }
                    if sub.is_empty() {
                        return Err(format!("varian '{}::{}' belum tercakup", n, v));
                    }
                    let mut gabung_tipe = data_types;
                    gabung_tipe.extend_from_slice(sisa_tipe);
                    pola_baris_lengkap(&gabung_tipe, &sub, env).map_err(|err| {
                        if err == "tambahkan cabang '_'" {
                            format!(
                                "varian '{}::{}' belum tercakup (tambahkan cabang '_')",
                                n, v
                            )
                        } else {
                            err
                        }
                    })?;
                }
                Ok(())
            }
            None => {
                let sub: Vec<Vec<Option<&Pola>>> = baris
                    .iter()
                    .filter(|r| pola_sembarang(r[0]))
                    .map(|r| r[1..].to_vec())
                    .collect();
                if sub.is_empty() {
                    return Err("tambahkan cabang '_'".to_string());
                }
                pola_baris_lengkap(sisa_tipe, &sub, env)
            }
        },
        _ => {
            let sub: Vec<Vec<Option<&Pola>>> = baris
                .iter()
                .filter(|r| pola_sembarang(r[0]))
                .map(|r| r[1..].to_vec())
                .collect();
            if sub.is_empty() {
                return Err("tambahkan cabang '_'".to_string());
            }
            pola_baris_lengkap(sisa_tipe, &sub, env)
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

/// Tipe dasar dulu, lalu `struct`/`enum` terdaftar; selain itu kesalahan di posisi nama tipe.
fn selesaikan_tipe(n: &NamaTipe, env: &Lingkungan) -> Result<Tipe, Kesalahan> {
    if let Some(t) = Tipe::dari_nama(&n.nama) {
        return Ok(t);
    }
    if env.punya_tipe(&n.nama) {
        return Ok(Tipe::Nama(n.nama.clone()));
    }
    Err(galat(n.pos, format!("tipe '{}' tidak dikenal", n.nama)))
}

type TandaTangan = (Vec<Tipe>, Tipe);

/// Tipe parameter dan tipe balik sebuah fungsi (tanpa `->`: `()`).
fn tanda_tangan(f: &Fungsi, env: &Lingkungan) -> Result<TandaTangan, Kesalahan> {
    let mut param = Vec::new();
    for (i, p) in f.param.iter().enumerate() {
        if f.param[..i].iter().any(|q| q.nama == p.nama) {
            return Err(galat(p.pos, format!("parameter '{}' ganda", p.nama)));
        }
        param.push(selesaikan_tipe(&p.tipe, env)?);
    }
    let balik = match &f.balik {
        Some(n) => selesaikan_tipe(n, env)?,
        None => Tipe::Unit,
    };
    Ok((param, balik))
}

fn ekspr_berakhir_return(e: &Ekspr) -> bool {
    match &e.jenis {
        JenisEkspr::Balik(_) => true,
        JenisEkspr::Blok(b) => berakhir_dengan_return(b),
        JenisEkspr::Jika {
            maka,
            lainnya: Some(l),
            ..
        } => berakhir_dengan_return(maka) && ekspr_berakhir_return(l),
        JenisEkspr::Cocok { lengan, .. } => {
            !lengan.is_empty() && lengan.iter().all(|c| ekspr_berakhir_return(&c.badan))
        }
        _ => false,
    }
}

/// Blok berakhir dengan `return` (sementara menggantikan tipe never).
fn berakhir_dengan_return(b: &Blok) -> bool {
    match (&b.nilai, b.pernyataan.last()) {
        (Some(e), _) => ekspr_berakhir_return(e),
        (None, Some(Pernyataan::Ekspresi(e))) => ekspr_berakhir_return(e),
        _ => false,
    }
}

fn periksa_fungsi(
    f: &Fungsi,
    ttd: &TandaTangan,
    penerima: Option<Tipe>,
    env: &mut Lingkungan,
) -> Result<(), Kesalahan> {
    env.masuk();
    let lama = env.atur_balik(Some(ttd.1.clone()));
    if let Some(t) = penerima {
        env.definisikan("self", t, false);
    }
    for (p, t) in f.param.iter().zip(&ttd.0) {
        env.definisikan(&p.nama, t.clone(), false);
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

/// Mendaftarkan nama `struct` lalu `enum` (urutan antarjenis tidak disimpan di `Program`);
/// nama ganda atau bentrok dengan tipe dasar = kesalahan di posisi deklarasi yang belakangan.
fn daftar_tipe(p: &Program, env: &mut Lingkungan) -> Result<(), Kesalahan> {
    let nama_pos = p
        .struktur
        .iter()
        .map(|s| (&s.nama, s.pos))
        .chain(p.enumerasi.iter().map(|e| (&e.nama, e.pos)));
    for (nama, pos) in nama_pos {
        if Tipe::dari_nama(nama).is_some() {
            return Err(galat(
                pos,
                format!("nama tipe '{}' bentrok dengan tipe dasar", nama),
            ));
        }
        if !env.definisikan_tipe(nama) {
            return Err(galat(pos, format!("tipe '{}' sudah didefinisikan", nama)));
        }
    }
    Ok(())
}

/// Medan `struct` (unik, tipe dikenal) dan varian `enum` (unik).
fn periksa_deklarasi(p: &Program, env: &mut Lingkungan) -> Result<(), Kesalahan> {
    for s in &p.struktur {
        let mut medan = Vec::new();
        for (i, m) in s.medan.iter().enumerate() {
            if s.medan[..i].iter().any(|q| q.nama == m.nama) {
                return Err(galat(
                    m.pos,
                    format!("medan '{}' pada struct '{}' ganda", m.nama, s.nama),
                ));
            }
            medan.push((m.nama.clone(), selesaikan_tipe(&m.tipe, env)?));
        }
        env.definisikan_struktur(&s.nama, medan);
    }
    for e in &p.enumerasi {
        let mut tabel = Vec::new();
        for (i, v) in e.varian.iter().enumerate() {
            if e.varian[..i].iter().any(|q| q.nama == v.nama) {
                return Err(galat(
                    v.pos,
                    format!("varian '{}' pada enum '{}' ganda", v.nama, e.nama),
                ));
            }
            let mut data = Vec::new();
            for t in &v.data {
                data.push(selesaikan_tipe(t, env)?);
            }
            tabel.push((v.nama.clone(), data));
        }
        env.definisikan_enum(&e.nama, tabel);
    }
    Ok(())
}

/// `impl` hanya untuk `struct`/`enum`; metode didaftarkan per `(tipe, nama)` (unik lintas
/// `impl`, tidak boleh sama dengan varian enum) agar panggilan boleh mendahului definisi.
fn daftar_impl(im: &Impl, env: &mut Lingkungan) -> Result<Vec<TandaTangan>, Kesalahan> {
    let untuk = &im.untuk;
    if !env.punya_tipe(&untuk.nama) {
        let pesan = if Tipe::dari_nama(&untuk.nama).is_some() {
            format!("impl hanya untuk struct atau enum, bukan '{}'", untuk.nama)
        } else {
            format!("tipe '{}' tidak dikenal", untuk.nama)
        };
        return Err(galat(untuk.pos, pesan));
    }
    let mut hasil = Vec::new();
    for f in &im.fungsi {
        if env.cari_metode(&untuk.nama, &f.nama).is_some() {
            return Err(galat(
                f.pos,
                format!(
                    "metode '{}' pada impl '{}' sudah didefinisikan",
                    f.nama, untuk.nama
                ),
            ));
        }
        let bentrok = env
            .cari_enum(&untuk.nama)
            .map_or(false, |v| v.iter().any(|(n, _)| *n == f.nama));
        if bentrok {
            return Err(galat(
                f.pos,
                format!(
                    "metode '{}' bentrok dengan varian enum '{}'",
                    f.nama, untuk.nama
                ),
            ));
        }
        let t = tanda_tangan(f, env)?;
        env.definisikan_metode(&untuk.nama, &f.nama, f.penerima, t.0.clone(), t.1.clone());
        hasil.push(t);
    }
    Ok(hasil)
}

/// Badan tiap metode diperiksa seperti fungsi; `self` bertipe tipe `impl` dan tidak `mut`.
fn periksa_impl(im: &Impl, ttd: &[TandaTangan], env: &mut Lingkungan) -> Result<(), Kesalahan> {
    for (f, t) in im.fungsi.iter().zip(ttd) {
        let penerima = f.penerima.then(|| Tipe::Nama(im.untuk.nama.clone()));
        periksa_fungsi(f, t, penerima, env)?;
    }
    Ok(())
}

/// Memeriksa seluruh program: nama tipe dulu (tipe boleh dipakai sebelum dideklarasikan),
/// lalu `struct`/`enum`, fungsi tingkat atas (panggilan boleh mendahului definisi), dan `impl`.
pub fn periksa_program(p: &Program) -> Result<(), Kesalahan> {
    let mut env = Lingkungan::baru();
    daftar_tipe(p, &mut env)?;
    periksa_deklarasi(p, &mut env)?;
    let mut tanda = Vec::new();
    for f in &p.fungsi {
        if f.nama == "cetak" {
            return Err(galat(f.pos, "'cetak' adalah fungsi bawaan"));
        }
        if env.cari_fungsi(&f.nama).is_some() {
            return Err(galat(
                f.pos,
                format!("fungsi '{}' sudah didefinisikan", f.nama),
            ));
        }
        let t = tanda_tangan(f, &env)?;
        env.definisikan_fungsi(&f.nama, t.0.clone(), t.1.clone());
        tanda.push(t);
    }
    let mut tanda_impl = Vec::new();
    for im in &p.impls {
        tanda_impl.push(daftar_impl(im, &mut env)?);
    }
    for (f, t) in p.fungsi.iter().zip(&tanda) {
        periksa_fungsi(f, t, None, &mut env)?;
    }
    for (im, t) in p.impls.iter().zip(&tanda_impl) {
        periksa_impl(im, t, &mut env)?;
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
                    let tipe_anotasi = selesaikan_tipe(anotasi, env)?;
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

    const SP: &str = "struct P { x: i32 }\n";

    #[test]
    fn tipe_pengguna_sah_pada_parameter_balik_dan_let() {
        assert!(periksa_prog(&format!("{SP}fn f(p: P) -> P {{ p }}")).is_ok());
        assert!(periksa_prog(&format!("{SP}fn f(p: P) {{ let q: P = p; }}")).is_ok());
        assert!(periksa_prog(&format!("{SP}fn g(p: P) {{ }}\nfn f(p: P) {{ g(p) }}")).is_ok());
        assert!(periksa_prog("enum E { A, B }\nfn f(e: E) -> E { e }").is_ok());
    }

    #[test]
    fn tipe_boleh_dipakai_sebelum_dideklarasikan() {
        assert!(periksa_prog("fn f(p: P) { }\nstruct P { x: i32 }").is_ok());
        assert!(periksa_prog("struct B { a: A }\nstruct A { x: i32 }").is_ok());
    }

    #[test]
    fn tipe_pengguna_berbeda_tidak_cocok() {
        let src = "struct A { x: i32 }\nstruct B { x: i32 }\nfn f(a: A) -> B { a }";
        let (pesan, b, k) = galat_prog(src);
        assert_eq!(
            pesan,
            "badan fungsi 'f' bertipe A tidak cocok dengan tipe balik B"
        );
        assert_eq!((b, k), (3, 19));
    }

    #[test]
    fn operator_aritmetika_pada_tipe_pengguna_ditolak() {
        let (pesan, _, _) = galat_prog(&format!("{SP}fn f(a: P, b: P) -> P {{ a + b }}"));
        assert_eq!(pesan, "operator '+' tidak dapat dipakai pada P dan P");
    }

    #[test]
    fn tipe_tak_dikenal_pada_parameter_dan_balik() {
        assert_eq!(
            galat_prog("fn f(p: Q) { }"),
            ("tipe 'Q' tidak dikenal".to_string(), 1, 9)
        );
        assert_eq!(
            galat_prog("fn f() -> Q { }"),
            ("tipe 'Q' tidak dikenal".to_string(), 1, 11)
        );
    }

    #[test]
    fn nama_tipe_ganda_atau_bentrok() {
        assert_eq!(
            galat_prog("struct P { x: i32 }\nstruct P { x: i32 }"),
            ("tipe 'P' sudah didefinisikan".to_string(), 2, 1)
        );
        assert_eq!(
            galat_prog("struct P { x: i32 }\nenum P { A }"),
            ("tipe 'P' sudah didefinisikan".to_string(), 2, 1)
        );
        assert_eq!(
            galat_prog("struct i32 { x: i32 }"),
            (
                "nama tipe 'i32' bentrok dengan tipe dasar".to_string(),
                1,
                1
            )
        );
    }

    #[test]
    fn medan_dan_varian() {
        assert_eq!(
            galat_prog("struct P { x: i32, x: i32 }"),
            ("medan 'x' pada struct 'P' ganda".to_string(), 1, 20)
        );
        assert_eq!(
            galat_prog("struct P { x: Q }"),
            ("tipe 'Q' tidak dikenal".to_string(), 1, 15)
        );
        assert_eq!(
            galat_prog("enum E { A, A }"),
            ("varian 'A' pada enum 'E' ganda".to_string(), 1, 13)
        );
    }

    #[test]
    fn impl_untuk_tipe_yang_ada() {
        assert!(periksa_prog(&format!("{SP}impl P {{ fn dua() -> i32 {{ 2 }} }}")).is_ok());
        assert_eq!(
            galat_prog("impl Q { }"),
            ("tipe 'Q' tidak dikenal".to_string(), 1, 6)
        );
        assert_eq!(
            galat_prog("impl i32 { }"),
            (
                "impl hanya untuk struct atau enum, bukan 'i32'".to_string(),
                1,
                6
            )
        );
    }

    #[test]
    fn metode_diperiksa_seperti_fungsi() {
        let (pesan, b, k) = galat_prog(&format!("{SP}impl P {{ fn f() -> i32 {{ true }} }}"));
        assert_eq!(
            pesan,
            "badan fungsi 'f' bertipe Bool tidak cocok dengan tipe balik Int"
        );
        assert_eq!((b, k), (2, 26));
        let (pesan, _, _) = galat_prog(&format!("{SP}impl P {{ fn f() {{ q() }} }}"));
        assert!(
            pesan.contains("fungsi 'q' belum didefinisikan"),
            "{}",
            pesan
        );
    }

    #[test]
    fn metode_ganda_dalam_satu_impl() {
        let src = format!("{SP}impl P {{ fn f() {{ }}\nfn f() {{ }} }}");
        assert_eq!(
            galat_prog(&src),
            (
                "metode 'f' pada impl 'P' sudah didefinisikan".to_string(),
                3,
                1
            )
        );
    }

    #[test]
    fn metode_dapat_memanggil_fungsi_global() {
        let src = "struct P { x: i32 }\nfn g() -> i32 { 1 }\nimpl P { fn f() -> i32 { g() } }";
        assert!(periksa_prog(src).is_ok());
    }

    #[test]
    fn data_varian_enum_diperiksa_tipenya() {
        assert!(periksa_prog(&format!("{SP}enum E {{ A(i32, P), B }}")).is_ok());
        assert_eq!(
            galat_prog("enum E { A(Q) }"),
            ("tipe 'Q' tidak dikenal".to_string(), 1, 12)
        );
    }

    const PS: &str = "struct P { x: i32, y: bool }\n";

    #[test]
    fn lingkungan_struktur() {
        let mut env = Lingkungan::baru();
        assert_eq!(env.cari_struktur("P"), None);
        env.definisikan_struktur("P", vec![("x".to_string(), Tipe::Int)]);
        assert_eq!(
            env.cari_struktur("P"),
            Some(vec![("x".to_string(), Tipe::Int)])
        );
    }

    #[test]
    fn str_dan_char_bertipe_dan_boleh_dianotasi() {
        assert_eq!(periksa("\"a\""), Ok(Tipe::Str));
        assert_eq!(periksa("'a'"), Ok(Tipe::Char));
        assert_eq!(periksa_prog("fn f(s: str, c: char) -> str { s }"), Ok(()));
        let (pesan, b, k) = galat_prog("fn f() -> char { \"a\" }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
        assert_eq!((b, k), (1, 18));
    }

    #[test]
    fn str_dan_char_operator() {
        assert_eq!(periksa("\"a\" == \"b\""), Ok(Tipe::Bool));
        assert_eq!(periksa("'a' != 'b'"), Ok(Tipe::Bool));
        assert!(galat_di("\"a\" == 'a'").0.contains("tidak sama"));
        assert!(galat_di("\"a\" + \"b\"").0.contains("operator '+'"));
        assert!(galat_di("'a' < 'b'").0.contains("operator '<'"));
    }

    #[test]
    fn nama_str_dan_char_bentrok_dengan_tipe_dasar() {
        let (pesan, b, k) = galat_prog("struct str { x: i32 }");
        assert!(pesan.contains("bentrok dengan tipe dasar"), "{}", pesan);
        assert_eq!((b, k), (1, 1));
        assert!(galat_prog("enum char { A }").0.contains("bentrok"));
    }

    #[test]
    fn akses_medan_dan_berantai() {
        let p = format!("{}struct Q {{ q: P }}\n", PS);
        assert_eq!(
            periksa_prog(&format!("{}fn f(a: P) -> i32 {{ a.x }}", PS)),
            Ok(())
        );
        assert_eq!(
            periksa_prog(&format!("{}fn f(a: P) -> bool {{ a.y }}", PS)),
            Ok(())
        );
        assert_eq!(
            periksa_prog(&format!("{}fn f(a: P) -> i32 {{ a.x + 1 }}", PS)),
            Ok(())
        );
        assert_eq!(
            periksa_prog(&format!("{}fn f(a: Q) -> i32 {{ a.q.x }}", p)),
            Ok(())
        );
    }

    #[test]
    fn akses_objek_bukan_struct_ditolak() {
        let (pesan, b, k) = galat_prog("fn f(a: i32) -> i32 { a.x }");
        assert!(
            pesan.contains("akses '.' hanya untuk struct, bukan Int"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 23));
        let (pesan, _, _) = galat_prog("enum E { A }\nfn f(e: E) -> i32 { e.x }");
        assert!(pesan.contains("hanya untuk struct, bukan E"), "{}", pesan);
    }

    #[test]
    fn akses_medan_tak_ada_ditolak_berposisi() {
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nfn f(p: P) -> i32 { p.q }");
        assert!(
            pesan.contains("struct 'P' tidak punya medan 'q'"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 21));
    }

    #[test]
    fn literal_struct_lengkap_urutan_bebas() {
        assert_eq!(
            periksa_prog(&format!("{}fn f() -> P {{ P {{ y: true, x: 1 }} }}", PS)),
            Ok(())
        );
        assert_eq!(
            periksa_prog(&format!(
                "{}fn g() -> i32 {{ let p = P {{ x: 1, y: false }}; p.x + 1 }}",
                PS
            )),
            Ok(())
        );
        assert_eq!(
            periksa_prog("struct P { x: i32 }\nfn f() -> i32 { P { x: 1 }.x }"),
            Ok(())
        );
    }

    #[test]
    fn literal_struct_tipe_medan_salah() {
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nfn f() -> P { P { x: true } }");
        assert!(
            pesan.contains("nilai medan 'x'") && pesan.contains("tidak cocok"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 22));
    }

    #[test]
    fn literal_struct_medan_kurang_berlebih_dan_ganda() {
        let (pesan, b, k) = galat_prog(&format!("{}fn f() -> P {{ P {{ x: 1 }} }}", PS));
        assert!(
            pesan.contains("medan 'y' pada literal struct 'P' belum diisi"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 15));
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nfn f() -> P { P { x: 1, z: 2 } }");
        assert!(pesan.contains("tidak punya medan 'z'"), "{}", pesan);
        assert_eq!((b, k), (2, 28));
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nfn f() -> P { P { x: 1, x: 2 } }");
        assert!(
            pesan.contains("medan 'x' pada literal struct 'P' ganda"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 28));
    }

    #[test]
    fn literal_struct_tipe_tak_dikenal_atau_bukan_struct() {
        let (pesan, b, k) = galat_prog("fn f() { let p = Foo { a: 1 }; }");
        assert!(pesan.contains("tipe 'Foo' tidak dikenal"), "{}", pesan);
        assert_eq!((b, k), (1, 18));
        let (pesan, b, k) = galat_prog("enum E { A }\nfn f() { let p = E { a: 1 }; }");
        assert!(pesan.contains("'E' bukan struct"), "{}", pesan);
        assert_eq!((b, k), (2, 18));
    }

    #[test]
    fn struct_sebagai_parameter_balik_let_dan_perbandingan() {
        assert_eq!(
            periksa_prog("struct P { x: i32 }\nfn f(p: P) -> P { let q: P = p; q }"),
            Ok(())
        );
        assert_eq!(
            periksa_prog("struct P { x: i32 }\nfn f(a: P, b: P) -> bool { a == b }"),
            Ok(())
        );
    }

    #[test]
    fn literal_struct_bersarang() {
        assert_eq!(
            periksa_prog(
                "struct Q { v: i32 }\nstruct P { q: Q }\nfn f() -> i32 { P { q: Q { v: 3 } }.q.v }"
            ),
            Ok(())
        );
    }

    const ES: &str = "enum E { A(i32, bool), B }\n";

    fn prog_e(isi: &str) -> Result<(), Kesalahan> {
        periksa_prog(&format!("{}{}", ES, isi))
    }

    fn galat_e(isi: &str) -> (String, usize, usize) {
        galat_prog(&format!("{}{}", ES, isi))
    }

    #[test]
    fn lingkungan_enum() {
        let mut env = Lingkungan::baru();
        assert_eq!(env.cari_enum("E"), None);
        env.definisikan_enum("E", vec![("A".to_string(), vec![Tipe::Int])]);
        assert_eq!(
            env.cari_enum("E"),
            Some(vec![("A".to_string(), vec![Tipe::Int])])
        );
    }

    #[test]
    fn varian_dikonstruksi_dan_bertipe_enum() {
        assert_eq!(prog_e("fn f() -> E { E::B }"), Ok(()));
        assert_eq!(prog_e("fn f() -> E { E::A(1, true) }"), Ok(()));
        assert_eq!(prog_e("fn f(e: E) -> E { e }"), Ok(()));
        let (pesan, _, _) = galat_e("fn g() -> i32 { E::B }");
        assert!(pesan.contains("tidak cocok"), "{}", pesan);
    }

    #[test]
    fn varian_salah_ditolak_berposisi() {
        let (pesan, b, k) = galat_e("fn f() -> E { E::Z }");
        assert!(
            pesan.contains("enum 'E' tidak punya varian 'Z'"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 15));
        let (pesan, b, k) = galat_e("fn f() -> E { E::A }");
        assert!(pesan.contains("berdata"), "{}", pesan);
        assert_eq!((b, k), (2, 15));
        let (pesan, b, k) = galat_e("fn f() -> E { E::A(1) }");
        assert!(pesan.contains("butuh 2 data, diberi 1"), "{}", pesan);
        assert_eq!((b, k), (2, 15));
        let (pesan, b, k) = galat_e("fn f() -> E { E::A(1, 2) }");
        assert!(
            pesan.contains("tidak cocok dengan data varian"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 23));
        let (pesan, _, _) = galat_e("fn f() -> E { E::B(1) }");
        assert!(pesan.contains("butuh 0 data, diberi 1"), "{}", pesan);
    }

    #[test]
    fn jalur_tipe_tak_dikenal_atau_fungsi_terkait() {
        let (pesan, b, k) = galat_prog("fn f() { Foo::A }");
        assert!(pesan.contains("tipe 'Foo' tidak dikenal"), "{}", pesan);
        assert_eq!((b, k), (1, 10));
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nfn f() { P::new() }");
        assert!(
            pesan.contains("tipe 'P' tidak punya fungsi terkait 'new'"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 10));
    }

    #[test]
    fn match_literal_dengan_semua() {
        assert_eq!(
            periksa_prog("fn f(n: i32) -> i32 { match n { 0 => 1, _ => 2 } }"),
            Ok(())
        );
        assert_eq!(
            periksa_prog("fn f(s: str) -> i32 { match s { \"a\" => 1, _ => 2 } }"),
            Ok(())
        );
        assert_eq!(
            periksa_prog("fn f(c: char) -> i32 { match c { 'a' => 1, x => 2 } }"),
            Ok(())
        );
    }

    #[test]
    fn match_enum_lengkap_dengan_pengikat_bertipe() {
        assert_eq!(
            prog_e("fn f(e: E) -> i32 { match e { E::A(x, ok) => if ok { x } else { 0 }, E::B => 0 } }"),
            Ok(())
        );
        assert_eq!(
            prog_e("fn f(e: E) -> i32 { let r = match e { E::A(x, _) => x, E::B => 0 }; r }"),
            Ok(())
        );
    }

    #[test]
    fn match_bool_lengkap_dan_tidak() {
        assert_eq!(
            periksa_prog("fn f(b: bool) -> i32 { match b { true => 1, false => 0 } }"),
            Ok(())
        );
        let (pesan, b, k) = galat_prog("fn f(b: bool) -> i32 { match b { true => 1 } }");
        assert!(pesan.contains("nilai 'false' belum tercakup"), "{}", pesan);
        assert_eq!((b, k), (1, 24));
    }

    #[test]
    fn match_enum_tidak_lengkap() {
        let (pesan, b, k) = galat_e("fn f(e: E) -> i32 { match e { E::B => 0 } }");
        assert!(pesan.contains("varian 'E::A' belum tercakup"), "{}", pesan);
        assert_eq!((b, k), (2, 21));
        let (pesan, _, _) = galat_e("fn f(e: E) -> i32 { match e { E::A(1, _) => 1, E::B => 0 } }");
        assert!(pesan.contains("varian 'E::A' belum tercakup"), "{}", pesan);
    }

    #[test]
    fn match_int_tanpa_semua_dan_tanpa_cabang() {
        let (pesan, _, _) = galat_prog("fn f(n: i32) -> i32 { match n { 0 => 1 } }");
        assert!(pesan.contains("tambahkan cabang '_'"), "{}", pesan);
        let (pesan, _, _) = galat_e("fn f(e: E) { match e { } }");
        assert!(pesan.contains("match tidak lengkap"), "{}", pesan);
    }

    #[test]
    fn pola_tipe_salah_ditolak_berposisi() {
        let (pesan, b, k) = galat_prog("fn f(n: i32) -> i32 { match n { true => 1, _ => 2 } }");
        assert!(
            pesan.contains("pola bertipe Bool tidak cocok dengan nilai bertipe Int"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (1, 33));
        let (pesan, _, _) = galat_e("fn f(n: i32) -> i32 { match n { E::B => 1, _ => 2 } }");
        assert!(pesan.contains("pola bertipe E tidak cocok"), "{}", pesan);
    }

    #[test]
    fn pola_varian_salah_ditolak_berposisi() {
        let (pesan, b, k) = galat_e("fn f(e: E) -> i32 { match e { E::Z => 0, _ => 1 } }");
        assert!(
            pesan.contains("enum 'E' tidak punya varian 'Z'"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (2, 31));
        let (pesan, b, k) = galat_e("fn f(e: E) -> i32 { match e { E::A(x) => 0, _ => 1 } }");
        assert!(pesan.contains("butuh 2 data, diberi 1"), "{}", pesan);
        assert_eq!((b, k), (2, 31));
        let (pesan, _, _) =
            galat_prog("struct P { x: i32 }\nfn f(p: P) -> i32 { match p { P::x => 0, _ => 1 } }");
        assert!(pesan.contains("'P' bukan enum"), "{}", pesan);
    }

    #[test]
    fn cabang_match_beda_tipe_ditandai_di_badan() {
        let (pesan, b, k) = galat_prog("fn f(n: i32) -> i32 { match n { 0 => 1, _ => true } }");
        assert!(pesan.contains("cabang match bertipe Bool"), "{}", pesan);
        assert_eq!((b, k), (1, 46));
    }

    #[test]
    fn pengikat_berlaku_di_badan_dan_tidak_bocor_atau_mut() {
        assert_eq!(
            periksa_prog("fn f(n: i32) -> i32 { match n { m => m + 1 } }"),
            Ok(())
        );
        let (pesan, _, _) = galat_prog("fn f(n: i32) -> i32 { match n { m => 1 }; m }");
        assert!(pesan.contains("'m' belum didefinisikan"), "{}", pesan);
        let (pesan, _, _) = galat_prog("fn f(n: i32) { match n { m => { m = 2 } } }");
        assert!(pesan.contains("'m' tidak dapat diubah"), "{}", pesan);
    }

    #[test]
    fn pengikat_ganda_dalam_satu_pola_ditolak() {
        let (pesan, b, k) = galat_e("fn f(e: E) -> i32 { match e { E::A(x, x) => 1, E::B => 0 } }");
        assert!(pesan.contains("nama 'x' ganda dalam pola"), "{}", pesan);
        assert_eq!((b, k), (2, 39));
    }

    const MS: &str = "struct P { x: i32 }\nimpl P {\n    fn dapat(self) -> i32 { self.x }\n    fn tambah(self, n: i32) -> i32 { self.x + n }\n    fn baru(x: i32) -> P { P { x: x } }\n}\n";

    fn ok_m(isi: &str) {
        let src = format!("{}{}", MS, isi);
        assert!(periksa_prog(&src).is_ok(), "{:?}", periksa_prog(&src));
    }

    fn galat_m(isi: &str) -> (String, usize, usize) {
        galat_prog(&format!("{}{}", MS, isi))
    }

    #[test]
    fn metode_berpenerima_lolos_dengan_dan_tanpa_argumen() {
        ok_m("fn g(p: P) -> i32 { p.dapat() + p.tambah(2) }");
        ok_m("fn g() { let p = P::baru(1); let n: i32 = p.dapat(); }");
    }

    #[test]
    fn metode_jumlah_dan_tipe_argumen_salah() {
        let (pesan, b, k) = galat_m("fn g(p: P) -> i32 { p.tambah() }");
        assert_eq!(pesan, "metode 'P::tambah' butuh 1 argumen, diberi 0");
        assert_eq!((b, k), (7, 21));
        let (pesan, b, k) = galat_m("fn g(p: P) -> i32 { p.tambah(true) }");
        assert!(
            pesan.contains("tidak cocok dengan parameter bertipe Int"),
            "{}",
            pesan
        );
        assert_eq!((b, k), (7, 30));
    }

    #[test]
    fn fungsi_terkait_lolos_dan_argumen_diperiksa() {
        ok_m("fn g() -> P { P::baru(1) }");
        let (pesan, b, k) = galat_m("fn g() -> P { P::baru(1, 2) }");
        assert_eq!(pesan, "metode 'P::baru' butuh 1 argumen, diberi 2");
        assert_eq!((b, k), (7, 15));
        let (pesan, _, _) = galat_m("fn g() -> P { P::baru(true) }");
        assert!(
            pesan.contains("tidak cocok dengan parameter bertipe Int"),
            "{}",
            pesan
        );
    }

    #[test]
    fn fungsi_terkait_dipanggil_sebagai_metode_ditolak() {
        let (pesan, b, k) = galat_m("fn g(p: P) -> P { p.baru(1) }");
        assert_eq!(pesan, "struct 'P' tidak punya metode 'baru'");
        assert_eq!((b, k), (7, 19));
    }

    #[test]
    fn metode_berpenerima_dipanggil_sebagai_jalur_ditolak() {
        let (pesan, b, k) = galat_m("fn g() -> i32 { P::dapat() }");
        assert_eq!(
            pesan,
            "metode 'P::dapat' butuh penerima; panggil sebagai a.dapat(..)"
        );
        assert_eq!((b, k), (7, 17));
    }

    #[test]
    fn metode_tidak_ada_atau_objek_bukan_tipe_pengguna() {
        let (pesan, _, _) = galat_m("fn g(p: P) { p.hilang() }");
        assert_eq!(pesan, "struct 'P' tidak punya metode 'hilang'");
        let (pesan, b, k) = galat_m("fn g(a: i32) { a.f() }");
        assert_eq!(pesan, "tipe Int tidak punya metode 'f'");
        assert_eq!((b, k), (7, 16));
        let (pesan, _, _) = galat_m("fn g() { P::hilang() }");
        assert_eq!(pesan, "tipe 'P' tidak punya fungsi terkait 'hilang'");
    }

    #[test]
    fn panggilan_boleh_mendahului_definisi_dan_antar_metode() {
        let src = "fn g(p: P) -> i32 { p.a() }\nstruct P { x: i32 }\nimpl P { fn a(self) -> i32 { self.b() + P::c() } }\nimpl P { fn b(self) -> i32 { 1 } fn c() -> i32 { 2 } }";
        assert!(periksa_prog(src).is_ok(), "{:?}", periksa_prog(src));
    }

    #[test]
    fn self_tidak_mut_dan_hanya_ada_pada_metode_berpenerima() {
        let (pesan, _, _) =
            galat_prog("struct P { x: i32 }\nimpl P { fn f(self) { self = self } }");
        assert!(pesan.contains("mut"), "{}", pesan);
        let (pesan, b, k) = galat_prog("struct P { x: i32 }\nimpl P { fn f() -> i32 { self.x } }");
        assert!(pesan.contains("self"), "{}", pesan);
        assert_eq!((b, k), (2, 26));
    }

    #[test]
    fn badan_metode_memakai_medan_self_dan_tipe_balik_diperiksa() {
        let (pesan, _, _) =
            galat_prog("struct P { x: i32 }\nimpl P { fn f(self) -> bool { self.x } }");
        assert!(pesan.contains("tidak cocok dengan tipe balik"), "{}", pesan);
    }

    #[test]
    fn metode_pada_enum_dengan_match_self() {
        let src = "enum E { A, B }\nimpl E { fn n(self) -> i32 { match self { E::A => 1, E::B => 2, } } fn awal() -> E { E::A } }\nfn g() -> i32 { let e = E::awal(); e.n() }";
        assert!(periksa_prog(src).is_ok(), "{:?}", periksa_prog(src));
        let (pesan, _, _) = galat_prog("enum E { A, B }\nimpl E { fn A() {} }");
        assert_eq!(pesan, "metode 'A' bentrok dengan varian enum 'E'");
        let (pesan, _, _) = galat_prog("enum E { A }\nfn g(e: E) { e.n() }");
        assert_eq!(pesan, "enum 'E' tidak punya metode 'n'");
    }

    #[test]
    fn metode_ganda_lintas_impl_ditolak_dan_beda_tipe_boleh() {
        let (pesan, b, _) =
            galat_prog("struct P { x: i32 }\nimpl P { fn f() {} }\nimpl P { fn f() {} }");
        assert_eq!(pesan, "metode 'f' pada impl 'P' sudah didefinisikan");
        assert_eq!(b, 3);
        let src =
            "struct P { x: i32 }\nstruct Q { y: i32 }\nimpl P { fn f() {} }\nimpl Q { fn f() {} }";
        assert!(periksa_prog(src).is_ok());
    }

    #[test]
    fn metode_mengembalikan_tipe_pengguna_dan_berantai() {
        let src = "struct P { x: i32 }\nimpl P { fn salin(self) -> P { P { x: self.x } } fn dapat(self) -> i32 { self.x } }\nfn g(p: P) -> i32 { p.salin().dapat() }";
        assert!(periksa_prog(src).is_ok(), "{:?}", periksa_prog(src));
    }

    #[test]
    fn jalur_varian_tetap_diprioritaskan_dan_tipe_dasar_tak_punya_fungsi_terkait() {
        let src =
            "enum E { A(i32) }\nimpl E { fn baru() -> E { E::A(1) } }\nfn g() -> E { E::A(2) }";
        assert!(periksa_prog(src).is_ok(), "{:?}", periksa_prog(src));
        let (pesan, _, _) = galat_prog("fn g() { i32::baru() }");
        assert_eq!(pesan, "tipe 'i32' tidak punya fungsi terkait 'baru'");
    }

    #[test]
    fn match_kelengkapan_bersarang_dan_return_di_cabang() {
        let src = "\
enum B { X, Y }
enum A { K(B), Kosong }
fn f(a: A) -> i32 {
    match a {
        A::K(B::X) => 1,
        A::K(B::Y) => return 2,
        A::Kosong => 3,
    }
}
fn g(c: bool) -> i32 {
    let x: i32 = if c { return 0 } else { 5 }
    x
}";
        assert!(periksa_prog(src).is_ok(), "{:?}", periksa_prog(src));

        let tak_lengkap = "\
enum B { X, Y }
enum A { K(B), Kosong }
fn f(a: A) -> i32 {
    match a {
        A::K(B::X) => 1,
        A::Kosong => 3,
    }
}";
        let (pesan, _, _) = galat_prog(tak_lengkap);
        assert!(pesan.contains("B::Y"), "{}", pesan);
    }
}
