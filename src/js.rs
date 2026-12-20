//! Backend JavaScript (M5 langkah 1-3): menurunkan `ProgramIr` menjadi kode JavaScript.
//! Mendukung ekspresi dasar, fungsi tingkat atas, `let`, blok, `if`/`else`, `while`,
//! `for` pada rentang, penugasan, `return`, panggilan fungsi, `struct` (objek), `enum` (objek
//! bertag), `match`, serta `impl` (metode berpenerima `self` dan fungsi terkait).

use crate::ir::{ir_berakhir_return, FungsiIr, Ir, JenisIr, PernyataanIr, PolaIr, ProgramIr};
use crate::kesalahan::Kesalahan;
use crate::parser::Op;
use crate::tipe::Tipe;
use std::collections::HashMap;

fn galat(pesan: impl Into<String>) -> Kesalahan {
    Kesalahan::baru(pesan, 0, 0)
}

const HELPER_SAMA: &str = "\
function _lontar_sama(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== \"object\" || typeof b !== \"object\") return false;
    const ka = Object.keys(a);
    const kb = Object.keys(b);
    if (ka.length !== kb.length) return false;
    for (const k of ka) {
        if (!Object.prototype.hasOwnProperty.call(b, k) || !_lontar_sama(a[k], b[k])) return false;
    }
    return true;
}
";

/// Menghasilkan kode JavaScript dari `ProgramIr`.
pub fn ke_js(program: &ProgramIr) -> Result<String, Kesalahan> {
    let mut gen = Generator::baru();
    let mut sudah = false;
    for f in &program.fungsi {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(f, nama_aman_js(&f.nama))?;
        sudah = true;
    }
    for m in &program.metode {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(&m.fungsi, nama_metode_js(&m.tipe, &m.fungsi.nama))?;
        sudah = true;
    }
    if gen.pakai_sama {
        if gen.keluaran.is_empty() {
            Ok(HELPER_SAMA.to_string())
        } else {
            Ok(format!("{}\n{}", HELPER_SAMA, gen.keluaran))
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
    pakai_sama: bool,
}

impl Generator {
    fn baru() -> Self {
        Generator {
            keluaran: String::new(),
            indent: 0,
            hitung_sementara: 0,
            lingkup: Vec::new(),
            pakai_sama: false,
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
        let aman = nama_aman_js(nama);
        let sudah_ada_di_lingkup = self
            .lingkup
            .last()
            .map(|m| m.contains_key(nama))
            .unwrap_or(false);
        let js_nama = if sudah_ada_di_lingkup {
            let id = self.hitung_sementara;
            self.hitung_sementara += 1;
            format!("{}_{}", aman, id)
        } else {
            aman
        };
        if let Some(m) = self.lingkup.last_mut() {
            m.insert(nama.to_string(), js_nama.clone());
        }
        js_nama
    }

    fn cari_nama(&self, nama: &str) -> String {
        for m in self.lingkup.iter().rev() {
            if let Some(js) = m.get(nama) {
                return js.clone();
            }
        }
        nama_aman_js(nama)
    }

    fn turunkan_fungsi(&mut self, f: &FungsiIr, nama_fn: String) -> Result<(), Kesalahan> {
        self.buka_lingkup();
        let mut params = Vec::with_capacity(f.param.len());
        for (p, _) in &f.param {
            params.push(self.daftar_nama(p));
        }
        self.tulis_baris(&format!("function {}({}) {{", nama_fn, params.join(", ")));
        self.indent += 1;

        match &f.badan.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                for p in pernyataan {
                    self.turunkan_pernyataan(p)?;
                }
                if let Some(n) = nilai {
                    if f.balik == Tipe::Unit {
                        self.turunkan_pernyataan_ekspr(n)?;
                    } else if matches!(n.jenis, JenisIr::Balik(_)) {
                        self.turunkan_pernyataan_ekspr(n)?;
                    } else {
                        let v = self.turunkan_ekspr(n)?;
                        self.tulis_baris(&format!("return {};", v));
                    }
                }
            }
            _ => {
                if f.balik == Tipe::Unit {
                    self.turunkan_pernyataan_ekspr(&f.badan)?;
                } else {
                    let v = self.turunkan_ekspr(&f.badan)?;
                    self.tulis_baris(&format!("return {};", v));
                }
            }
        }

        self.indent -= 1;
        self.tulis_baris("}");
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
                let js_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!("let {} = {};", js_nama, v));
                Ok(())
            }
            PernyataanIr::Ekspresi(e) => self.turunkan_pernyataan_ekspr(e),
        }
    }

    fn turunkan_pernyataan_ekspr(&mut self, ir: &Ir) -> Result<(), Kesalahan> {
        match &ir.jenis {
            JenisIr::Blok { pernyataan, nilai } => {
                self.tulis_baris("{");
                self.indent += 1;
                self.buka_lingkup();
                for p in pernyataan {
                    self.turunkan_pernyataan(p)?;
                }
                if let Some(n) = nilai {
                    self.turunkan_pernyataan_ekspr(n)?;
                }
                self.tutup_lingkup();
                self.indent -= 1;
                self.tulis_baris("}");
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
                let js_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {};", js_nama, v));
                Ok(())
            }
            JenisIr::Balik(opt) => self.turunkan_balik(opt.as_deref()),
            JenisIr::Cocok { nilai, lengan } => self.turunkan_cocok(nilai, lengan, None),
            _ => {
                let e = self.turunkan_ekspr(ir)?;
                if !is_literal_tak_berefek(&ir.jenis) {
                    self.tulis_baris(&format!("{};", e));
                }
                Ok(())
            }
        }
    }

    fn turunkan_blok_isi(&mut self, ir: &Ir, sasaran: Option<&str>) -> Result<(), Kesalahan> {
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
                            self.tulis_baris(&format!("{} = {};", s, v));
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
                        self.tulis_baris(&format!("{} = {};", s, v));
                    }
                } else {
                    self.turunkan_pernyataan_ekspr(ir)?;
                }
            }
        }
        self.tutup_lingkup();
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
        self.tulis_baris(&format!("if ({}) {{", cond));
        self.indent += 1;
        self.turunkan_blok_isi(maka, sasaran)?;
        self.indent -= 1;

        if let Some(l) = lainnya {
            match &l.jenis {
                JenisIr::Jika {
                    syarat: s2,
                    maka: m2,
                    lainnya: l2,
                } if !butuh_pernyataan(s2) => {
                    let cond2 = self.turunkan_ekspr(s2)?;
                    self.tulis_baris(&format!("}} else if ({}) {{", cond2));
                    self.indent += 1;
                    self.turunkan_blok_isi(m2, sasaran)?;
                    self.indent -= 1;
                    self.turunkan_rantai_else(l2.as_deref(), sasaran)?;
                }
                _ => {
                    self.tulis_baris("} else {");
                    self.indent += 1;
                    self.turunkan_blok_isi(l, sasaran)?;
                    self.indent -= 1;
                    self.tulis_baris("}");
                }
            }
        } else {
            self.tulis_baris("}");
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
                    self.tulis_baris(&format!("}} else if ({}) {{", cond));
                    self.indent += 1;
                    self.turunkan_blok_isi(maka, sasaran)?;
                    self.indent -= 1;
                    self.turunkan_rantai_else(l2.as_deref(), sasaran)
                }
                _ => {
                    self.tulis_baris("} else {");
                    self.indent += 1;
                    self.turunkan_blok_isi(l, sasaran)?;
                    self.indent -= 1;
                    self.tulis_baris("}");
                    Ok(())
                }
            }
        } else {
            self.tulis_baris("}");
            Ok(())
        }
    }

    fn turunkan_selama(&mut self, syarat: &Ir, badan: &Ir) -> Result<(), Kesalahan> {
        if butuh_pernyataan(syarat) {
            self.tulis_baris("while (true) {");
            self.indent += 1;
            let cond = self.turunkan_ekspr(syarat)?;
            self.tulis_baris(&format!("if (!({})) {{ break; }}", cond));
            self.turunkan_blok_isi(badan, None)?;
            self.indent -= 1;
            self.tulis_baris("}");
        } else {
            let cond = self.turunkan_ekspr(syarat)?;
            self.tulis_baris(&format!("while ({}) {{", cond));
            self.indent += 1;
            self.turunkan_blok_isi(badan, None)?;
            self.indent -= 1;
            self.tulis_baris("}");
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
        let akhir_var = self.sementara();
        self.buka_lingkup();
        let js_nama = self.daftar_nama(nama);
        let cmp = if termasuk { "<=" } else { "<" };
        self.tulis_baris(&format!(
            "for (let {} = {}, {} = {}; {} {} {}; {} += 1) {{",
            js_nama, v_awal, akhir_var, v_akhir, js_nama, cmp, akhir_var, js_nama
        ));
        self.indent += 1;
        self.turunkan_blok_isi(badan, None)?;
        self.indent -= 1;
        self.tulis_baris("}");
        self.tutup_lingkup();
        Ok(())
    }

    fn turunkan_balik(&mut self, opt: Option<&Ir>) -> Result<(), Kesalahan> {
        match opt {
            Some(e) if e.tipe == Tipe::Unit => {
                self.turunkan_pernyataan_ekspr(e)?;
                self.tulis_baris("return;");
            }
            Some(e) => {
                let v = self.turunkan_ekspr(e)?;
                self.tulis_baris(&format!("return {};", v));
            }
            None => {
                self.tulis_baris("return;");
            }
        }
        Ok(())
    }

    fn turunkan_ekspr(&mut self, ir: &Ir) -> Result<String, Kesalahan> {
        match &ir.jenis {
            JenisIr::Int(n) => Ok(n.to_string()),
            JenisIr::Float(x) => Ok(format_float(*x)),
            JenisIr::Bool(b) => Ok(if *b { "true" } else { "false" }.to_string()),
            JenisIr::Str(s) => Ok(escape_js_str(s)),
            JenisIr::Char(c) => Ok(escape_js_str(&c.to_string())),
            JenisIr::Nama(n) => Ok(self.cari_nama(n)),
            JenisIr::Negasi(x) => {
                let v = self.turunkan_ekspr(x)?;
                Ok(format!("(-{})", v))
            }
            JenisIr::Tidak(x) => {
                let v = self.turunkan_ekspr(x)?;
                Ok(format!("(!{})", v))
            }
            JenisIr::Biner { op, kiri, kanan } => {
                if matches!(op, Op::Dan | Op::Atau) && butuh_pernyataan(kanan) {
                    let k = self.turunkan_ekspr(kiri)?;
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("let {} = {};", tmp, k));
                    let cond = if *op == Op::Dan {
                        tmp.clone()
                    } else {
                        format!("!{}", tmp)
                    };
                    self.tulis_baris(&format!("if ({}) {{", cond));
                    self.indent += 1;
                    let ka = self.turunkan_ekspr(kanan)?;
                    self.tulis_baris(&format!("{} = {};", tmp, ka));
                    self.indent -= 1;
                    self.tulis_baris("}");
                    return Ok(tmp);
                }
                let k = self.turunkan_ekspr(kiri)?;
                let ka = self.turunkan_ekspr(kanan)?;
                if *op == Op::Bagi && kiri.tipe == Tipe::Int {
                    Ok(format!("Math.trunc({} / {})", k, ka))
                } else if matches!(op, Op::Sama | Op::BedaDari)
                    && matches!(kiri.tipe, Tipe::Nama(_))
                {
                    self.pakai_sama = true;
                    if *op == Op::Sama {
                        Ok(format!("_lontar_sama({}, {})", k, ka))
                    } else {
                        Ok(format!("(!_lontar_sama({}, {}))", k, ka))
                    }
                } else {
                    Ok(format!("({} {} {})", k, op_js(*op), ka))
                }
            }
            JenisIr::Blok { pernyataan, nilai } => {
                if ir.tipe == Tipe::Unit {
                    self.tulis_baris("{");
                    self.indent += 1;
                    self.buka_lingkup();
                    for p in pernyataan {
                        self.turunkan_pernyataan(p)?;
                    }
                    if let Some(n) = nilai {
                        self.turunkan_pernyataan_ekspr(n)?;
                    }
                    self.tutup_lingkup();
                    self.indent -= 1;
                    self.tulis_baris("}");
                    Ok("undefined".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("let {};", tmp));
                    self.tulis_baris("{");
                    self.indent += 1;
                    self.buka_lingkup();
                    for p in pernyataan {
                        self.turunkan_pernyataan(p)?;
                    }
                    if let Some(n) = nilai {
                        let v = self.turunkan_ekspr(n)?;
                        self.tulis_baris(&format!("{} = {};", tmp, v));
                    }
                    self.tutup_lingkup();
                    self.indent -= 1;
                    self.tulis_baris("}");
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
                    Ok("undefined".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("let {};", tmp));
                    self.turunkan_jika(syarat, maka, lainnya.as_deref(), Some(&tmp))?;
                    Ok(tmp)
                }
            }
            JenisIr::Selama { syarat, badan } => {
                self.turunkan_selama(syarat, badan)?;
                Ok("undefined".to_string())
            }
            JenisIr::Untuk {
                nama,
                awal,
                akhir,
                termasuk,
                badan,
            } => {
                self.turunkan_untuk(nama, awal, akhir, *termasuk, badan)?;
                Ok("undefined".to_string())
            }
            JenisIr::Tugas { nama, nilai } => {
                let v = self.turunkan_ekspr(nilai)?;
                let js_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {};", js_nama, v));
                Ok("undefined".to_string())
            }
            JenisIr::Balik(opt) => {
                self.turunkan_balik(opt.as_deref())?;
                Ok("undefined".to_string())
            }
            JenisIr::Panggil { fungsi, arg } => {
                let mut args = Vec::with_capacity(arg.len());
                for a in arg {
                    args.push(self.turunkan_ekspr(a)?);
                }
                if fungsi == "cetak" && arg[0].tipe == Tipe::Float {
                    // `Float` selalu bertitik desimal (`3.0`), seperti Python dan C; String(3) JS = "3".
                    return Ok(format!(
                        "console.log((_v => Number.isInteger(_v) ? _v.toFixed(1) : String(_v))({}))",
                        args[0]
                    ));
                }
                let nama = if fungsi == "cetak" {
                    "console.log".to_string()
                } else {
                    nama_aman_js(fungsi)
                };
                Ok(format!("{}({})", nama, args.join(", ")))
            }
            JenisIr::LiteralStruct { nama: _, medan } => {
                let mut pasangan = Vec::with_capacity(medan.len());
                for (k, v) in medan {
                    let vj = self.turunkan_ekspr(v)?;
                    pasangan.push(format!("{}: {}", k, vj));
                }
                Ok(format!("({{ {} }})", pasangan.join(", ")))
            }
            JenisIr::Medan { objek, nama } => {
                let obj = self.turunkan_ekspr(objek)?;
                Ok(format!("{}.{}", obj, nama))
            }
            JenisIr::Varian {
                enumerasi: _,
                varian,
                arg,
            } => {
                let mut args = Vec::with_capacity(arg.len());
                for a in arg {
                    args.push(self.turunkan_ekspr(a)?);
                }
                Ok(format!(
                    "({{ tag: {}, data: [{}] }})",
                    escape_js_str(varian),
                    args.join(", ")
                ))
            }
            JenisIr::Cocok { nilai, lengan } => {
                if ir.tipe == Tipe::Unit {
                    self.turunkan_cocok(nilai, lengan, None)?;
                    Ok("undefined".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("let {};", tmp));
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
                    nama_metode_js(tipe, metode),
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
                self.tulis_baris(&format!("{};", v_nilai));
            }
            return Ok(());
        }
        let target = self.sementara();
        self.tulis_baris(&format!("const {} = {};", target, v_nilai));

        let mut terbuka = false;
        for (i, (pola, badan)) in lengan.iter().enumerate() {
            let cond = pola_kondisi(pola, &target)?;
            let terakhir = match (&cond, i) {
                (Some(c), 0) => {
                    self.tulis_baris(&format!("if ({}) {{", c));
                    terbuka = true;
                    false
                }
                (Some(c), _) => {
                    self.tulis_baris(&format!("}} else if ({}) {{", c));
                    false
                }
                (None, 0) => {
                    self.tulis_baris("{");
                    terbuka = true;
                    true
                }
                (None, _) => {
                    self.tulis_baris("} else {");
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
        if terbuka {
            self.tulis_baris("}");
        }
        Ok(())
    }

    fn pola_ikat(&mut self, pola: &PolaIr, target: &str) {
        match pola {
            PolaIr::Ikat(nama) => {
                let js_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!("let {} = {};", js_nama, target));
            }
            PolaIr::Varian { sub, .. } => {
                for (i, sp) in sub.iter().enumerate() {
                    self.pola_ikat(sp, &format!("{}.data[{}]", target, i));
                }
            }
            PolaIr::Literal(_) | PolaIr::Bebas => {}
        }
    }
}

fn pola_kondisi(pola: &PolaIr, target: &str) -> Result<Option<String>, Kesalahan> {
    match pola {
        PolaIr::Literal(lit) => {
            let lit_js = literal_pola_js(lit)?;
            Ok(Some(format!("{} === {}", target, lit_js)))
        }
        PolaIr::Bebas | PolaIr::Ikat(_) => Ok(None),
        PolaIr::Varian { varian, sub, .. } => {
            let mut bagian = vec![format!("{}.tag === {}", target, escape_js_str(varian))];
            for (i, sp) in sub.iter().enumerate() {
                if let Some(c) = pola_kondisi(sp, &format!("{}.data[{}]", target, i))? {
                    bagian.push(c);
                }
            }
            Ok(Some(bagian.join(" && ")))
        }
    }
}

fn literal_pola_js(lit: &Ir) -> Result<String, Kesalahan> {
    match &lit.jenis {
        JenisIr::Int(n) => Ok(n.to_string()),
        JenisIr::Negasi(x) => {
            if let JenisIr::Int(n) = x.jenis {
                Ok(format!("(-{})", n))
            } else {
                Err(galat("pola literal tidak valid di backend JS"))
            }
        }
        JenisIr::Bool(b) => Ok(if *b { "true" } else { "false" }.to_string()),
        JenisIr::Str(s) => Ok(escape_js_str(s)),
        JenisIr::Char(c) => Ok(escape_js_str(&c.to_string())),
        _ => Err(galat("pola literal tidak valid di backend JS")),
    }
}

fn op_js(op: Op) -> &'static str {
    match op {
        Op::Tambah => "+",
        Op::Kurang => "-",
        Op::Kali => "*",
        Op::Bagi => "/",
        Op::Sisa => "%",
        Op::Sama => "===",
        Op::BedaDari => "!==",
        Op::KurangDari => "<",
        Op::KurangSama => "<=",
        Op::LebihDari => ">",
        Op::LebihSama => ">=",
        Op::Dan => "&&",
        Op::Atau => "||",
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
        "NaN".to_string()
    } else if x.is_infinite() {
        if x.is_sign_negative() {
            "(-Infinity)".to_string()
        } else {
            "Infinity".to_string()
        }
    } else if x.fract() == 0.0 {
        format!("{:.1}", x)
    } else {
        x.to_string()
    }
}

fn escape_js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn nama_metode_js(tipe: &str, metode: &str) -> String {
    format!("_m_{}_{}", tipe, metode)
}

fn nama_aman_js(nama: &str) -> String {
    match nama {
        "break" | "case" | "catch" | "class" | "const" | "continue" | "debugger" | "default"
        | "delete" | "do" | "else" | "export" | "extends" | "finally" | "for" | "function"
        | "if" | "import" | "in" | "instanceof" | "new" | "return" | "super" | "switch"
        | "this" | "throw" | "try" | "typeof" | "var" | "void" | "while" | "with" | "yield"
        | "let" | "static" | "enum" | "await" | "async" | "implements" | "interface"
        | "package" | "private" | "protected" | "public" | "null" | "undefined" | "NaN"
        | "Infinity" => format!("_js_{}", nama),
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

    fn kompilasi_ke_js(sumber: &str) -> Result<String, Kesalahan> {
        let token = tokenisasi(sumber)?;
        let prog = parse_program(&token)?;
        periksa_program(&prog)?;
        let ir = turunkan(&prog)?;
        ke_js(&ir)
    }

    #[test]
    fn snapshot_fungsi_dan_operator() {
        let sumber = "\
fn tambah(a: i32, b: i32) -> i32 {
    a + b
}

fn bagi_bulat(a: i32, b: i32) -> i32 {
    a / b
}

fn sama(a: str, b: str) -> bool {
    a == b
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let harapan = "\
function tambah(a, b) {
    return (a + b);
}

function bagi_bulat(a, b) {
    return Math.trunc(a / b);
}

function sama(a, b) {
    return (a === b);
}
";
        assert_eq!(js, harapan);
    }

    #[test]
    fn snapshot_kontrol_alur_dan_let() {
        let sumber = "\
fn hitung(n: i32) -> i32 {
    let mut jumlah = 0
    for i in 1..=n {
        jumlah = jumlah + i
    }
    if jumlah > 10 {
        jumlah
    } else {
        0
    }
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let harapan = "\
function hitung(n) {
    let jumlah = 0;
    for (let i = 1, _t0 = n; i <= _t0; i += 1) {
        jumlah = (jumlah + i);
    }
    let _t1;
    if ((jumlah > 10)) {
        _t1 = jumlah;
    } else {
        _t1 = 0;
    }
    return _t1;
}
";
        assert_eq!(js, harapan);
    }

    #[test]
    fn snapshot_while_dan_return_di_blok() {
        let sumber = "\
fn cari(n: i32) -> i32 {
    let mut i = 0
    while i < n {
        if i == 3 {
            return i
        }
        i = i + 1
    };
    -1
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let harapan = "\
function cari(n) {
    let i = 0;
    while ((i < n)) {
        if ((i === 3)) {
            return i;
        }
        i = (i + 1);
    }
    return (-1);
}
";
        assert_eq!(js, harapan);
    }

    #[test]
    fn snapshot_metode_dan_fungsi_terkait() {
        let sumber = "\
struct Titik { x: i32, y: i32 }
impl Titik {
    fn asal() -> Titik {
        Titik { x: 0, y: 0 }
    }
    fn jumlah(self) -> i32 {
        self.x + self.y
    }
}

fn main() -> i32 {
    let t = Titik::asal()
    t.jumlah()
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let harapan = "\
function main() {
    let t = _m_Titik_asal();
    return _m_Titik_jumlah(t);
}

function _m_Titik_asal() {
    return ({ x: 0, y: 0 });
}

function _m_Titik_jumlah(self) {
    return (self.x + self.y);
}
";
        assert_eq!(js, harapan);
    }

    #[test]
    fn jalankan_metode_dengan_node() {
        let sumber = "\
struct Penghitung { nilai: i32 }
impl Penghitung {
    fn baru(awal: i32) -> Penghitung {
        Penghitung { nilai: awal }
    }
    fn tambah(self, n: i32) -> Penghitung {
        Penghitung { nilai: self.nilai + n }
    }
    fn baca(self) -> i32 {
        self.nilai
    }
}

enum Arah { Kiri(i32), Kanan(i32) }
impl Arah {
    fn geser(self) -> i32 {
        match self {
            Arah::Kiri(n) => -n,
            Arah::Kanan(n) => n,
        }
    }
}

fn main() -> i32 {
    let p = Penghitung::baru(10).tambah(5)
    let a = Arah::Kanan(7).geser() + Arah::Kiri(2).geser()
    p.baca() + a
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let skrip = format!("{}\nconsole.log(main());", js);
        let hasil = match Command::new("node").arg("-e").arg(&skrip).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("tes jalankan_metode_dengan_node dilewati: 'node' tidak ditemukan");
                return;
            }
            Err(e) => panic!("gagal menjalankan node: {}", e),
        };
        assert!(
            hasil.status.success(),
            "node gagal: {}",
            String::from_utf8_lossy(&hasil.stderr)
        );
        let stdout = String::from_utf8_lossy(&hasil.stdout);
        // p.baca()=15, a=7+(-2)=5 -> 20
        assert_eq!(stdout.trim(), "20");
    }

    #[test]
    fn snapshot_struct_enum_match() {
        let sumber = "\
struct Titik { x: i32, y: i32 }
enum Hasil { Kosong, Nilai(i32) }

fn jumlah(t: Titik) -> i32 {
    t.x + t.y
}

fn buka(h: Hasil) -> i32 {
    match h {
        Hasil::Kosong => 0,
        Hasil::Nilai(v) => v,
    }
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let harapan = "\
function jumlah(t) {
    return (t.x + t.y);
}

function buka(h) {
    let _t0;
    const _t1 = h;
    if (_t1.tag === \"Kosong\") {
        _t0 = 0;
    } else if (_t1.tag === \"Nilai\") {
        let v = _t1.data[0];
        _t0 = v;
    }
    return _t0;
}
";
        assert_eq!(js, harapan);
    }

    #[test]
    fn jalankan_struct_enum_match_dengan_node() {
        let sumber = "\
struct Titik { x: i32, y: i32 }
enum Bentuk {
    Titik,
    Lingkaran(i32),
    Persegi(Titik, i32),
}

fn luas_kasar(b: Bentuk) -> i32 {
    match b {
        Bentuk::Titik => 0,
        Bentuk::Lingkaran(r) => r * r * 3,
        Bentuk::Persegi(t, s) => t.x + t.y + s * s,
    }
}

fn klasifikasi(n: i32) -> i32 {
    match n {
        -1 => 10,
        0 => 20,
        lain => lain + 1,
    }
}

fn main() -> i32 {
    let t = Titik { x: 2, y: 3 }
    let t2 = Titik { x: 2, y: 3 }
    let sama = if t == t2 { 1 } else { 0 }
    let a = luas_kasar(Bentuk::Lingkaran(4))
    let b = luas_kasar(Bentuk::Persegi(t, 5))
    let c = klasifikasi(-1) + klasifikasi(5)
    sama + a + b + c
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let skrip = format!("{}\nconsole.log(main());", js);
        let hasil = match Command::new("node").arg("-e").arg(&skrip).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!(
                    "tes jalankan_struct_enum_match_dengan_node dilewati: 'node' tidak ditemukan"
                );
                return;
            }
            Err(e) => panic!("gagal menjalankan node: {}", e),
        };
        assert!(
            hasil.status.success(),
            "node gagal: {}",
            String::from_utf8_lossy(&hasil.stderr)
        );
        let stdout = String::from_utf8_lossy(&hasil.stdout);
        // sama=1, a=48, b=2+3+25=30, c=10+6=16 -> 95
        assert_eq!(stdout.trim(), "95");
    }

    #[test]
    fn jalankan_dengan_node() {
        let sumber = "\
fn faktorial(n: i32) -> i32 {
    if n <= 1 {
        1
    } else {
        n * faktorial(n - 1)
    }
}

fn jumlah_rentang(a: i32, b: i32) -> i32 {
    let mut s = 0
    for i in a..b {
        s = s + i
    }
    s
}

fn bayangan(x: i32) -> i32 {
    let x = x + 1
    let x = x * 2
    x
}

fn main() -> i32 {
    let a = faktorial(5)
    let b = jumlah_rentang(1, 5)
    let c = bayangan(3)
    let d = 7 / 2
    a + b + c + d
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let skrip = format!("{}\nconsole.log(main());", js);
        let hasil = match Command::new("node").arg("-e").arg(&skrip).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("tes jalankan_dengan_node dilewati: 'node' tidak ditemukan");
                return;
            }
            Err(e) => panic!("gagal menjalankan node: {}", e),
        };
        assert!(
            hasil.status.success(),
            "node gagal: {}",
            String::from_utf8_lossy(&hasil.stderr)
        );
        let stdout = String::from_utf8_lossy(&hasil.stdout);
        // faktorial(5)=120, jumlah_rentang(1,5)=1+2+3+4=10, bayangan(3)=8, 7/2=3 -> 141
        assert_eq!(stdout.trim(), "141");
    }

    #[test]
    fn jalankan_match_bersarang_dan_return_dengan_node() {
        let sumber = "\
enum B { X, Y }
enum A { K(B), Kosong }

fn nilai_a(a: A) -> i32 {
    let hasil = match a {
        A::K(B::X) => 10,
        A::K(B::Y) => return 99,
        A::Kosong => 5,
    }
    hasil + 1
}

fn main() -> i32 {
    let x = if false { return 0 } else { 3 }
    nilai_a(A::K(B::X)) + nilai_a(A::K(B::Y)) + nilai_a(A::Kosong) + x
}";
        let js = kompilasi_ke_js(sumber).unwrap();
        let skrip = format!("{}\nconsole.log(main());", js);
        let hasil = match Command::new("node").arg("-e").arg(&skrip).output() {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!(
                    "tes jalankan_match_bersarang_dan_return_dengan_node dilewati: 'node' tidak ditemukan"
                );
                return;
            }
            Err(e) => panic!("gagal menjalankan node: {}", e),
        };
        assert!(
            hasil.status.success(),
            "node gagal: {}",
            String::from_utf8_lossy(&hasil.stderr)
        );
        let stdout = String::from_utf8_lossy(&hasil.stdout);
        // 11 + 99 + 6 + 3 = 119
        assert_eq!(stdout.trim(), "119");
    }
}
