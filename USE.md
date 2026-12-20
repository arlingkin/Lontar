# Panduan Penggunaan Lontar

Panduan ini menjelaskan Lontar dipakai untuk apa, cara memakainya, dan batasannya saat ini. Ringkasan proyek ada di [README.md](README.md), rancangan bahasa di [SPEC.md](SPEC.md), kemajuan di [ROADMAP.md](ROADMAP.md).

## Daftar isi

- [Lontar untuk apa](#lontar-untuk-apa)
- [Memasang dan membangun](#memasang-dan-membangun)
- [Alur kerja: tulis, kompilasi, jalankan](#alur-kerja-tulis-kompilasi-jalankan)
- [Opsi dan kode keluar](#opsi-dan-kode-keluar)
- [Tur bahasa](#tur-bahasa)
- [Playground di peramban](#playground-di-peramban)
- [Fungsi bawaan `cetak`](#fungsi-bawaan-cetak)
- [Pesan kesalahan](#pesan-kesalahan)
- [Batasan saat ini](#batasan-saat-ini)

## Lontar untuk apa

Lontar adalah bahasa pemrograman bertipe statis dengan sintaks mirip Rust, tetapi lebih ringan: tanpa borrow checker dan lifetime, titik koma opsional, dan pesan kesalahan berbahasa Indonesia lengkap dengan nomor baris dan kolom. Kompilernya (`lontar`) menerjemahkan berkas `.lontar` menjadi kode bahasa lain, yaitu **JavaScript**, **Python 3**, atau **C99**.

Cocok dipakai untuk:
- belajar konsep bahasa bertipe statis (fungsi, `struct`, `enum`, `match`, `impl`) dengan pesan kesalahan berbahasa Indonesia;
- menulis logika kecil sekali, lalu menjalankannya di JavaScript, Python, atau C;
- mempelajari cara kerja kompiler: lexer, parser, pemeriksa tipe, IR, lalu backend (kode ada di `src/`).

Belum cocok untuk: program besar, pustaka standar luas, atau program yang butuh input/berkas/jaringan. Lihat [Batasan saat ini](#batasan-saat-ini).

## Memasang dan membangun

Prasyarat: Rust (diuji di 1.75.0 dan stable). Tidak ada dependensi eksternal.

```
git clone https://github.com/arlingkin/Lontar.git
cd Lontar
cargo build --release
```

Biner ada di `target/release/lontar`. Untuk percobaan cepat tanpa membangun rilis, pakai `cargo run -- <argumen>`. Untuk menjalankan hasil kompilasi, Anda juga butuh runtime tujuan: `node` untuk JavaScript, `python3` untuk Python, dan `cc` (kompiler C99) untuk C.

### Diagram: dari rustup sampai program berjalan

Garis tegas = jalur utama (cukup untuk memakai Lontar). Garis putus-putus = cabang opsional untuk playground di peramban.

```mermaid
flowchart TD
    A["rustup<br/>pengelola toolchain Rust"] --> B["Rust 1.75.0 atau lebih baru<br/>rustup default stable"]
    B --> C["cargo build --release<br/>tanpa crate eksternal"]
    C --> D["lontar app.lontar<br/>--target js | py | c"]
    D --> E["node<br/>menjalankan hasil JS"]
    D --> F["python3<br/>menjalankan hasil Python"]
    D --> G["cc (C99)<br/>membangun hasil C"]
    B -.-> H["rustup target add<br/>wasm32-unknown-unknown"]
    H -.-> I["cargo build --release --lib<br/>--target wasm32-unknown-unknown"]
    I -.-> J["playground/rakit.sh<br/>lalu python3 -m http.server -d _site"]
```

Cara membacanya, langkah demi langkah:

| Langkah | Perintah | Fungsinya | Cek berhasil |
|---|---|---|---|
| 1. rustup | Linux/macOS: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`. Windows: unduh `rustup-init.exe` dari https://rustup.rs | Memasang `rustup`, yang mengelola versi Rust (`rustc`, `cargo`, `rustfmt`) dan target kompilasi. Lontar sendiri tidak memanggil `rustup`; ia hanya cara resmi mendapatkan Rust yang benar. | `rustup --version` |
| 2. Toolchain | `rustup default stable` | Memilih Rust yang dipakai. Versi minimum yang didukung Lontar adalah 1.75.0 (CI menguji 1.75.0 dan stable). | `cargo --version` menampilkan 1.75.0 atau lebih baru |
| 3. Bangun | `cargo build --release` | Mengompilasi kompiler `lontar` dari sumbernya. Tidak ada dependensi eksternal, jadi tidak ada yang diunduh selain Rust itu sendiri. | Berkas `target/release/lontar` ada |
| 4. Kompilasi | `target/release/lontar app.lontar --target js` (atau `py`, `c`) | Mengubah program Lontar menjadi kode JavaScript, Python, atau C di stdout. | Kode tujuan tercetak; pesan kesalahan berbahasa Indonesia bila ada galat |
| 5. Jalankan | `node`, `python3`, atau `cc` | Menjalankan hasil kompilasi. Ini runtime di luar Rust; pasang hanya yang target-nya Anda pakai. Cara lengkap per target ada di bagian berikut. | `node --version`, `python3 --version`, `cc --version` |

Cabang playground (opsional): `rustup target add wasm32-unknown-unknown` menambah target WebAssembly ke toolchain yang sama. Dengan target itu, `cargo build --release --lib --target wasm32-unknown-unknown` menghasilkan `lontar.wasm`, `playground/rakit.sh` merakit situs ke `_site/`, dan `python3 -m http.server -d _site` menyajikannya (membuka `index.html` lewat `file://` tidak bisa karena peramban memblokir `fetch` untuk `.wasm`).

Ringkasan: apa yang dibutuhkan untuk apa.

| Tujuan | Yang harus ada |
|---|---|
| Membangun kompiler Lontar | `rustup` + Rust 1.75.0 atau lebih baru (membawa `cargo`) |
| Menjalankan hasil JavaScript | `node` |
| Menjalankan hasil Python | `python3` |
| Menjalankan hasil C | `cc` (kompiler C99) |
| Playground lokal | target `wasm32-unknown-unknown` dan server statis (mis. `python3`) |

Menyamai CI secara ketat (opsional): `rustup toolchain install 1.75.0` lalu `rustup override set 1.75.0` di dalam folder repo. `override` hanya berlaku untuk folder itu, jadi toolchain bawaan Anda di tempat lain tidak berubah.

## Alur kerja: tulis, kompilasi, jalankan

1. Tulis program di berkas `.lontar`, misalnya `halo.lontar`:

```rust
fn main() -> i32 {
    cetak(3 + 4)
    cetak(1 < 2)
    cetak("halo")
    0
}
```

2. Kompilasi ke bahasa tujuan. Hasilnya dicetak ke stdout:

```
lontar halo.lontar --target js
lontar halo.lontar --target py
lontar halo.lontar --target c
```

Tanpa `--target`, bawaannya `js`. (Dengan `cargo run`: `cargo run -- halo.lontar --target py`.)

3. Jalankan hasilnya. Kompiler hanya menerjemahkan fungsi, tidak memanggil `main` untuk Anda, jadi tambahkan pemanggilnya:

| Target | Yang perlu ditambahkan | Catatan |
|---|---|---|
| `js` | baris `main();` di akhir | jalankan dengan `node` |
| `py` | baris `main()` di akhir | jalankan dengan `python3` |
| `c` | fungsi C `int main(void) { lontar_main(); return 0; }` | `fn main` Lontar menjadi `lontar_main`; kompilasi dengan `cc -std=c99` |

Program contoh di atas mencetak tiga baris di ketiga target: `7`, `true`, `halo` (alur ini diuji otomatis di `tests/cetak.rs`).

Contoh lengkap untuk JavaScript di shell:

```
lontar halo.lontar --target js > halo.js
echo 'main();' >> halo.js
node halo.js
```

Dua belas program contoh siap pakai ada di folder `contoh/` (`halo`, `faktorial`, `fibonacci`, `fizzbuzz`, `prima`, `fpb`, `kolatz`, `akar`, `segitiga`, `bentuk`, `kalkulator`, `lampu`); keluarannya identik di ketiga target dan diuji otomatis di `tests/contoh.rs`.

## Opsi dan kode keluar

```
lontar                                  # mencetak nama dan versi
lontar <berkas.lontar> [--target js|py|c]
```

| Kode keluar | Arti |
|---|---|
| 0 | berhasil |
| 1 | kesalahan di kode sumber (lexer, parser, tipe, atau penurunan) |
| 2 | pemakaian salah: target tak dikenal, argumen berlebih, nama berkas kosong, atau berkas tak terbaca |

Kesalahan ditulis ke stderr, hasil kompilasi ke stdout, sehingga aman dialihkan ke berkas dengan `>`.

## Tur bahasa

Contoh di bagian ini mengikuti tata bahasa di [SPEC.md](SPEC.md); potongan `struct`, `impl`, `enum`, `match`, dan faktorial berasal dari tes yang dijalankan CI.

**Komentar dan titik koma.** `// baris` dan `/* blok */` (tanpa nesting). Titik koma opsional: pernyataan berakhir di `;`, di `}`, atau saat token berikutnya di baris baru. Dua pernyataan dalam satu baris wajib dipisah `;`.

**Tipe dasar.** `i32` dan teman-temannya (`i8` sampai `i128`, `u8` sampai `u128`, `isize`, `usize`) semuanya dianggap satu tipe bilangan bulat tanpa pembedaan ukuran; `f32`/`f64` untuk pecahan; `bool`; `str`; `char`. Di JavaScript bilangan bulat aman sampai 2^53 - 1.

**Variabel.** `let x = 5` tidak bisa diubah; `let mut s = 0` bisa diubah dengan `s = s + 1`. Anotasi tipe opsional: `let x: i32 = 5`.

**Fungsi dan nilai balik.** Ekspresi terakhir blok (tanpa `;`) menjadi nilainya; `return` juga boleh.

```rust
fn faktorial(n: i32) -> i32 {
    if n <= 1 { 1 } else { n * faktorial(n - 1) }
}
```

**Kontrol alur.** `if`/`else if`/`else` (ekspresi, syarat tanpa kurung), `while`, dan `for` pada rentang `a..b` atau `a..=b`:

```rust
fn jumlah(n: i32) -> i32 {
    let mut s = 0
    for i in 1..=n {
        s = s + i
    }
    s
}
```

**`struct` dan `impl`.** Metode berpenerima memakai `self` sebagai parameter pertama; fungsi tanpa `self` dipanggil sebagai `Tipe::nama(..)`.

```rust
struct Titik { x: i32, y: i32 }

impl Titik {
    fn baru(x: i32, y: i32) -> Titik {
        Titik { x: x, y: y }
    }
    fn jumlah(self) -> i32 {
        self.x + self.y
    }
}
```

Pemakaian: `let t = Titik::baru(3, 4)` lalu `t.jumlah()` dan `t.x`.

**`enum` dan `match`.** Varian boleh berdata. `match` harus lengkap (semua varian, atau `_`/pengikat):

```rust
enum B { X, Y }
enum A { K(B), Kosong }

fn nilai_a(a: A) -> i32 {
    match a {
        A::K(B::X) => 10,
        A::K(B::Y) => return 20,
        A::Kosong => 5,
    }
}
```

Pola yang didukung: bilangan (termasuk negatif), `true`/`false`, string, char, `_`, nama pengikat, dan `Tipe::Varian(pola, ..)` bersarang.

## Playground di peramban

Playground menjalankan kompiler Lontar (WASM) langsung di peramban: pilih salah satu dari 12 contoh (dikelompokkan: Dasar, Matematika, Tipe data; deskripsi singkat diambil dari komentar pertama contoh) atau tulis kode, pilih target `js`/`py`/`c`, lalu tekan **Kompilasi & jalankan** (atau Ctrl+Enter). Hasil kompilasi tampil di panel kiri; untuk target `js`, programnya juga dijalankan dan keluaran `cetak` tampil di panel kanan. Program berjalan di Web Worker dan dihentikan setelah 3 detik atau 1000 baris keluaran, jadi `while` tanpa akhir tidak membekukan halaman. Target `py` dan `c` hanya dikompilasi, tidak dijalankan.

Untuk menjalankan lokal: `rustup target add wasm32-unknown-unknown`, `cargo build --release --lib --target wasm32-unknown-unknown`, `playground/rakit.sh`, lalu `python3 -m http.server -d _site`. Membuka `index.html` lewat `file://` tidak bisa karena peramban memblokir `fetch` untuk `.wasm`.

## Fungsi bawaan `cetak`

`cetak(x)` mencetak satu baris dan bernilai `()`. Argumen harus tepat satu, bertipe bilangan bulat, `f64`, `bool`, `str`, atau `char`. `bool` tercetak `true`/`false` di semua target. `f64` tercetak sebagai desimal terpendek yang tepat dan selalu bertitik (`3.0`, `0.1`, `-1.25`); format ini sama di semua target untuk nilai antara 0.0001 dan 1e16 (di luar itu, atau `NaN`/`inf`/`-0.0`, tampilannya bisa berbeda antar target). `char` tercetak sebagai karakternya sendiri (UTF-8). Tipe lain (misalnya `struct`, `enum`, atau `()`) ditolak dengan pesan berposisi, dan `fn cetak` buatan sendiri ditolak karena nama itu milik bahasa.

## Pesan kesalahan

Kompiler melaporkan kesalahan pertama saja, dengan format:

```
<berkas>: kesalahan di baris <B>, kolom <K>: <pesan>
```

Contoh jenis kesalahan: karakter tidak dikenal, string tidak ditutup, tipe tidak cocok, nama belum didefinisikan, jumlah argumen salah, penugasan ke variabel yang bukan `mut`, `match` tidak lengkap. Pesannya berbahasa Indonesia.

## Batasan saat ini

- Hanya satu berkas sumber; belum ada `import`/modul, input, berkas, atau jaringan. Satu-satunya fungsi bawaan adalah `cetak`.
- `cetak` belum mendukung `struct`, `enum`, dan `()`; format `f64` hanya dijamin sama antar target pada rentang 0.0001 sampai 1e16.
- Penugasan ke sasaran selain nama (`a.b = e`), `let` tanpa nilai awal, `mut self`, tipe majemuk (`&T`, generik), dan pola tuple/rentang/`|`/penjaga `if` belum didukung.
- String hanya satu baris; belum ada escape `\u{..}`/`\x..` atau literal heksa/biner.
- Hanya kesalahan pertama yang dilaporkan.
- Lengan `match` yang tak terjangkau belum dideteksi.

Daftar lengkap dan rencana ada di [ROADMAP.md](ROADMAP.md) (bagian "Ide / Utang teknis").
