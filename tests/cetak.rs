use lontar::kompilasi::{kompilasi, Target};
use std::process::Command;

const SUMBER: &str = "\
fn main() -> i32 {
    cetak(3 + 4)
    cetak(1 < 2)
    cetak(\"halo\")
    0
}
";

const MAIN_C: &str = "\nint main(void) { lontar_main(); return 0; }\n";

const HARAPAN: &str = "7\ntrue\nhalo\n";

/// `f64` dan `char` (format seragam: desimal terpendek bertitik; char sebagai UTF-8).
const SUMBER_F64_CHAR: &str = "\
fn main() -> i32 {
    cetak(3.0)
    cetak(0.1 + 0.2)
    cetak(2.5)
    cetak(-1.25)
    cetak(1.0 / 3.0)
    cetak(100000.0 * 3.0)
    cetak('a')
    cetak('é')
    cetak('世')
    cetak('😀')
    0
}
";

const HARAPAN_F64_CHAR: &str =
    "3.0\n0.30000000000000004\n2.5\n-1.25\n0.3333333333333333\n300000.0\na\né\n世\n😀\n";

fn jalankan(perintah: &str, args: &[&str]) -> Option<String> {
    let keluar = match Command::new(perintah).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("tes dilewati: '{}' tidak ditemukan", perintah);
            return None;
        }
        Err(e) => panic!("gagal menjalankan {}: {}", perintah, e),
    };
    assert!(keluar.status.success(), "{} gagal", perintah);
    Some(String::from_utf8_lossy(&keluar.stdout).to_string())
}

fn simpan(nama: &str, isi: &str) -> String {
    let dir = std::env::temp_dir();
    let jalur = dir.join(format!("lontar_cetak_{}_{}", std::process::id(), nama));
    std::fs::write(&jalur, isi).unwrap();
    jalur.to_string_lossy().to_string()
}

/// Kompilasi `sumber` ke `target`, jalankan dengan runtime-nya, dan cocokkan keluaran.
/// Dilewati (dengan pesan) bila runtime tidak ada. `etiket` membuat nama berkas sementara unik per
/// tes, karena tes berjalan paralel dalam satu proses.
fn uji_keluaran(etiket: &str, sumber: &str, target: Target, harapan: &str) {
    match target {
        Target::Js => {
            let kode = kompilasi(sumber, target).unwrap();
            let berkas = simpan(&format!("{}.js", etiket), &format!("{}\nmain();\n", kode));
            if let Some(keluar) = jalankan("node", &[berkas.as_str()]) {
                assert_eq!(keluar, harapan);
            }
            let _ = std::fs::remove_file(&berkas);
        }
        Target::Py => {
            let kode = kompilasi(sumber, target).unwrap();
            let berkas = simpan(&format!("{}.py", etiket), &format!("{}\nmain()\n", kode));
            if let Some(keluar) = jalankan("python3", &[berkas.as_str()]) {
                assert_eq!(keluar, harapan);
            }
            let _ = std::fs::remove_file(&berkas);
        }
        Target::C => {
            let kode = kompilasi(sumber, target).unwrap();
            let berkas = simpan(&format!("{}.c", etiket), &format!("{}{}", kode, MAIN_C));
            let biner = simpan(&format!("{}.bin", etiket), "");
            let (src, bin) = (berkas.as_str(), biner.as_str());
            let args = ["-std=c99", "-Wall", src, "-o", bin];
            if jalankan("cc", &args).is_some() {
                let keluar = jalankan(&biner, &[]).unwrap();
                assert_eq!(keluar, harapan);
            }
            let _ = std::fs::remove_file(&berkas);
            let _ = std::fs::remove_file(&biner);
        }
    }
}

#[test]
fn cetak_js() {
    uji_keluaran("cetak_js", SUMBER, Target::Js, HARAPAN);
}

#[test]
fn cetak_py() {
    uji_keluaran("cetak_py", SUMBER, Target::Py, HARAPAN);
}

#[test]
fn cetak_c() {
    uji_keluaran("cetak_c", SUMBER, Target::C, HARAPAN);
}

#[test]
fn cetak_f64_char_js() {
    uji_keluaran(
        "cetak_f64_char_js",
        SUMBER_F64_CHAR,
        Target::Js,
        HARAPAN_F64_CHAR,
    );
}

#[test]
fn cetak_f64_char_py() {
    uji_keluaran(
        "cetak_f64_char_py",
        SUMBER_F64_CHAR,
        Target::Py,
        HARAPAN_F64_CHAR,
    );
}

#[test]
fn cetak_f64_char_c() {
    uji_keluaran(
        "cetak_f64_char_c",
        SUMBER_F64_CHAR,
        Target::C,
        HARAPAN_F64_CHAR,
    );
}

#[test]
fn cetak_ditolak_untuk_tipe_tak_didukung_dan_definisi_ulang() {
    let k = kompilasi(
        "struct P { a: i32 } fn f() { cetak(P { a: 1 }) }",
        Target::Js,
    )
    .unwrap_err();
    assert!(k.pesan.contains("belum mendukung"));
    let k = kompilasi("fn cetak(x: i32) -> i32 { x }", Target::Js).unwrap_err();
    assert!(k.pesan.contains("bawaan"));
    let k = kompilasi("fn f() { cetak(1, 2) }", Target::Js).unwrap_err();
    assert!(k.pesan.contains("butuh 1 argumen"));
}
