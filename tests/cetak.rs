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

#[test]
fn cetak_js() {
    let kode = kompilasi(SUMBER, Target::Js).unwrap();
    let berkas = simpan("uji.js", &format!("{}\nmain();\n", kode));
    if let Some(keluar) = jalankan("node", &[berkas.as_str()]) {
        assert_eq!(keluar, HARAPAN);
    }
    let _ = std::fs::remove_file(&berkas);
}

#[test]
fn cetak_py() {
    let kode = kompilasi(SUMBER, Target::Py).unwrap();
    let berkas = simpan("uji.py", &format!("{}\nmain()\n", kode));
    if let Some(keluar) = jalankan("python3", &[berkas.as_str()]) {
        assert_eq!(keluar, HARAPAN);
    }
    let _ = std::fs::remove_file(&berkas);
}

#[test]
fn cetak_c() {
    let kode = kompilasi(SUMBER, Target::C).unwrap();
    let penuh = format!("{}{}", kode, MAIN_C);
    let berkas = simpan("uji.c", &penuh);
    let biner = simpan("uji.bin", "");
    let (src, bin) = (berkas.as_str(), biner.as_str());
    let args = ["-std=c99", "-Wall", src, "-o", bin];
    if jalankan("cc", &args).is_some() {
        let keluar = jalankan(&biner, &[]).unwrap();
        assert_eq!(keluar, HARAPAN);
    }
    let _ = std::fs::remove_file(&berkas);
    let _ = std::fs::remove_file(&biner);
}

#[test]
fn cetak_ditolak_untuk_tipe_tak_didukung_dan_definisi_ulang() {
    let k = kompilasi("fn f() { cetak(1.5) }", Target::Js).unwrap_err();
    assert!(k.pesan.contains("belum mendukung"));
    let k = kompilasi("fn cetak(x: i32) -> i32 { x }", Target::Js).unwrap_err();
    assert!(k.pesan.contains("bawaan"));
    let k = kompilasi("fn f() { cetak(1, 2) }", Target::Js).unwrap_err();
    assert!(k.pesan.contains("butuh 1 argumen"));
}
