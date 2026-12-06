//! Backend Python (M7 langkah 1): menurunkan `ProgramIr` menjadi kode Python 3.
//! Mendukung ekspresi dasar, fungsi tingkat atas, `let`, blok, `if`/`else`, `while`,
//! `for` pada rentang, penugasan, `return`, panggilan fungsi, `struct` (dict), `enum` (tuple
//! bertag), `match`, serta `impl` (metode berpenerima `self` dan fungsi terkait).

use crate::ir::{ir_berakhir_return, FungsiIr, Ir, JenisIr, PernyataanIr, PolaIr, ProgramIr};
use crate::kesalahan::Kesalahan;
use crate::parser::Op;
use crate::tipe::Tipe;
use std::collections::HashMap;

fn galat(pesan: impl Into<String>) -> Kesalahan {
    Kesalahan::baru(pesan, 0, 0)
}

const HELPER_BAGI: &str = "\
def _lontar_bagi(a, b):
    q = abs(a) // abs(b)
    return -q if (a < 0) ^ (b < 0) else q
";

/// Menghasilkan kode Python 3 dari `ProgramIr`.
pub fn ke_py(program: &ProgramIr) -> Result<String, Kesalahan> {
    let mut gen = Generator::baru();
    let mut sudah = false;
    for f in &program.fungsi {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(f, nama_aman_py(&f.nama))?;
        sudah = true;
    }
    for m in &program.metode {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(&m.fungsi, nama_metode_py(&m.tipe, &m.fungsi.nama))?;
        sudah = true;
    }
    if gen.pakai_bagi {
        if gen.keluaran.is_empty() {
            Ok(HELPER_BAGI.to_string())
        } else {
            Ok(format!("{}\n{}", HELPER_BAGI, gen.keluaran))
        }
    } else {
        Ok(gen.keluaran)
    }
}

struct Generator {
    keluaran: String,
    indent: usize,
    hitung_sementara: usize,
    lingkup: Vec<HashMap<String, String>>,
    pakai_bagi: bool,
}

impl Generator {
    fn baru() -> Self {
        Generator {
            keluaran: String::new(),
            indent: 0,
            hitung_sementara: 0,
            lingkup: Vec::new(),
            pakai_bagi: false,
        }
    }

    fn sementara(&mut self) -> String {
        let id = self.hitung_sementara;
        self.hitung_sementara += 1;
        format!("_t{}", id)
    }

    fn tulis_baris(&mut self, teks: &str) {
        if teks.is_empty() {
            self.keluaran.push('\n');
        } else {
            for _ in 0..self.indent {
                self.keluaran.push_str("    ");
            }
            self.keluaran.push_str(teks);
            self.keluaran.push('\n');
        }
    }

    fn buka_lingkup(&mut self) {
        self.lingkup.push(HashMap::new());
    }

    fn tutup_lingkup(&mut self) {
        self.lingkup.pop();
    }

    fn daftar_nama(&mut self, nama: &str) -> String {
        let aman = nama_aman_py(nama);
        let sudah_ada = self.lingkup.iter().any(|m| m.contains_key(nama));
        let py_nama = if sudah_ada {
            let id = self.hitung_sementara;
            self.hitung_sementara += 1;
            format!("{}_{}", aman, id)
        } else {
            aman
        };
        if let Some(m) = self.lingkup.last_mut() {
            m.insert(nama.to_string(), py_nama.clone());
        }
        py_nama
    }

    fn cari_nama(&self, nama: &str) -> String {
        for m in self.lingkup.iter().rev() {
            if let Some(py) = m.get(nama) {
                return py.clone();
            }
        }
        nama_aman_py(nama)
    }

    fn turunkan_fungsi(&mut self, f: &FungsiIr, nama_fn: String) -> Result<(), Kesalahan> {
        self.buka_lingkup();
        let mut params = Vec::with_capacity(f.param.len());
        for (p, _) in &f.param {
            params.push(self.daftar_nama(p));
        }
        self.tulis_baris(&format!("def {}({}):", nama_fn, params.join(", ")));
        self.indent += 1;
        let len_awal = self.keluaran.len();

        match &f.badan.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                for p in pernyataan {
                    self.turunkan_pernyataan(p)?;
                }
                if let Some(n) = nilai {
                    if f.balik == Tipe::Unit || ir_berakhir_return(n) {
                        self.turunkan_pernyataan_ekspr(n)?;
                    } else {
                        let v = self.turunkan_ekspr(n)?;
                        self.tulis_baris(&format!("return {}", v));
                    }
                }
            }
            _ => {
                if f.balik == Tipe::Unit {
                    self.turunkan_pernyataan_ekspr(&f.badan)?;
                } else {
                    let v = self.turunkan_ekspr(&f.badan)?;
                    self.tulis_baris(&format!("return {}", v));
                }
            }
        }

        if self.keluaran.len() == len_awal {
            self.tulis_baris("pass");
        }
        self.indent -= 1;
        self.tutup_lingkup();
        Ok(())
    }

    fn turunkan_pernyataan(&mut self, p: &PernyataanIr) -> Result<(), Kesalahan> {
        match p {
            PernyataanIr::Let {
                nama,
                ubah: _,
                nilai,
            } => {
                let v = self.turunkan_ekspr(nilai)?;
                let py_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!("{} = {}", py_nama, v));
                Ok(())
            }
            PernyataanIr::Ekspresi(e) => self.turunkan_pernyataan_ekspr(e),
        }
    }

    fn turunkan_pernyataan_ekspr(&mut self, ir: &Ir) -> Result<(), Kesalahan> {
        match &ir.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                self.buka_lingkup();
                for p in pernyataan {
                    self.turunkan_pernyataan(p)?;
                }
                if let Some(n) = nilai {
                    self.turunkan_pernyataan_ekspr(n)?;
                }
                self.tutup_lingkup();
                Ok(())
            }
            JenisIr::Jika {
                syarat,
                maka,
                lainnya,
            } => self.turunkan_jika(syarat, maka, lainnya.as_deref(), None),
            JenisIr::Selama { syarat, badan } => self.turunkan_selama(syarat, badan),
            JenisIr::Untuk {
                nama,
                awal,
                akhir,
                termasuk,
                badan,
            } => self.turunkan_untuk(nama, awal, akhir, *termasuk, badan),
            JenisIr::Tugas { nama, nilai } => {
                let v = self.turunkan_ekspr(nilai)?;
                let py_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {}", py_nama, v));
                Ok(())
            }
            JenisIr::Balik(opt) => self.turunkan_balik(opt.as_deref()),
            JenisIr::Cocok { nilai, lengan } => self.turunkan_cocok(nilai, lengan, None),
            _ => {
                let e = self.turunkan_ekspr(ir)?;
                if !is_literal_tak_berefek(&ir.jenis) {
                    self.tulis_baris(&e);
                }
                Ok(())
            }
        }
    }

    fn turunkan_blok_isi(&mut self, ir: &Ir, sasaran: Option<&str>) -> Result<(), Kesalahan> {
        let len_awal = self.keluaran.len();
        self.buka_lingkup();
        match &ir.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                for p in pernyataan {
                    self.turunkan_pernyataan(p)?;
                }
                if let Some(n) = nilai {
                    if let Some(s) = sasaran {
                        if ir_berakhir_return(n) {
                            self.turunkan_pernyataan_ekspr(n)?;
                        } else {
                            let v = self.turunkan_ekspr(n)?;
                            self.tulis_baris(&format!("{} = {}", s, v));
                        }
                    } else {
                        self.turunkan_pernyataan_ekspr(n)?;
                    }
                }
            }
            _ => {
                if let Some(s) = sasaran {
                    if ir_berakhir_return(ir) {
                        self.turunkan_pernyataan_ekspr(ir)?;
                    } else {
                        let v = self.turunkan_ekspr(ir)?;
                        self.tulis_baris(&format!("{} = {}", s, v));
                    }
                } else {
                    self.turunkan_pernyataan_ekspr(ir)?;
                }
            }
        }
        self.tutup_lingkup();
        if self.keluaran.len() == len_awal {
            self.tulis_baris("pass");
        }
        Ok(())
    }

    fn turunkan_jika(
        &mut self,
        syarat: &Ir,
        maka: &Ir,
        lainnya: Option<&Ir>,
        sasaran: Option<&str>,
    ) -> Result<(), Kesalahan> {
        let cond = self.turunkan_ekspr(syarat)?;
        self.tulis_baris(&format!("if {}:", cond));
        self.indent += 1;
        self.turunkan_blok_isi(maka, sasaran)?;
        self.indent -= 1;

        if let Some(l) = lainnya {
            self.turunkan_rantai_else(Some(l), sasaran)?;
        }
        Ok(())
    }

    fn turunkan_rantai_else(
        &mut self,
        lainnya: Option<&Ir>,
        sasaran: Option<&str>,
    ) -> Result<(), Kesalahan> {
        if let Some(l) = lainnya {
            match &l.jenis {
                JenisIr::Jika {
                    syarat,
                    maka,
                    lainnya: l2,
                } if !butuh_pernyataan(syarat) => {
                    let cond = self.turunkan_ekspr(syarat)?;
                    self.tulis_baris(&format!("elif {}:", cond));
                    self.indent += 1;
                    self.turunkan_blok_isi(maka, sasaran)?;
                    self.indent -= 1;
                    self.turunkan_rantai_else(l2.as_deref(), sasaran)
                }
                _ => {
                    self.tulis_baris("else:");
                    self.indent += 1;
                    self.turunkan_blok_isi(l, sasaran)?;
                    self.indent -= 1;
                    Ok(())
                }
            }
        } else {
            Ok(())
        }
    }

    fn turunkan_selama(&mut self, syarat: &Ir, badan: &Ir) -> Result<(), Kesalahan> {
        if butuh_pernyataan(syarat) {
            self.tulis_baris("while True:");
            self.indent += 1;
            let cond = self.turunkan_ekspr(syarat)?;
            self.tulis_baris(&format!("if not ({}):", cond));
            self.indent += 1;
            self.tulis_baris("break");
            self.indent -= 1;
            self.turunkan_blok_isi(badan, None)?;
            self.indent -= 1;
        } else {
            let cond = self.turunkan_ekspr(syarat)?;
            self.tulis_baris(&format!("while {}:", cond));
            self.indent += 1;
            self.turunkan_blok_isi(badan, None)?;
            self.indent -= 1;
        }
        Ok(())
    }

    fn turunkan_untuk(
        &mut self,
        nama: &str,
        awal: &Ir,
        akhir: &Ir,
        termasuk: bool,
        badan: &Ir,
    ) -> Result<(), Kesalahan> {
        let v_awal = self.turunkan_ekspr(awal)?;
        let v_akhir = self.turunkan_ekspr(akhir)?;
        self.buka_lingkup();
        let py_nama = self.daftar_nama(nama);
        let batas = if termasuk {
            format!("({}) + 1", v_akhir)
        } else {
            v_akhir
        };
        self.tulis_baris(&format!("for {} in range({}, {}):", py_nama, v_awal, batas));
        self.indent += 1;
        self.turunkan_blok_isi(badan, None)?;
        self.indent -= 1;
        self.tutup_lingkup();
        Ok(())
    }

    fn turunkan_balik(&mut self, opt: Option<&Ir>) -> Result<(), Kesalahan> {
        match opt {
            Some(e) if e.tipe == Tipe::Unit => {
                self.turunkan_pernyataan_ekspr(e)?;
                self.tulis_baris("return");
            }
            Some(e) => {
                let v = self.turunkan_ekspr(e)?;
                self.tulis_baris(&format!("return {}", v));
            }
            None => {
                self.tulis_baris("return");
            }
        }
        Ok(())
    }

    fn turunkan_ekspr(&mut self, ir: &Ir) -> Result<String, Kesalahan> {
        match &ir.jenis {
            JenisIr::Int(n) => Ok(n.to_string()),
            JenisIr::Float(x) => Ok(format_float(*x)),
            JenisIr::Bool(b) => Ok(if *b { "True" } else { "False" }.to_string()),
            JenisIr::Str(s) => Ok(escape_py_str(s)),
            JenisIr::Char(c) => Ok(escape_py_str(&c.to_string())),
            JenisIr::Nama(n) => Ok(self.cari_nama(n)),
            JenisIr::Negasi(x) => {
                let v = self.turunkan_ekspr(x)?;
                Ok(format!("(-{})", v))
            }
            JenisIr::Tidak(x) => {
                let v = self.turunkan_ekspr(x)?;
                Ok(format!("(not {})", v))
            }
            JenisIr::Biner { op, kiri, kanan } => {
                if matches!(op, Op::Dan | Op::Atau) && butuh_pernyataan(kanan) {
                    let k = self.turunkan_ekspr(kiri)?;
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("{} = {}", tmp, k));
                    let cond = if *op == Op::Dan {
                        tmp.clone()
                    } else {
                        format!("not {}", tmp)
                    };
                    self.tulis_baris(&format!("if {}:", cond));
                    self.indent += 1;
                    let ka = self.turunkan_ekspr(kanan)?;
                    self.tulis_baris(&format!("{} = {}", tmp, ka));
                    self.indent -= 1;
                    return Ok(tmp);
                }
                let k = self.turunkan_ekspr(kiri)?;
                let ka = self.turunkan_ekspr(kanan)?;
                if *op == Op::Bagi && kiri.tipe == Tipe::Int {
                    self.pakai_bagi = true;
                    Ok(format!("_lontar_bagi({}, {})", k, ka))
                } else {
                    Ok(format!("({} {} {})", k, op_py(*op), ka))
                }
            }
            JenisIr::Blok { pernyataan, nilai } => {
                if ir.tipe == Tipe::Unit {
                    self.buka_lingkup();
                    for p in pernyataan {
                        self.turunkan_pernyataan(p)?;
                    }
                    if let Some(n) = nilai {
                        self.turunkan_pernyataan_ekspr(n)?;
                    }
                    self.tutup_lingkup();
                    Ok("None".to_string())
                } else {
                    let tmp = self.sementara();
                    self.buka_lingkup();
                    for p in pernyataan {
                        self.turunkan_pernyataan(p)?;
                    }
                    if let Some(n) = nilai {
                        let v = self.turunkan_ekspr(n)?;
                        self.tulis_baris(&format!("{} = {}", tmp, v));
                    }
                    self.tutup_lingkup();
                    Ok(tmp)
                }
            }
            JenisIr::Jika {
                syarat,
                maka,
                lainnya,
            } => {
                if ir.tipe == Tipe::Unit {
                    self.turunkan_jika(syarat, maka, lainnya.as_deref(), None)?;
                    Ok("None".to_string())
                } else {
                    let tmp = self.sementara();
                    self.turunkan_jika(syarat, maka, lainnya.as_deref(), Some(&tmp))?;
                    Ok(tmp)
                }
            }
            JenisIr::Selama { syarat, badan } => {
                self.turunkan_selama(syarat, badan)?;
                Ok("None".to_string())
            }
            JenisIr::Untuk {
                nama,
                awal,
                akhir,
                termasuk,
                badan,
            } => {
                self.turunkan_untuk(nama, awal, akhir, *termasuk, badan)?;
                Ok("None".to_string())
            }
            JenisIr::Tugas { nama, nilai } => {
                let v = self.turunkan_ekspr(nilai)?;
                let py_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {}", py_nama, v));
                Ok("None".to_string())
            }
            JenisIr::Balik(opt) => {
                self.turunkan_balik(opt.as_deref())?;
                Ok("None".to_string())
            }
            JenisIr::Panggil { fungsi, arg } => {
                let mut args = Vec::with_capacity(arg.len());
                for a in arg {
                    args.push(self.turunkan_ekspr(a)?);
                }
                if fungsi == "cetak" {
                    if arg[0].tipe == Tipe::Bool {
                        return Ok(format!("print(\"true\" if {} else \"false\")", args[0]));
                    }
                    return Ok(format!("print({})", args[0]));
                }
                Ok(format!("{}({})", nama_aman_py(fungsi), args.join(", ")))
            }
            JenisIr::LiteralStruct { nama: _, medan } => {
                let mut pasangan = Vec::with_capacity(medan.len());
                for (k, v) in medan {
                    let vj = self.turunkan_ekspr(v)?;
                    pasangan.push(format!("{}: {}", escape_py_str(k), vj));
                }
                Ok(format!("{{{}}}", pasangan.join(", ")))
            }
            JenisIr::Medan { objek, nama } => {
                let obj = self.turunkan_ekspr(objek)?;
                Ok(format!("{}[{}]", obj, escape_py_str(nama)))
            }
            JenisIr::Varian {
                enumerasi: _,
                varian,
                arg,
            } => {
                let mut bagian = vec![escape_py_str(varian)];
                for a in arg {
                    bagian.push(self.turunkan_ekspr(a)?);
                }
                if bagian.len() == 1 {
                    Ok(format!("({},)", bagian[0]))
                } else {
                    Ok(format!("({})", bagian.join(", ")))
                }
            }
            JenisIr::Cocok { nilai, lengan } => {
                if ir.tipe == Tipe::Unit {
                    self.turunkan_cocok(nilai, lengan, None)?;
                    Ok("None".to_string())
                } else {
                    let tmp = self.sementara();
                    self.turunkan_cocok(nilai, lengan, Some(&tmp))?;
                    Ok(tmp)
                }
            }
            JenisIr::PanggilMetode { tipe, metode, arg } => {
                let mut args = Vec::with_capacity(arg.len());
                for a in arg {
                    args.push(self.turunkan_ekspr(a)?);
                }
                Ok(format!(
                    "{}({})",
                    nama_metode_py(tipe, metode),
                    args.join(", ")
                ))
            }
        }
    }

    fn turunkan_cocok(
        &mut self,
        nilai: &Ir,
        lengan: &[(PolaIr, Ir)],
        sasaran: Option<&str>,
    ) -> Result<(), Kesalahan> {
        let v_nilai = self.turunkan_ekspr(nilai)?;
        if lengan.is_empty() {
            if !is_literal_tak_berefek(&nilai.jenis) {
                self.tulis_baris(&v_nilai);
            }
            return Ok(());
        }
        let target = self.sementara();
        self.tulis_baris(&format!("{} = {}", target, v_nilai));

        for (i, (pola, badan)) in lengan.iter().enumerate() {
            let cond = pola_kondisi(pola, &target)?;
            let terakhir = match (&cond, i) {
                (Some(c), 0) => {
                    self.tulis_baris(&format!("if {}:", c));
                    false
                }
                (Some(c), _) => {
                    self.tulis_baris(&format!("elif {}:", c));
                    false
                }
                (None, 0) => {
                    self.buka_lingkup();
                    self.pola_ikat(pola, &target);
                    self.turunkan_blok_isi(badan, sasaran)?;
                    self.tutup_lingkup();
                    break;
                }
                (None, _) => {
                    self.tulis_baris("else:");
                    true
                }
            };
            self.indent += 1;
            self.buka_lingkup();
            self.pola_ikat(pola, &target);
            self.turunkan_blok_isi(badan, sasaran)?;
            self.tutup_lingkup();
            self.indent -= 1;
            if terakhir {
                break;
            }
        }
        Ok(())
    }

    fn pola_ikat(&mut self, pola: &PolaIr, target: &str) {
        match pola {
            PolaIr::Ikat(nama) => {
                let py_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!("{} = {}", py_nama, target));
            }
            PolaIr::Varian { sub, .. } => {
                for (i, sp) in sub.iter().enumerate() {
                    self.pola_ikat(sp, &format!("{}[{}]", target, i + 1));
                }
            }
            PolaIr::Literal(_) | PolaIr::Bebas => {}
        }
    }
}

fn pola_kondisi(pola: &PolaIr, target: &str) -> Result<Option<String>, Kesalahan> {
    match pola {
        PolaIr::Literal(lit) => {
            let lit_py = literal_pola_py(lit)?;
            Ok(Some(format!("{} == {}", target, lit_py)))
        }
        PolaIr::Bebas | PolaIr::Ikat(_) => Ok(None),
        PolaIr::Varian { varian, sub, .. } => {
            let mut bagian = vec![format!("{}[0] == {}", target, escape_py_str(varian))];
            for (i, sp) in sub.iter().enumerate() {
                if let Some(c) = pola_kondisi(sp, &format!("{}[{}]", target, i + 1))? {
                    bagian.push(c);
                }
            }
            Ok(Some(bagian.join(" and ")))
        }
    }
}

fn literal_pola_py(lit: &Ir) -> Result<String, Kesalahan> {
    match &lit.jenis {
        JenisIr::Int(n) => Ok(n.to_string()),
        JenisIr::Negasi(x) => {
            if let JenisIr::Int(n) = x.jenis {
                Ok(format!("(-{})", n))
            } else {
                Err(galat("pola literal tidak valid di backend Python"))
            }
        }
        JenisIr::Bool(b) => Ok(if *b { "True" } else { "False" }.to_string()),
        JenisIr::Str(s) => Ok(escape_py_str(s)),
        JenisIr::Char(c) => Ok(escape_py_str(&c.to_string())),
        _ => Err(galat("pola literal tidak valid di backend Python")),
    }
}

fn op_py(op: Op) -> &'static str {
    match op {
        Op::Tambah => "+",
        Op::Kurang => "-",
        Op::Kali => "*",
        Op::Bagi => "/",
        Op::Sisa => "%",
        Op::Sama => "==",
        Op::BedaDari => "!=",
        Op::KurangDari => "<",
        Op::KurangSama => "<=",
        Op::LebihDari => ">",
        Op::LebihSama => ">=",
        Op::Dan => "and",
        Op::Atau => "or",
    }
}

fn butuh_pernyataan(ir: &Ir) -> bool {
    match &ir.jenis {
        JenisIr::Blok { .. }
        | JenisIr::Jika { .. }
        | JenisIr::Selama { .. }
        | JenisIr::Untuk { .. }
        | JenisIr::Tugas { .. }
        | JenisIr::Balik(_)
        | JenisIr::Cocok { .. } => true,
        JenisIr::Negasi(x) | JenisIr::Tidak(x) => butuh_pernyataan(x),
        JenisIr::Biner { kiri, kanan, .. } => butuh_pernyataan(kiri) || butuh_pernyataan(kanan),
        JenisIr::Panggil { arg, .. }
        | JenisIr::Varian { arg, .. }
        | JenisIr::PanggilMetode { arg, .. } => arg.iter().any(butuh_pernyataan),
        JenisIr::LiteralStruct { medan, .. } => medan.iter().any(|(_, v)| butuh_pernyataan(v)),
        JenisIr::Medan { objek, .. } => butuh_pernyataan(objek),
        _ => false,
    }
}

fn is_literal_tak_berefek(jenis: &JenisIr) -> bool {
    matches!(
        jenis,
        JenisIr::Int(_)
            | JenisIr::Float(_)
            | JenisIr::Bool(_)
            | JenisIr::Str(_)
            | JenisIr::Char(_)
            | JenisIr::Nama(_)
    )
}

fn format_float(x: f64) -> String {
    if x.is_nan() {
        "float('nan')".to_string()
    } else if x.is_infinite() {
        if x.is_sign_negative() {
            "float('-inf')".to_string()
        } else {
            "float('inf')".to_string()
        }
    } else if x.fract() == 0.0 {
        format!("{:.1}", x)
    } else {
        x.to_string()
    }
}

fn escape_py_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\x00"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn nama_metode_py(tipe: &str, metode: &str) -> String {
    format!("_m_{}_{}", tipe, metode)
}

fn nama_aman_py(nama: &str) -> String {
    match nama {
        "False" | "None" | "True" | "and" | "as" | "assert" | "async" | "await" | "break"
        | "class" | "continue" | "def" | "del" | "elif" | "else" | "except" | "finally" | "for"
        | "from" | "global" | "if" | "import" | "in" | "is" | "lambda" | "nonlocal" | "not"
        | "or" | "pass" | "raise" | "return" | "try" | "while" | "with" | "yield" => {
            format!("_py_{}", nama)
        }
        _ => nama.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::turunkan;
    use crate::lexer::tokenisasi;
    use crate::parser::parse_program;
    use crate::pemeriksa::periksa_program;
    use std::process::Command;

    fn kompilasi_ke_py(sumber: &str) -> Result<String, Kesalahan> {
        let token = tokenisasi(sumber)?;
        let prog = parse_program(&token)?;
        periksa_program(&prog)?;
        let ir = turunkan(&prog)?;
        ke_py(&ir)
    }

    #[test]
    fn snapshot_fungsi_dan_kontrol_alur() {
        let sumber = "\
fn tambah(a: i32, b: i32) -> i32 {
    a + b
}

fn hitung(n: i32) -> i32 {
    let mut s = 0
    for i in 1..=n {
        s = s + i
    }
    s
}";
        let py = kompilasi_ke_py(sumber).unwrap();
        let harapan = "\
def tambah(a, b):
    return (a + b)

def hitung(n):
    s = 0
    for i in range(1, (n) + 1):
        s = (s + i)
    return s
";
        assert_eq!(py, harapan);
    }

    #[test]
    fn jalankan_lengkap_dengan_python3() {
        let sumber = "\
struct Titik { x: i32, y: i32 }
impl Titik {
    fn baru(x: i32, y: i32) -> Titik {
        Titik { x: x, y: y }
    }
    fn jumlah(self) -> i32 {
        self.x + self.y
    }
}

enum B { X, Y }
enum A { K(B), Kosong }

fn nilai_a(a: A) -> i32 {
    match a {
        A::K(B::X) => 10,
        A::K(B::Y) => return 20,
        A::Kosong => 5,
    }
}

fn faktorial(n: i32) -> i32 {
    if n <= 1 { 1 } else { n * faktorial(n - 1) }
}

fn main() -> i32 {
    let t = Titik::baru(3, 4)
    let t2 = Titik::baru(3, 4)
    let sama = if t == t2 { 1 } else { 0 }
    let bagi = (-7) / 2
    let bayang = {
        let t = 100
        t
    }
    faktorial(5) + t.jumlah() + sama + nilai_a(A::K(B::Y)) + bagi + bayang
}";
        let py = kompilasi_ke_py(sumber).unwrap();
        let skrip = format!("{}\nprint(main())\n", py);
        let hasil = match Command::new("python3").arg("-c").arg(&skrip).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!(
                    "tes jalankan_lengkap_dengan_python3 dilewati: 'python3' tidak ditemukan"
                );
                return;
            }
            Err(e) => panic!("gagal menjalankan python3: {}", e),
        };
        assert!(
            hasil.status.success(),
            "python3 gagal: {}",
            String::from_utf8_lossy(&hasil.stderr)
        );
        let stdout = String::from_utf8_lossy(&hasil.stdout);
        // 120 + 7 + 1 + 20 + (-3) + 100 = 245
        assert_eq!(stdout.trim(), "245");
    }
}
