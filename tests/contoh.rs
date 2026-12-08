//! Mengompilasi tiap berkas di `contoh/` ke js/py/c, menjalankannya, dan
//! membandingkan keluaran dengan harapan. Alat yang tidak ada (node, python3,
//! cc) dilewati seperti di `tests/cetak.rs`; CI menyediakan ketiganya.

use lontar::kompilasi::{kompilasi, Target};
use std::process::Command;

const MAIN_C: &str = "\nint main(void) { lontar_main(); return 0; }\n";

/// (nama berkas, keluaran yang diharapkan di semua backend)
const CONTOH: [(&str, &str); 12] = [
    ("halo", "halo, dunia\n42\nfalse\n"),
    ("faktorial", "1\n2\n6\n24\n120\n55\n"),
    ("bentuk", "7\n25\n12\n0\nselesai\n"),
    ("fibonacci", "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n55\ntrue\n"),
    (
        "fizzbuzz",
        "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n",
    ),
    (
        "prima",
        "2\n3\n5\n7\n11\n13\n17\n19\n23\n29\njumlah prima:\n10\n",
    ),
    ("fpb", "6\n1\n12\n42\n"),
    ("kolatz", "8\n16\n111\n"),
    ("akar", "0\n3\n4\n31\n1024\n243\n"),
    (
        "kalkulator",
        "5\n-7\n42\n5\ngalat: dibagi nol\ngalat total:\n1\n",
    ),
    (
        "lampu",
        "merah\n30\nhijau\n25\nkuning\n5\nmerah\n30\nhijau\n25\nkuning\n5\ntotal detik:\n120\n",
    ),
    (
        "segitiga",
        "naik 1..5:\n1\n2\n3\n4\n5\nbilangan segitiga:\n1\n3\n6\n10\n15\n21\n",
    ),
];

fn baca(nama: &str) -> String {
    let jalur = format!("{}/contoh/{}.lontar", env!("CARGO_MANIFEST_DIR"), nama);
    std::fs::read_to_string(&jalur).unwrap_or_else(|e| panic!("gagal membaca {}: {}", jalur, e))
}

fn jalankan(perintah: &str, args: &[&str]) -> Option<String> {
    let keluar = match Command::new(perintah).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("tes dilewati: '{}' tidak ditemukan", perintah);
            return None;
        }
        Err(e) => panic!("gagal menjalankan {}: {}", perintah, e),
    };
    assert!(
        keluar.status.success(),
        "{} gagal: {}",
        perintah,
        String::from_utf8_lossy(&keluar.stderr)
    );
    Some(String::from_utf8_lossy(&keluar.stdout).to_string())
}

fn simpan(nama: &str, ekstensi: &str, isi: &str) -> String {
    let berkas = format!("lontar_contoh_{}_{}.{}", std::process::id(), nama, ekstensi);
    let jalur = std::env::temp_dir().join(berkas);
    std::fs::write(&jalur, isi).unwrap();
    jalur.to_string_lossy().to_string()
}

fn uji_js(nama: &str, harapan: &str) {
    let kode = kompilasi(&baca(nama), Target::Js).unwrap();
    let berkas = simpan(nama, "js", &format!("{}\nmain();\n", kode));
    if let Some(keluar) = jalankan("node", &[berkas.as_str()]) {
        assert_eq!(keluar, harapan, "keluaran js untuk {}", nama);
    }
    let _ = std::fs::remove_file(&berkas);
}

fn uji_py(nama: &str, harapan: &str) {
    let kode = kompilasi(&baca(nama), Target::Py).unwrap();
    let berkas = simpan(nama, "py", &format!("{}\nmain()\n", kode));
    if let Some(keluar) = jalankan("python3", &[berkas.as_str()]) {
        assert_eq!(keluar, harapan, "keluaran py untuk {}", nama);
    }
    let _ = std::fs::remove_file(&berkas);
}

fn uji_c(nama: &str, harapan: &str) {
    let kode = kompilasi(&baca(nama), Target::C).unwrap();
    let berkas = simpan(nama, "c", &format!("{}{}", kode, MAIN_C));
    let biner = simpan(nama, "bin", "");
    let args = ["-std=c99", "-Wall", berkas.as_str(), "-o", biner.as_str()];
    if jalankan("cc", &args).is_some() {
        let keluar = jalankan(&biner, &[]).unwrap();
        assert_eq!(keluar, harapan, "keluaran c untuk {}", nama);
    }
    let _ = std::fs::remove_file(&berkas);
    let _ = std::fs::remove_file(&biner);
}

#[test]
fn contoh_js() {
    for (nama, harapan) in CONTOH {
        uji_js(nama, harapan);
    }
}

#[test]
fn contoh_py() {
    for (nama, harapan) in CONTOH {
        uji_py(nama, harapan);
    }
}

#[test]
fn contoh_c() {
    for (nama, harapan) in CONTOH {
        uji_c(nama, harapan);
    }
}
