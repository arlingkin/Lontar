//! Alur kompilasi lengkap: sumber -> lexer -> parser -> pemeriksa -> IR -> backend.

use crate::c::ke_c;
use crate::ir::turunkan;
use crate::js::ke_js;
use crate::kesalahan::Kesalahan;
use crate::lexer::tokenisasi;
use crate::parser::parse_program;
use crate::pemeriksa::periksa_program;
use crate::py::ke_py;

/// Bahasa tujuan kompilasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Js,
    Py,
    C,
}

impl Target {
    /// Mengubah nama (`js`, `py`, `c`) menjadi `Target`; `None` bila tak dikenal.
    pub fn dari_nama(nama: &str) -> Option<Target> {
        match nama {
            "js" => Some(Target::Js),
            "py" => Some(Target::Py),
            "c" => Some(Target::C),
            _ => None,
        }
    }
}

/// Mengompilasi sumber Lontar menjadi kode `target`; kesalahan pertama dikembalikan.
pub fn kompilasi(sumber: &str, target: Target) -> Result<String, Kesalahan> {
    let token = tokenisasi(sumber)?;
    let program = parse_program(&token)?;
    periksa_program(&program)?;
    let ir = turunkan(&program)?;
    match target {
        Target::Js => ke_js(&ir),
        Target::Py => ke_py(&ir),
        Target::C => ke_c(&ir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMBER: &str = "fn tambah(a: i32, b: i32) -> i32 { a + b }";

    #[test]
    fn dari_nama_mengenal_tiga_target() {
        assert_eq!(Target::dari_nama("js"), Some(Target::Js));
        assert_eq!(Target::dari_nama("py"), Some(Target::Py));
        assert_eq!(Target::dari_nama("c"), Some(Target::C));
        assert_eq!(Target::dari_nama("go"), None);
    }

    #[test]
    fn kompilasi_tiap_target_memuat_nama_fungsi() {
        for target in [Target::Js, Target::Py, Target::C] {
            let keluaran = kompilasi(SUMBER, target).unwrap();
            assert!(keluaran.contains("tambah"));
        }
    }

    #[test]
    fn kesalahan_lexer_berposisi() {
        let k = kompilasi("fn f() -> i32 { @ }", Target::Js).unwrap_err();
        assert_eq!(k.baris, 1);
    }

    #[test]
    fn kesalahan_tipe_berposisi() {
        let k = kompilasi("fn f() -> i32 { true }", Target::Py).unwrap_err();
        assert_eq!(k.baris, 1);
    }
}
