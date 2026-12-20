//! Backend C (M7 langkah 2): menurunkan `ProgramIr` menjadi kode C99.
//! Mendukung ekspresi dasar, fungsi tingkat atas, `let`, blok, `if`/`else`, `while`,
//! `for` pada rentang, penugasan, `return`, panggilan fungsi, `struct`, `enum` (tagged union),
//! `match`, serta `impl` (metode berpenerima `self` dan fungsi terkait).

use crate::ir::{
    ir_berakhir_return, EnumIr, FungsiIr, Ir, JenisIr, PernyataanIr, PolaIr, ProgramIr, StrukturIr,
};
use crate::kesalahan::Kesalahan;
use crate::parser::Op;
use crate::tipe::Tipe;
use std::collections::{HashMap, HashSet};

fn galat(pesan: impl Into<String>) -> Kesalahan {
    Kesalahan::baru(pesan, 0, 0)
}

/// Baris tipe `()`; helper `cetak` disisipkan tepat setelahnya (lihat `ke_c`).
const SEMAT_UNIT: &str = "typedef struct { char _u; } LontarUnit;";

/// Mencetak `Float` sebagai desimal terpendek yang kembali ke nilai sama, selalu bertitik
/// (`3.0`, `0.1`); sama dengan `String` JS dan `repr` Python pada 1e-4 <= |x| < 1e16.
const HELPER_CETAK_F64: &str = r#"static void _lontar_cetak_f64(double x) {
    char buf[400];
    int p;
    for (p = 0; p <= 20; p++) {
        double y;
        snprintf(buf, sizeof buf, "%.*f", p, x);
        if (sscanf(buf, "%lf", &y) != 1 || y == x) break;
    }
    if (strchr(buf, '.') == NULL) strcat(buf, ".0");
    printf("%s\n", buf);
}
"#;

/// Mencetak `char` (poin kode Unicode) sebagai UTF-8 plus baris baru; `fwrite` agar `'\0'` ikut tercetak.
const HELPER_CETAK_CHAR: &str = r#"static void _lontar_cetak_char(uint32_t c) {
    char b[4];
    size_t n = 0;
    if (c < 0x80) {
        b[n++] = (char)c;
    } else if (c < 0x800) {
        b[n++] = (char)(0xC0 | (c >> 6));
        b[n++] = (char)(0x80 | (c & 0x3F));
    } else if (c < 0x10000) {
        b[n++] = (char)(0xE0 | (c >> 12));
        b[n++] = (char)(0x80 | ((c >> 6) & 0x3F));
        b[n++] = (char)(0x80 | (c & 0x3F));
    } else {
        b[n++] = (char)(0xF0 | (c >> 18));
        b[n++] = (char)(0x80 | ((c >> 12) & 0x3F));
        b[n++] = (char)(0x80 | ((c >> 6) & 0x3F));
        b[n++] = (char)(0x80 | (c & 0x3F));
    }
    fwrite(b, 1, n, stdout);
    putchar('\n');
}
"#;

/// Menghasilkan kode C99 dari `ProgramIr`.
pub fn ke_c(program: &ProgramIr) -> Result<String, Kesalahan> {
    let mut gen = Generator::baru(program);
    gen.tulis_baris("#include <stdbool.h>");
    gen.tulis_baris("#include <stdint.h>");
    gen.tulis_baris("#include <stdio.h>");
    gen.tulis_baris("#include <string.h>");
    gen.tulis_baris("");
    gen.tulis_baris(SEMAT_UNIT);
    gen.tulis_baris("");

    for s in &program.struktur {
        gen.tulis_baris(&format!("typedef struct {} {};", s.nama, s.nama));
    }
    for e in &program.enumerasi {
        gen.tulis_baris(&format!("typedef struct {} {};", e.nama, e.nama));
    }
    if !program.struktur.is_empty() || !program.enumerasi.is_empty() {
        gen.tulis_baris("");
    }

    gen.tulis_definisi_tipe(program);
    gen.tulis_helper_sama(program);

    for f in &program.fungsi {
        gen.tulis_baris(&format!(
            "{};",
            gen.prototipe_fungsi(f, &nama_fungsi_c(&f.nama))
        ));
    }
    for m in &program.metode {
        gen.tulis_baris(&format!(
            "{};",
            gen.prototipe_fungsi(&m.fungsi, &nama_metode_c(&m.tipe, &m.fungsi.nama))
        ));
    }
    if !program.fungsi.is_empty() || !program.metode.is_empty() {
        gen.tulis_baris("");
    }

    let mut sudah = false;
    for f in &program.fungsi {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(f, nama_fungsi_c(&f.nama))?;
        sudah = true;
    }
    for m in &program.metode {
        if sudah {
            gen.tulis_baris("");
        }
        gen.turunkan_fungsi(&m.fungsi, nama_metode_c(&m.tipe, &m.fungsi.nama))?;
        sudah = true;
    }

    // Helper `cetak` baru diketahui terpakai setelah badan fungsi dihasilkan, jadi disisipkan belakangan.
    let mut helper = String::new();
    if gen.pakai_cetak_f64 {
        helper.push_str(HELPER_CETAK_F64);
        helper.push('\n');
    }
    if gen.pakai_cetak_char {
        helper.push_str(HELPER_CETAK_CHAR);
        helper.push('\n');
    }
    if helper.is_empty() {
        return Ok(gen.keluaran);
    }
    let titik = format!("{}\n\n", SEMAT_UNIT);
    let pos = gen
        .keluaran
        .find(&titik)
        .map(|i| i + titik.len())
        .ok_or_else(|| galat("penanda tipe () tidak ditemukan untuk helper cetak"))?;
    let mut hasil = gen.keluaran;
    hasil.insert_str(pos, &helper);
    Ok(hasil)
}

struct Generator {
    keluaran: String,
    pakai_cetak_f64: bool,
    pakai_cetak_char: bool,
    indent: usize,
    hitung_sementara: usize,
    lingkup: Vec<HashMap<String, String>>,
    enums: HashMap<String, Vec<(String, Vec<Tipe>)>>,
}

impl Generator {
    fn baru(program: &ProgramIr) -> Self {
        let mut enums = HashMap::new();
        for e in &program.enumerasi {
            enums.insert(e.nama.clone(), e.varian.clone());
        }
        Generator {
            keluaran: String::new(),
            pakai_cetak_f64: false,
            pakai_cetak_char: false,
            indent: 0,
            hitung_sementara: 0,
            lingkup: Vec::new(),
            enums,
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
        let aman = nama_aman_c(nama);
        let sudah_ada = self
            .lingkup
            .last()
            .map(|m| m.contains_key(nama))
            .unwrap_or(false);
        let c_nama = if sudah_ada {
            let id = self.hitung_sementara;
            self.hitung_sementara += 1;
            format!("{}_{}", aman, id)
        } else {
            aman
        };
        if let Some(m) = self.lingkup.last_mut() {
            m.insert(nama.to_string(), c_nama.clone());
        }
        c_nama
    }

    fn cari_nama(&self, nama: &str) -> String {
        for m in self.lingkup.iter().rev() {
            if let Some(c) = m.get(nama) {
                return c.clone();
            }
        }
        nama_aman_c(nama)
    }

    fn tulis_definisi_tipe(&mut self, program: &ProgramIr) {
        enum Item<'a> {
            S(&'a StrukturIr),
            E(&'a EnumIr),
        }
        let mut sisa: Vec<(&str, Item)> = Vec::new();
        for s in &program.struktur {
            sisa.push((&s.nama, Item::S(s)));
        }
        for e in &program.enumerasi {
            sisa.push((&e.nama, Item::E(e)));
        }
        let mut selesai: HashSet<String> = HashSet::new();
        while !sisa.is_empty() {
            let mut idx = None;
            for (i, (_, item)) in sisa.iter().enumerate() {
                let siap = match item {
                    Item::S(s) => s.medan.iter().all(|(_, t)| !butuh_definisi(t, &selesai)),
                    Item::E(e) => e
                        .varian
                        .iter()
                        .all(|(_, ts)| ts.iter().all(|t| !butuh_definisi(t, &selesai))),
                };
                if siap {
                    idx = Some(i);
                    break;
                }
            }
            let pos = idx.unwrap_or(0);
            let (nama, item) = sisa.remove(pos);
            match item {
                Item::S(s) => self.tulis_struct(s),
                Item::E(e) => self.tulis_enum(e),
            }
            selesai.insert(nama.to_string());
        }
    }

    fn tulis_struct(&mut self, s: &StrukturIr) {
        self.tulis_baris(&format!("struct {} {{", s.nama));
        self.indent += 1;
        if s.medan.is_empty() {
            self.tulis_baris("char _kosong;");
        } else {
            for (m, t) in &s.medan {
                self.tulis_baris(&format!("{} {};", tipe_c_nilai(t), m));
            }
        }
        self.indent -= 1;
        self.tulis_baris("};");
        self.tulis_baris("");
    }

    fn tulis_enum(&mut self, e: &EnumIr) {
        self.tulis_baris("typedef enum {");
        self.indent += 1;
        for (i, (v, _)) in e.varian.iter().enumerate() {
            let koma = if i + 1 < e.varian.len() { "," } else { "" };
            self.tulis_baris(&format!("{}_Tag_{}{}", e.nama, v, koma));
        }
        self.indent -= 1;
        self.tulis_baris(&format!("}} {}_Tag;", e.nama));
        self.tulis_baris("");

        self.tulis_baris(&format!("struct {} {{", e.nama));
        self.indent += 1;
        self.tulis_baris(&format!("{}_Tag tag;", e.nama));
        let ada_data = e.varian.iter().any(|(_, ts)| !ts.is_empty());
        if ada_data {
            self.tulis_baris("union {");
            self.indent += 1;
            for (v, ts) in &e.varian {
                if !ts.is_empty() {
                    let fields: Vec<String> = ts
                        .iter()
                        .enumerate()
                        .map(|(i, t)| format!("{} f{};", tipe_c_nilai(t), i))
                        .collect();
                    self.tulis_baris(&format!("struct {{ {} }} {};", fields.join(" "), v));
                }
            }
            self.indent -= 1;
            self.tulis_baris("} data;");
        }
        self.indent -= 1;
        self.tulis_baris("};");
        self.tulis_baris("");
    }

    fn tulis_helper_sama(&mut self, program: &ProgramIr) {
        for s in &program.struktur {
            self.tulis_baris(&format!(
                "static bool _lontar_eq_{}({} a, {} b);",
                s.nama, s.nama, s.nama
            ));
        }
        for e in &program.enumerasi {
            self.tulis_baris(&format!(
                "static bool _lontar_eq_{}({} a, {} b);",
                e.nama, e.nama, e.nama
            ));
        }
        if !program.struktur.is_empty() || !program.enumerasi.is_empty() {
            self.tulis_baris("");
        }
        for s in &program.struktur {
            self.tulis_baris(&format!(
                "static bool _lontar_eq_{}({} a, {} b) {{",
                s.nama, s.nama, s.nama
            ));
            self.indent += 1;
            for (m, t) in &s.medan {
                let cmp = ekspresi_sama_c(t, &format!("a.{}", m), &format!("b.{}", m));
                self.tulis_baris(&format!("if (!({})) return false;", cmp));
            }
            self.tulis_baris("return true;");
            self.indent -= 1;
            self.tulis_baris("}");
            self.tulis_baris("");
        }
        for e in &program.enumerasi {
            self.tulis_baris(&format!(
                "static bool _lontar_eq_{}({} a, {} b) {{",
                e.nama, e.nama, e.nama
            ));
            self.indent += 1;
            self.tulis_baris("if (a.tag != b.tag) return false;");
            self.tulis_baris("switch (a.tag) {");
            self.indent += 1;
            for (v, ts) in &e.varian {
                if !ts.is_empty() {
                    self.tulis_baris(&format!("case {}_Tag_{}:", e.nama, v));
                    self.indent += 1;
                    for (i, t) in ts.iter().enumerate() {
                        let cmp = ekspresi_sama_c(
                            t,
                            &format!("a.data.{}.f{}", v, i),
                            &format!("b.data.{}.f{}", v, i),
                        );
                        self.tulis_baris(&format!("if (!({})) return false;", cmp));
                    }
                    self.tulis_baris("break;");
                    self.indent -= 1;
                }
            }
            self.tulis_baris("default: break;");
            self.indent -= 1;
            self.tulis_baris("}");
            self.tulis_baris("return true;");
            self.indent -= 1;
            self.tulis_baris("}");
            self.tulis_baris("");
        }
    }

    fn prototipe_fungsi(&self, f: &FungsiIr, nama_c: &str) -> String {
        let ret = tipe_c_balik(&f.balik);
        let params: Vec<String> = if f.param.is_empty() {
            vec!["void".to_string()]
        } else {
            f.param
                .iter()
                .map(|(p, t)| format!("{} {}", tipe_c_nilai(t), nama_aman_c(p)))
                .collect()
        };
        format!("{} {}({})", ret, nama_c, params.join(", "))
    }

    fn turunkan_fungsi(&mut self, f: &FungsiIr, nama_c: String) -> Result<(), Kesalahan> {
        self.buka_lingkup();
        for (p, _) in &f.param {
            self.daftar_nama(p);
        }
        self.tulis_baris(&format!("{} {{", self.prototipe_fungsi(f, &nama_c)));
        self.indent += 1;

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
                let c_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!(
                    "{} {} = {};",
                    tipe_c_nilai(&nilai.tipe),
                    c_nama,
                    v
                ));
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
                let c_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {};", c_nama, v));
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
            self.turunkan_rantai_else(Some(l), sasaran)?;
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
        self.tulis_baris(&format!("int64_t {} = {};", akhir_var, v_akhir));
        self.buka_lingkup();
        let c_nama = self.daftar_nama(nama);
        let cmp = if termasuk { "<=" } else { "<" };
        self.tulis_baris(&format!(
            "for (int64_t {} = {}; {} {} {}; {} += 1) {{",
            c_nama, v_awal, c_nama, cmp, akhir_var, c_nama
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
            JenisIr::Int(n) => Ok(format!("((int64_t){})", n)),
            JenisIr::Float(x) => Ok(format_float(*x)),
            JenisIr::Bool(b) => Ok(if *b { "true" } else { "false" }.to_string()),
            JenisIr::Str(s) => Ok(escape_c_str(s)),
            JenisIr::Char(c) => Ok(format!("((uint32_t){})", *c as u32)),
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
                    self.tulis_baris(&format!("bool {} = {};", tmp, k));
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
                if matches!(op, Op::Sama | Op::BedaDari) {
                    let sama = ekspresi_sama_c(&kiri.tipe, &k, &ka);
                    if *op == Op::Sama {
                        Ok(format!("({})", sama))
                    } else {
                        Ok(format!("(!({}))", sama))
                    }
                } else {
                    Ok(format!("({} {} {})", k, op_c(*op), ka))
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
                    Ok("((LontarUnit){0})".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("{} {};", tipe_c_nilai(&ir.tipe), tmp));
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
                    Ok("((LontarUnit){0})".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("{} {};", tipe_c_nilai(&ir.tipe), tmp));
                    self.turunkan_jika(syarat, maka, lainnya.as_deref(), Some(&tmp))?;
                    Ok(tmp)
                }
            }
            JenisIr::Selama { syarat, badan } => {
                self.turunkan_selama(syarat, badan)?;
                Ok("((LontarUnit){0})".to_string())
            }
            JenisIr::Untuk {
                nama,
                awal,
                akhir,
                termasuk,
                badan,
            } => {
                self.turunkan_untuk(nama, awal, akhir, *termasuk, badan)?;
                Ok("((LontarUnit){0})".to_string())
            }
            JenisIr::Tugas { nama, nilai } => {
                let v = self.turunkan_ekspr(nilai)?;
                let c_nama = self.cari_nama(nama);
                self.tulis_baris(&format!("{} = {};", c_nama, v));
                Ok("((LontarUnit){0})".to_string())
            }
            JenisIr::Balik(opt) => {
                self.turunkan_balik(opt.as_deref())?;
                Ok("((LontarUnit){0})".to_string())
            }
            JenisIr::Panggil { fungsi, arg } => {
                let mut args = Vec::with_capacity(arg.len());
                for a in arg {
                    args.push(self.turunkan_ekspr(a)?);
                }
                if fungsi == "cetak" {
                    let a0 = &args[0];
                    let cetak = match arg[0].tipe {
                        Tipe::Float => {
                            self.pakai_cetak_f64 = true;
                            format!("_lontar_cetak_f64({})", a0)
                        }
                        Tipe::Char => {
                            self.pakai_cetak_char = true;
                            format!("_lontar_cetak_char({})", a0)
                        }
                        Tipe::Bool => format!(r#"printf("%s\n", ({}) ? "true" : "false")"#, a0),
                        Tipe::Str => format!(r#"printf("%s\n", {})"#, a0),
                        _ => format!(r#"printf("%lld\n", (long long)({}))"#, a0),
                    };
                    return Ok(format!("((void){}, ((LontarUnit){{0}}))", cetak));
                }
                Ok(format!("{}({})", nama_fungsi_c(fungsi), args.join(", ")))
            }
            JenisIr::LiteralStruct { nama, medan } => {
                let mut pasangan = Vec::with_capacity(medan.len());
                for (k, v) in medan {
                    let vc = self.turunkan_ekspr(v)?;
                    pasangan.push(format!(".{} = {}", k, vc));
                }
                Ok(format!("(({}){{ {} }})", nama, pasangan.join(", ")))
            }
            JenisIr::Medan { objek, nama } => {
                let obj = self.turunkan_ekspr(objek)?;
                Ok(format!("({}).{}", obj, nama))
            }
            JenisIr::Varian {
                enumerasi,
                varian,
                arg,
            } => {
                if arg.is_empty() {
                    Ok(format!(
                        "(({}){{ .tag = {}_Tag_{} }})",
                        enumerasi, enumerasi, varian
                    ))
                } else {
                    let mut fields = Vec::with_capacity(arg.len());
                    for (i, a) in arg.iter().enumerate() {
                        let ac = self.turunkan_ekspr(a)?;
                        fields.push(format!(".f{} = {}", i, ac));
                    }
                    Ok(format!(
                        "(({}){{ .tag = {}_Tag_{}, .data = {{ .{} = {{ {} }} }} }})",
                        enumerasi,
                        enumerasi,
                        varian,
                        varian,
                        fields.join(", ")
                    ))
                }
            }
            JenisIr::Cocok { nilai, lengan } => {
                if ir.tipe == Tipe::Unit {
                    self.turunkan_cocok(nilai, lengan, None)?;
                    Ok("((LontarUnit){0})".to_string())
                } else {
                    let tmp = self.sementara();
                    self.tulis_baris(&format!("{} {};", tipe_c_nilai(&ir.tipe), tmp));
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
                    nama_metode_c(tipe, metode),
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
        self.tulis_baris(&format!(
            "{} {} = {};",
            tipe_c_nilai(&nilai.tipe),
            target,
            v_nilai
        ));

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
            self.pola_ikat(pola, &nilai.tipe, &target);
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

    fn pola_ikat(&mut self, pola: &PolaIr, tipe: &Tipe, target: &str) {
        match pola {
            PolaIr::Ikat(nama) => {
                let c_nama = self.daftar_nama(nama);
                self.tulis_baris(&format!("{} {} = {};", tipe_c_nilai(tipe), c_nama, target));
            }
            PolaIr::Varian {
                enumerasi,
                varian,
                sub,
            } => {
                let data_types = self
                    .enums
                    .get(enumerasi)
                    .and_then(|vs| vs.iter().find(|(v, _)| v == varian))
                    .map(|(_, ts)| ts.clone())
                    .unwrap_or_default();
                for (i, (sp, st)) in sub.iter().zip(data_types.iter()).enumerate() {
                    self.pola_ikat(sp, st, &format!("{}.data.{}.f{}", target, varian, i));
                }
            }
            PolaIr::Literal(_) | PolaIr::Bebas => {}
        }
    }
}

fn butuh_definisi(t: &Tipe, selesai: &HashSet<String>) -> bool {
    match t {
        Tipe::Nama(n) => !selesai.contains(n),
        _ => false,
    }
}

fn tipe_c_nilai(t: &Tipe) -> String {
    match t {
        Tipe::Int => "int64_t".to_string(),
        Tipe::Float => "double".to_string(),
        Tipe::Bool => "bool".to_string(),
        Tipe::Str => "const char*".to_string(),
        Tipe::Char => "uint32_t".to_string(),
        Tipe::Unit => "LontarUnit".to_string(),
        Tipe::Nama(n) => n.clone(),
    }
}

fn tipe_c_balik(t: &Tipe) -> String {
    match t {
        Tipe::Unit => "void".to_string(),
        _ => tipe_c_nilai(t),
    }
}

fn ekspresi_sama_c(t: &Tipe, a: &str, b: &str) -> String {
    match t {
        Tipe::Str => format!("strcmp({}, {}) == 0", a, b),
        Tipe::Nama(n) => format!("_lontar_eq_{}({}, {})", n, a, b),
        Tipe::Unit => "true".to_string(),
        _ => format!("{} == {}", a, b),
    }
}

fn pola_kondisi(pola: &PolaIr, target: &str) -> Result<Option<String>, Kesalahan> {
    match pola {
        PolaIr::Literal(lit) => match &lit.jenis {
            JenisIr::Str(s) => Ok(Some(format!(
                "strcmp({}, {}) == 0",
                target,
                escape_c_str(s)
            ))),
            JenisIr::Char(c) => Ok(Some(format!("{} == ((uint32_t){})", target, *c as u32))),
            JenisIr::Int(n) => Ok(Some(format!("{} == ((int64_t){})", target, n))),
            JenisIr::Negasi(x) => {
                if let JenisIr::Int(n) = x.jenis {
                    Ok(Some(format!("{} == ((int64_t)(-{}))", target, n)))
                } else {
                    Err(galat("pola literal tidak valid di backend C"))
                }
            }
            JenisIr::Bool(b) => Ok(Some(format!(
                "{} == {}",
                target,
                if *b { "true" } else { "false" }
            ))),
            _ => Err(galat("pola literal tidak valid di backend C")),
        },
        PolaIr::Bebas | PolaIr::Ikat(_) => Ok(None),
        PolaIr::Varian {
            enumerasi,
            varian,
            sub,
        } => {
            let mut bagian = vec![format!("{}.tag == {}_Tag_{}", target, enumerasi, varian)];
            for (i, sp) in sub.iter().enumerate() {
                if let Some(c) = pola_kondisi(sp, &format!("{}.data.{}.f{}", target, varian, i))? {
                    bagian.push(c);
                }
            }
            Ok(Some(bagian.join(" && ")))
        }
    }
}

fn op_c(op: Op) -> &'static str {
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
        "(0.0 / 0.0)".to_string()
    } else if x.is_infinite() {
        if x.is_sign_negative() {
            "(-1.0 / 0.0)".to_string()
        } else {
            "(1.0 / 0.0)".to_string()
        }
    } else if x.fract() == 0.0 {
        format!("{:.1}", x)
    } else {
        x.to_string()
    }
}

fn escape_c_str(s: &str) -> String {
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

fn nama_fungsi_c(nama: &str) -> String {
    if nama == "main" {
        "lontar_main".to_string()
    } else {
        nama_aman_c(nama)
    }
}

fn nama_metode_c(tipe: &str, metode: &str) -> String {
    format!("_m_{}_{}", tipe, metode)
}

fn nama_aman_c(nama: &str) -> String {
    match nama {
        "auto" | "break" | "case" | "char" | "const" | "continue" | "default" | "do" | "double"
        | "else" | "enum" | "extern" | "float" | "for" | "goto" | "if" | "inline" | "int"
        | "long" | "register" | "restrict" | "return" | "short" | "signed" | "sizeof"
        | "static" | "struct" | "switch" | "typedef" | "union" | "unsigned" | "void"
        | "volatile" | "while" | "_Bool" | "_Complex" | "_Imaginary" | "bool" | "true"
        | "false" | "NULL" | "main" => format!("_c_{}", nama),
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

    fn kompilasi_ke_c(sumber: &str) -> Result<String, Kesalahan> {
        let token = tokenisasi(sumber)?;
        let prog = parse_program(&token)?;
        periksa_program(&prog)?;
        let ir = turunkan(&prog)?;
        ke_c(&ir)
    }

    #[test]
    fn snapshot_fungsi_sederhana() {
        let sumber = "\
fn tambah(a: i32, b: i32) -> i32 {
    a + b
}";
        let c = kompilasi_ke_c(sumber).unwrap();
        assert!(c.contains("int64_t tambah(int64_t a, int64_t b);"));
        assert!(c.contains("return (a + b);"));
    }

    #[test]
    fn kompilasi_dan_jalankan_dengan_cc() {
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
    let mut s = 0
    for i in 1..=4 {
        s = s + i
    }
    faktorial(5) + t.jumlah() + sama + nilai_a(A::K(B::Y)) + bagi + s
}";
        let c = kompilasi_ke_c(sumber).unwrap();
        let dir = std::env::temp_dir();
        let src_path = dir.join("lontar_uji_c.c");
        let bin_path = dir.join("lontar_uji_c.bin");
        let penuh = format!(
            "{}\nint main(void) {{ printf(\"%lld\\n\", (long long)lontar_main()); return 0; }}\n",
            c
        );
        std::fs::write(&src_path, penuh).unwrap();

        let cc = match Command::new("cc")
            .arg("-std=c99")
            .arg("-Wall")
            .arg(&src_path)
            .arg("-o")
            .arg(&bin_path)
            .output()
        {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("tes kompilasi_dan_jalankan_dengan_cc dilewati: 'cc' tidak ditemukan");
                let _ = std::fs::remove_file(&src_path);
                return;
            }
            Err(e) => panic!("gagal menjalankan cc: {}", e),
        };
        assert!(
            cc.status.success(),
            "cc gagal: {}",
            String::from_utf8_lossy(&cc.stderr)
        );
        let run = Command::new(&bin_path).output().unwrap();
        let _ = std::fs::remove_file(&src_path);
        let _ = std::fs::remove_file(&bin_path);
        assert!(run.status.success());
        let stdout = String::from_utf8_lossy(&run.stdout);
        // 120 + 7 + 1 + 20 + (-3) + 10 = 155
        assert_eq!(stdout.trim(), "155");
    }
}
