use std::path::PathBuf;
use std::process::{Command, Output};

const SUMBER: &str = "fn tambah(a: i32, b: i32) -> i32 { a + b }";

fn tulis(nama: &str, isi: &str) -> PathBuf {
    let nama_berkas = format!("lontar_cli_{}_{}.lontar", std::process::id(), nama);
    let jalur = std::env::temp_dir().join(nama_berkas);
    std::fs::write(&jalur, isi).unwrap();
    jalur
}

fn jalankan(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lontar"))
        .args(args)
        .output()
        .expect("gagal menjalankan biner lontar")
}

#[test]
fn kompilasi_bawaan_js_dan_target_lain() {
    let jalur = tulis("sukses", SUMBER);
    let p = jalur.to_str().unwrap();
    for target in ["js", "py", "c"] {
        let o = jalankan(&[p, "--target", target]);
        assert!(o.status.success());
        assert!(String::from_utf8_lossy(&o.stdout).contains("tambah"));
    }
    let o = jalankan(&[p]);
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("function"));
    let _ = std::fs::remove_file(&jalur);
}

#[test]
fn kesalahan_sumber_keluar_kode_1() {
    let jalur = tulis("salah", "fn f() -> i32 { @ }");
    let o = jalankan(&[jalur.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("baris 1"));
    let _ = std::fs::remove_file(&jalur);
}

#[test]
fn target_tak_dikenal_keluar_kode_2() {
    let jalur = tulis("target", SUMBER);
    let o = jalankan(&[jalur.to_str().unwrap(), "--target", "go"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("tidak dikenal"));
    let _ = std::fs::remove_file(&jalur);
}

#[test]
fn berkas_tak_ada_keluar_kode_2() {
    let o = jalankan(&["tidak_ada_berkas.lontar"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("tidak dapat membaca"));
}
