<p align="center">
  <img src="icon.png" alt="Ikon Lontar: roda gigi lime dengan koin berisi kurung kurawal" width="160">
</p>

<h1 align="center">Lontar</h1>

Lontar adalah bahasa pemrograman buatan sendiri: sintaks mirip Rust, tetapi lebih ringan (tanpa borrow checker dan lifetime), dengan pesan kesalahan berbahasa Indonesia lengkap dengan nomor baris dan kolom. Kompilernya ditulis dalam Rust tanpa dependensi eksternal.

 <h1 align="center">Status</h1>

Lontar masih tahap awal. Yang sudah jalan: **lexer** dan **parser** (sampai ekspresi, `let`, blok, `fn`, panggilan fungsi, `if`/`else`, `while`, `for`, `return`, penugasan, literal string/char, akses `a.b`, literal struct `P { a: 1 }`, `match` dengan pola, jalur `E::A`, serta deklarasi `struct`, `enum` (varian boleh berdata), `impl`). Pemeriksa tipe sudah berjalan (aturan tipe operator, posisi baris:kolom pada seluruh AST, dan pemeriksaan ekspresi: literal, nama, operator, blok, `let`, `if`/`else`, `while`, `for`, rentang, penugasan, panggilan, `return`, `periksa_program` untuk fungsi tingkat atas, serta deklarasi `struct`/`enum`/`impl` dengan tipe pengguna sebagai nama tipe); nilai `struct` sudah bisa dibuat (literal struct) dan dibaca (akses medan); `match`, enum berdata, metode (`a.f(x)` dengan penerima `self`), dan fungsi terkait (`P::f(x)`) sudah diperiksa; IR baru mulai ada (`src/ir.rs`: literal, nama, operator, blok dengan `let`, `if`/`else`, `while`, `for`, penugasan, `return`, fungsi, panggilan, `struct`, `enum`, `match`, `impl` (metode dan fungsi terkait), dan `turunkan(&Program)`); backend JavaScript, Python, dan C sudah ada, dan CLI `lontar berkas.lontar [--target js|py|c]` mengompilasi program ke stdout. Fungsi bawaan `cetak(x)` (`i32`, `bool`, `str`) tersedia, dan tiga program contoh ada di [contoh/](contoh/). `cargo run` tanpa argumen mencetak versi.

Panduan penggunaan lengkap (untuk apa, pemasangan dengan rustup beserta diagram, cara kompilasi dan menjalankan, tur bahasa, batasan) ada di [USE.md](USE.md). Detail kemajuan ada di [ROADMAP.md](ROADMAP.md), rancangan bahasa di [SPEC.md](SPEC.md).


 <h1 align="center">Contoh sintaks yang sudah bisa diurai</h1>

```rust
fn tambah(a: i32, b: i32) -> i32 {
    a + b
}

fn main() {
    let x: i32 = tambah(2, 3) * 4
    let ok = x > 10 && !false
    x
}
```

Titik koma opsional; ekspresi terakhir blok (tanpa `;`) menjadi nilai blok.

## Cara menggunakan

Panduan lengkap: [USE.md](USE.md).

Prasyarat: Rust (diuji di 1.75.0 dan stable).

| Perintah | Fungsi |
|---|---|
| `cargo build` | Membangun kompiler |
| `cargo run` | Mencetak `Lontar v0.2.0` |
| `cargo run -- berkas.lontar --target py` | Mengompilasi `berkas.lontar` ke `js` (bawaan), `py`, atau `c` di stdout; kesalahan ke stderr (kode keluar 1; argumen salah atau berkas tak terbaca: 2) |
| `cargo test` | Menjalankan seluruh tes |
| `cargo fmt --check` | Memeriksa format (juga diperiksa CI) |
| `cargo build --release --lib --target wasm32-unknown-unknown` lalu `playground/rakit.sh` | Membangun playground ke `_site/` (butuh `rustup target add wasm32-unknown-unknown`); sajikan dengan server statis apa pun, mis. `python3 -m http.server -d _site` |

Saat ini Lontar dipakai sebagai pustaka Rust. Tambahkan di `Cargo.toml` proyekmu:

```toml
[dependencies]
lontar = { git = "https://github.com/arlingkin/Lontar" }
```

Lalu:

```rust
use lontar::{lexer::tokenisasi, parser::parse_program};

fn main() {
    let sumber = "fn f(a: i32) -> i32 { a + 1 }";
    let token = tokenisasi(sumber).expect("lexer gagal");
    match parse_program(&token) {
        Ok(program) => println!("{} fungsi", program.fungsi.len()),
        Err(e) => eprintln!("{}", e),
    }
}
```

Contoh pesan kesalahan untuk `fn f( {`:

```
kesalahan di baris 1, kolom 7: diharapkan nama parameter, ditemukan '{'
```


 <h1 align="center">Daftar kode</h1>

| Berkas | Isi utama | Penjelasan |
|---|---|---|
| `src/lib.rs` | `salam()`, `NAMA`, `VERSI` | Pintu masuk pustaka; mendaftarkan modul dan menyediakan teks identitas kompiler. |
| `src/main.rs` | `main` | Biner `lontar`: tanpa argumen mencetak `salam()`; dengan berkas memanggil `kompilasi` (`--target js|py|c`). |
| `src/kesalahan.rs` | `Kesalahan` | Kesalahan kompilasi (`pesan`, `baris`, `kolom`), tampil sebagai `kesalahan di baris B, kolom K: pesan`. |
| `src/lexer.rs` | `tokenisasi`, `Token`, `Jenis` | Mengubah teks sumber menjadi token berposisi: angka (Int/Float, boleh `1_000`), string dan char (dengan escape), nama, kata kunci, operator, pemisah; komentar `//` dan `/* */` dilewati. Token terakhir selalu `Eof`. |
| `src/ir.rs` | `Ir`, `JenisIr`, `PernyataanIr`, `PolaIr`, `FungsiIr`, `MetodeIr`, `StrukturIr`, `EnumIr`, `ProgramIr`, `turunkan_ekspr`, `turunkan` | M4 langkah 1-6: IR berketik tanpa posisi, diturunkan dari AST yang sudah diperiksa; baru literal, nama, `-`/`!`, operator biner, blok dengan `let`, `if`/`else`, `while`, `for` pada rentang, penugasan, `return`, fungsi tingkat atas, panggilan `f(a, b)`, `struct`, literal struct, akses medan, `enum`, konstruksi varian `E::A`/`E::A(x)`, dan `match` dengan pola. `impl` (metode dan fungsi terkait) beserta panggilannya `a.f(x)`/`T::f(x)`. Jenis lain ditolak berposisi. |
| `src/js.rs` | `ke_js` | M5 langkah 1-3: backend JavaScript lengkap (`ke_js(&ProgramIr)`) untuk fungsi tingkat atas, ekspresi, `let`, blok, `if`/`else`, `while`, `for` pada rentang, penugasan, `return`, panggilan fungsi, `struct` (objek), `enum` (objek bertag), `match`, serta `impl` (metode berpenerima `self` dan fungsi terkait). |
| `src/py.rs` | `ke_py` | M7 langkah 1: backend Python 3 lengkap (`ke_py(&ProgramIr)`) untuk fungsi, ekspresi, kontrol alur, `struct` (`dict`), `enum` (`tuple` bertag), `match`, dan `impl`. |
| `src/c.rs` | `ke_c` | M7 langkah 2: backend C99 lengkap (`ke_c(&ProgramIr)`) untuk fungsi, ekspresi, kontrol alur, `struct`, `enum` (tagged union), `match`, dan `impl`. |
| `src/kompilasi.rs` | `Target`, `kompilasi` | M8 langkah 1: alur sumber -> lexer -> parser -> pemeriksa -> IR -> backend (`kompilasi(sumber, Target)`). |
| `src/wasm.rs` | `kompilasi_berbungkus` | Jembatan WASM untuk playground: ekspor C-ABI `lontar_alokasi`, `lontar_kompilasi`, `lontar_bebas` (tanpa `wasm-bindgen`); hasil `[status u8][panjang u32 LE][teks]`. |
| `playground/` | situs statis | `index.html` + `app.mjs` (UI, tema teal + lime dari logo, 12 contoh dikelompokkan), `logo.png` (192px) + `favicon.png` (64px) (diturunkan dari `icon.png`), `lontar.mjs` (pemuat WASM dan penjalan JS), `worker.mjs` (menjalankan program di Web Worker, batas 3 detik), `uji.mjs` (tes asap Node, dijalankan CI), `rakit.sh` (merakit `_site/`). |
| `src/tipe.rs` | `Tipe`, `tipe_biner`, `tipe_negasi`, `tipe_tidak` | M3: tipe dasar (`Int`, `Float`, `Bool`, `str`, `char`, `()`) dan tipe pengguna (`Nama`), pemetaan nama tipe dasar, dan aturan tipe untuk operator. Murni, tanpa posisi; dipakai `src/pemeriksa.rs`. |
| `src/pemeriksa.rs` | `Lingkungan`, `periksa_ekspr`, `periksa_blok`, `periksa_program` | M3 langkah 4-7 dan M3b langkah 1-3: lingkup nama, tabel fungsi, tabel metode, tabel tipe pengguna, medan `struct`, dan varian `enum`, dan pemeriksaan literal (termasuk string/char), nama, operator, akses `a.b`, literal struct, jalur `E::A`, `match` (pola, pengikat, kelengkapan), panggilan metode dan fungsi terkait (`self`), blok, `let`, `if`/`else`, `while`, `for`, rentang, penugasan, panggilan, `return`, serta fungsi tingkat atas, `struct`, `enum`, dan `impl` (nama unik, medan/varian unik, tipe dikenal), dengan kesalahan berposisi. |
| `src/parser.rs` | `parse_ekspr`, `parse_program`, `Ekspr`, `JenisEkspr`, `Posisi`, `NamaTipe`, `Pernyataan`, `Blok`, `Param`, `Fungsi`, `Medan`, `Struktur`, `Varian`, `Enumerasi`, `Pola`, `JenisPola`, `Lengan`, `Impl`, `Program`, `Op` | Mengubah token menjadi AST; tiap `Ekspr`, deklarasi, dan `NamaTipe` membawa `Posisi` (baris:kolom token pertamanya). `parse_ekspr` mengurai satu ekspresi; `parse_program` mengurai deretan `fn`, `struct`, `enum`, dan `impl` tingkat atas. |
| `tests/dasar.rs` | tes integrasi | Memastikan biner mencetak nama dan versi. |
| `USE.md` | dokumen | Panduan penggunaan lengkap. |
| `tests/cli.rs` | tes integrasi | Menguji biner: tiap target, kesalahan sumber (kode 1), target tak dikenal dan berkas tak ada (kode 2). |
| `tests/cetak.rs` | tes integrasi | `cetak` di tiga backend (dijalankan dengan `node`, `python3`, `cc`) dan penolakannya. |
| `contoh/*.lontar` | program contoh | 12 contoh: `halo`, `faktorial`, `fibonacci`, `fizzbuzz`, `prima`, `fpb`, `kolatz`, `akar`, `segitiga` (kontrol alur, rekursi, aritmetika bulat), serta `bentuk`, `kalkulator`, `lampu` (`struct`, `enum` berdata, `impl`, `match`). Kompilasi dengan `cargo run -- contoh/halo.lontar --target py`. |
| `tests/contoh.rs` | tes integrasi | Mengompilasi tiap contoh ke js/py/c, menjalankannya (`node`, `python3`, `cc`), dan memastikan keluaran sama di ketiganya. |
| `icon.svg` | | Sumber ikon (vektor); `icon.png` dirender darinya (Chromium, latar transparan). |
| `icon.png` | | Ikon proyek (512x512): roda gigi lime di atas latar teal, dengan koin berisi `{ }` di tengah. Sumbernya `icon.svg`. Tampil di bagian atas README. |
| `Cargo.toml`, `Cargo.lock` | | Konfigurasi proyek (edition 2021, tanpa dependensi; `crate-type` rlib + cdylib untuk WASM). |
| `.github/workflows/ci.yml` | | CI GitHub Actions: `cargo fmt --check`, `cargo build`, `cargo test` pada Rust 1.75.0 dan stable, dijalankan setiap push ke `main` dan pada PR; job `Playground (WASM)` membangun `lontar.wasm` dan menjalankan tes asap Node. |
| `.github/workflows/pages.yml` | | Membangun dan men-deploy playground ke GitHub Pages pada push ke `main` (butuh Pages aktif dengan Source: GitHub Actions). |

 
 <h1 align="center">Presedensi operator (rendah ke tinggi)</h1>

`||` → `&&` → perbandingan (`== != < <= > >=`) → `+ -` → `* / %` → unary (`-`, `!`) → panggilan/akses `f(...)`, `a.b` → primer (literal angka/string/char, nama, jalur `E::A`, literal struct, `match`, `( )`, `{ }`).


 <h1 align="center">Dokumen proyek</h1>
 
| Berkas | Fungsi |
|---|---|
| `SPEC.md` | Rancangan dan tata bahasa bahasa Lontar |
| `ROADMAP.md` | Memori antar sesi: status, keputusan, checklist, tugas berikutnya |
| `CLAUDE.md` | Instruksi kerja untuk asisten AI yang membantu membangun proyek ini |


 <h1 align="center"> Lisensi</h1>

Apache-2.0, lihat [LICENSE](LICENSE).
