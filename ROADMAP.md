# ROADMAP
## Status singkat
M0 (fondasi), M1 (lexer), dan M2 (parser lengkap) selesai. M3 (pemeriksa tipe) langkah 1-7 selesai: langkah 1 (`src/tipe.rs`), 2-3 (posisi pada seluruh AST), 4 (`src/pemeriksa.rs`: lingkungan dan ekspresi dasar), 5 (`if`/`while`/`for`/rentang/penugasan), 6 (`return`, fungsi, panggilan, `periksa_program`), dan 7 (`struct`/`enum`/`impl` dan tipe pengguna sebagai nama tipe); M2b langkah 1 (lexer string, char, escape, `/* */`, `1_000`) selesai; 162 tes lulus, CI hijau pada cba8ee2.
**Tugas sesi berikutnya: M2b langkah 2 (parser string/char, akses `.`, literal struct; rincian di Berikutnya #1).**
## Keputusan desain
- Implementasi kompiler ditulis dalam Rust; bahasa Lontar mengambil sintaks yang familier dari Rust tanpa borrow checker dan lifetime.
- Pipeline: sumber -> lexer -> parser/AST -> pemeriksa tipe -> IR -> backend.
- Tahap awal berfokus pada fondasi kecil, tes tiap tahap, dan umpan balik bertahap.
- Kesalahan nantinya menyertakan baris dan kolom; pesan berbahasa Indonesia.
- Aturan checklist: setiap perubahan dicatat di sini sebagai `[x]`/`[ ]`; item kode hanya `[x]` jika run CI GitHub Actions untuk commit itu hijau (fmt, build, test; Rust 1.75.0 dan stable). Cargo lokal opsional; CI adalah penentu. Jika CI merah, perbaiki sebelum menambah fitur.
- Tanpa dependensi eksternal sampai ada kebutuhan nyata. Dependensi baru hanya dengan persetujuan eksplisit; catat alasan di sini dan pin versi eksak.
- Versi: MSRV Rust 1.75.0 (CI menguji 1.75.0 dan stable); `Cargo.lock` di-commit dan CI memakai `--locked`. `version` di `Cargo.toml` (SemVer 0.x) hanya dinaikkan saat milestone ditutup, di commit tersendiri, bersama pembaruan README dan ROADMAP.
- Posisi pada AST (diputuskan 2026-11-28): `Posisi { baris, kolom }` = token pertama node. `Ekspr` menjadi struct `{ jenis: JenisEkspr, pos }` dengan `PartialEq` yang mengabaikan `pos` (tes AST lama tetap valid). Deklarasi dan nama tipe juga berposisi (`pos` pada `Let`/`Fungsi`/`Param`/`Medan`/`Struktur`/`Varian`/`Enumerasi`/`Impl`; `NamaTipe { nama, pos }`; `Enumerasi.varian` = `Vec<Varian>`), semua `PartialEq` mengabaikan `pos`. Detail di SPEC.md.
- Pemeriksa tipe melapor kesalahan pertama saja (`Result<_, Kesalahan>`); pelaporan banyak kesalahan menyusul.
## Selesai
- [x] 2026-11-24: Membuat SPEC.md awal dan roadmap proyek.
- [x] 2026-11-25: M0 kode: `Cargo.toml`, `src/lib.rs` (`salam()`), `src/main.rs`, `tests/dasar.rs`, `.gitignore`.
- [x] 2026-11-25: M0 verifikasi: fmt bersih, build sukses, 2 tes lulus, biner mencetak `Lontar v0.1.0`; `Cargo.lock` dicommit.
- [x] 2026-11-25: `CLAUDE.md` diselaraskan dengan keputusan Rust (sebelumnya menyebut Python).
- [x] 2026-11-25: M1 lexer: `src/lexer.rs` (`tokenisasi`, `Token`, `Jenis`) dan `src/kesalahan.rs`. Mendukung kata kunci, identifier, Int/Float, operator, pemisah, komentar `//`, posisi baris:kolom, kesalahan berbahasa Indonesia. 13 tes unit lulus.
- [x] 2026-11-25: M2 langkah 1 parser: `src/parser.rs` (`parse_ekspr`, `Ekspr`, `Op`) mendukung literal, nama, negasi, `+ - * / %`, perbandingan, dan kurung; kesalahan berbahasa Indonesia berposisi. 10 tes unit; total 24 tes lulus, fmt bersih, build 0 warning.
- [x] 2026-11-26: M2 parser `let` (`let [mut] x [: T] = e`), blok (`{ ...; nilai }`), `fn nama(p: T) [-> T] { ... }`, `parse_program`. Titik koma opsional: pernyataan berakhir di `;`, `}`, atau baris baru (dihitung dari `baris` token, `Token` tidak diubah). 14 tes baru; total 38 lulus, fmt bersih, build 0 warning (lokal).
- [x] 2026-11-26: CI `.github/workflows/ci.yml` (fmt, build, test; Rust 1.75.0 dan stable) hijau di Actions pada commit 7f0f554.
- [x] 2026-11-26: Dokumen diselaraskan dengan alur CI: `README.md` (status, contoh, cara pakai, daftar kode), `SPEC.md` (tata bahasa dan aturan titik koma), `CLAUDE.md` (verifikasi lewat CI, format penutup). Contoh README dijalankan lokal; CI commit 92eb3d7 hijau.
- [x] 2026-11-26: M2 langkah 3 parser: `&&`, `||`, `!`, dan panggilan fungsi `f(a, b,)` (juga berantai/bersarang; `(` di baris baru bukan panggilan). 8 tes baru; total 46 lulus, fmt bersih, build 0 warning; CI hijau pada 92eb3d7.
- [x] 2026-11-26: M2 langkah 4 parser: `if`/`else`/`else if` (ekspresi, syarat tanpa kurung), `while`, `return [e]`, penugasan `x = e` (asosiatif kanan, terendah; sasaran harus nama). 16 tes baru; total 62 lulus, fmt bersih, 0 warning; CI hijau pada e278bf1.
- [x] 2026-11-26: M2 langkah 5 parser: `for nama in ekspr { .. }` dan rentang `a..b`/`a..=b` (di atas penugasan, di bawah `||`; tanpa rantai; kedua ujung wajib). 8 tes baru; total 70 lulus, fmt bersih, 0 warning; CI hijau pada a6891a0.
- [x] 2026-11-26: M2 langkah 6 parser: `struct Nama { a: T, }`, `enum Nama { A, B, }` (varian tanpa data), `impl Nama { fn .. }` tingkat atas; `Program` kini punya `struktur`, `enumerasi`, `impls` (dikelompokkan per jenis). 8 tes baru; total 78 lulus, fmt bersih, 0 warning; CI hijau pada 017a5ef. M2 selesai.
- [x] 2026-11-26: Ikon proyek `icon.png` (512x512) dan ditampilkan rata tengah di bagian atas `README.md`.
- [x] 2026-11-27: M3 langkah 1: `src/tipe.rs` (`Tipe` = `Int`/`Float`/`Bool`/`Unit`; `dari_nama`; `tipe_biner`, `tipe_negasi`, `tipe_tidak`), aturan di SPEC.md. 8 tes baru; 86 tes lulus, fmt bersih, 0 warning; CI hijau pada f2abf26.
- [x] 2026-11-28: Serah-terima sesi: keputusan posisi AST, rincian M3 langkah 2, peta jalan sampai selesai (ROADMAP.md); rancangan posisi AST dan pemeriksa tipe (SPEC.md); RITUAL SESI wajib awal/akhir, aturan dependensi dan versi (CLAUDE.md). Hanya dokumen; kode tidak berubah.
- [x] 2026-11-29: M3 langkah 2: `Posisi { baris, kolom }`, `Ekspr` menjadi `struct { jenis: JenisEkspr, pos }` dengan `PartialEq` mengabaikan `pos`; parser mengisi posisi token pertama tiap node (kurung: `(`). 5 tes posisi baru; 91 tes lulus, fmt bersih, 0 warning; CI hijau pada bdb2a0a.
- [x] 2026-11-29: M3 langkah 3: `pos` pada `Pernyataan::Let`, `Fungsi`, `Param`, `Medan`, `Struktur`, `Varian` (baru; `Enumerasi.varian` kini `Vec<Varian>`), `Enumerasi`, `Impl`; nama tipe menjadi `NamaTipe { nama, pos }`. 6 tes baru; 97 tes lulus, fmt bersih, 0 warning; CI hijau pada 1f21d67.
- [x] 2026-11-29: M3 langkah 4: `src/pemeriksa.rs` (`Lingkungan` dengan lingkup bertumpuk; `periksa_ekspr`, `periksa_blok` untuk literal, nama, operator, blok, `let` beranotasi; kesalahan berposisi; jenis lain `belum didukung`). 13 tes baru; 110 tes lulus, fmt bersih, 0 warning; CI hijau pada a3255b0.
- [x] 2026-11-30: M3 langkah 5: `src/pemeriksa.rs` memeriksa `if`/`else`/`else if` (syarat `Bool`, cabang bertipe sama, tanpa `else` harus `()`), `while`, `for` (variabel `Int` tidak `mut`, lingkup sendiri), rentang (ujung `Int`, hanya pada `for`), dan penugasan (sasaran ada dan `mut`, tipe sama); kesalahan berposisi. 15 tes baru; 125 tes lulus, fmt bersih, 0 warning; CI hijau pada ff2b442.
- [x] 2026-11-30: M3 langkah 6: `src/pemeriksa.rs` memeriksa `return` (hanya dalam fungsi; tipe sama dengan tipe balik), panggilan (fungsi ada, jumlah dan tipe argumen), dan `periksa_program` (tanda tangan dikumpulkan dulu sehingga panggilan sebelum definisi dan rekursi sah; nama fungsi ganda ditolak; parameter tidak `mut`; badan cocok dengan tipe balik); kesalahan berposisi. 14 tes baru; 138 tes lulus; CI hijau pada 4f53f15 (Rust stable dan 1.75.0). Dokumen direkonsiliasi pada sesi berikutnya.
- [x] 2026-11-30: M3 langkah 7: `Tipe::Nama(String)` (`Tipe` tidak lagi `Copy`); `periksa_program` mendaftarkan nama `struct`/`enum` dulu (ganda atau bentrok dengan tipe dasar ditolak), memeriksa medan dan varian unik serta tipe medan dikenal, dan memeriksa `impl` (tipe harus `struct`/`enum`; metode unik per `impl`, diperiksa seperti fungsi). Tipe pengguna sah pada parameter, tipe balik, dan `let` beranotasi. 12 tes baru; 150 tes lulus, fmt bersih, 0 warning; CI hijau pada 1677bd7 (Rust stable dan 1.75.0).
- [x] 2026-11-30: M2b langkah 1: `src/lexer.rs` mengenali string `".."` (`Jenis::Str`) dan char `'a'` (`Jenis::Char`) satu baris dengan escape `\n \t \r \0 \\ \" \'`, komentar blok `/* */` tanpa nesting (lintas baris, posisi tetap benar), dan pemisah angka `1_000`/`1_0.2_5`; kesalahan berposisi berbahasa Indonesia (string/char/komentar tak ditutup, char kosong atau lebih dari satu karakter, escape tak dikenal, `_` ganda atau di akhir angka). Parser tidak diubah: token baru menghasilkan `diharapkan ekspresi, ditemukan token tidak terduga`. 12 tes baru; 162 tes lulus, fmt bersih, 0 warning; CI hijau pada cba8ee2 (Rust stable dan 1.75.0).
## Berikutnya
1. **M2b langkah 2: parser string/char, akses `.`, literal struct** (tugas sesi depan, ambil apa adanya)
   - Tujuan: `parse_ekspr`/`parse_program` mengurai `"teks"`, `'c'`, `a.b` (berantai), dan `Nama { a: e, b: f, }`. Pemeriksa menolak jenis baru dengan `belum didukung` berposisi (semantik di M3b).
   - Berkas: `src/parser.rs`, `src/pemeriksa.rs` (arm untuk jenis baru; lihat arm `belum didukung` yang ada), SPEC.md (tata bahasa dan "Belum didukung"), README.md (Status, baris `src/parser.rs`). Baca `JenisEkspr`, `primer`, `panggilan`, `jika`, `selama`, `untuk`, dan aturan baris baru di `akhir` sebelum menulis.
   - Langkah:
     1. `JenisEkspr::Str(String)`, `Char(char)` di `primer` (posisi = token); tes AST.
     2. `JenisEkspr::Akses { objek: Box<Ekspr>, nama: String }` sebagai postfix sejajar panggilan (`a.b.c`, `f(x).y`, `a.b(c)` = `Panggil` pada `Akses`); posisi = ekspresi paling kiri. `.` pada baris baru melanjutkan ekspresi (seperti operator biner); `..`/`..=` tidak terpengaruh. Penugasan ke `a.b = e` tetap ditolak (utang yang ada).
     3. `JenisEkspr::LiteralStruct { nama: String, isi: Vec<(String, Ekspr)> }`: hanya bila nama diikuti `{` di baris yang sama, lalu `}` atau `ident :`; koma akhir opsional; nama medan ganda ditolak di pemeriksa (M3b), bukan di parser. Posisi = nama.
     4. Larangan di posisi syarat: tambah bendera parser `tanpa_struct` yang aktif saat mengurai syarat `if`/`while` dan `iter` pada `for`, dan dipulihkan di dalam `( )`; di sana `Nama {` dibaca sebagai blok, bukan literal.
     5. Pemeriksa: arm `Str`/`Char`/`Akses`/`LiteralStruct` = `belum didukung` di posisi ekspresi.
     6. Tes (minimal 16): tiap bentuk, rantai, posisi, `if x { }` dan `while x { }` tetap blok, `if (P { a: 1 }) { }` literal, koma akhir, `.` lintas baris, kesalahan (`a.`, `P { a }`, `P { a: }`) berposisi.
   - Selesai bila: semua tes lama dan baru lulus, `cargo fmt --check` bersih, 0 warning, CI hijau; SPEC.md dan README.md cocok.
   - Awas: grep semua `match` pada `JenisEkspr` (parser, pemeriksa, tes) agar tetap lengkap; `PartialEq` `Ekspr` mengabaikan `pos`, pertahankan; jangan mengubah lexer.
2. **M2b langkah 3: `match` dan varian enum berdata di parser** (rinci ringkas)
   - Berkas: `src/parser.rs`, SPEC.md. `match e { pola => ekspr, }`; pola: literal (Int/Bool/Str/Char), nama pengikat, `_` (saat ini lexer menghasilkan `Ident("_")`; tentukan perlakuannya), `Tipe::Varian` dan `Tipe::Varian(p, q)`; deklarasi `enum E { A(i32, bool), B }` dan konstruksi `E::A(1, true)` (token `Match`, `FatArrow`, `ColonColon` sudah ada).
   - Selesai bila: tes parser per bentuk dan per kesalahan; `Varian` menyimpan daftar tipe data (pembandingan AST lama tetap valid); pemeriksa menolak `match` dengan `belum didukung`.
3. M3b: pemeriksa untuk fitur M2b: `Tipe::Str`/`Char`, akses medan, literal struct (medan lengkap, tak ganda, tipe cocok), `match` (kelengkapan sederhana), konstruksi varian, dan sintaks pemanggilan metode.
4. M4: IR sederhana dari AST yang sudah diperiksa (lihat Peta jalan; putuskan AST berketik atau tidak di awal).
5. M5: backend JavaScript (`ke_js`) dengan tes snapshot dan satu tes yang menjalankan hasilnya di `node`.
## Peta jalan sampai selesai
- M3 selesai bila: `periksa_program` menerima program contoh valid dan menolak tiap kategori kesalahan (tipe tak sama, nama tak ada, argumen salah, penugasan ke non-`mut`, dst.) dengan pesan berposisi; ada tes per aturan; SPEC.md bagian Tipe lengkap. Langkah 4-7 selesai (CI hijau pada 1677bd7): kriteria terpenuhi untuk cakupan AST saat ini; pemeriksaan fitur M2b (string, `.`, literal struct, `match`) menyusul sebagai M3b setelah M2b.
- M2b (susulan, sebelum M5): lexer string/char/escape/`/* */`; parser akses `.`, literal struct, `match`, varian enum berdata; tiap fitur dengan tes dan SPEC.
- M3b (setelah M2b): pemeriksa untuk string/char, akses `.`, literal struct, `match`, dan varian enum berdata; tiap aturan dengan tes dan SPEC.
- M4 IR: `src/ir.rs` dan `turunkan(&Program) -> Ir`; putuskan di awal apakah memakai AST berketik; selesai bila program contoh diturunkan dan format IR terdokumentasi di SPEC.md.
- M5 backend JavaScript: `ke_js(&Ir) -> String`; selesai bila tes snapshot lulus dan satu tes menjalankan hasilnya dengan `node` (tersedia di runner CI).
- M6 `match` dan enum lengkap lintas pemeriksa, IR, dan JS.
- M7 backend Python, lalu C (satu backend per sesi).
- M8 CLI (`lontar berkas.lontar --target js`), stdlib mini (cetak), playground, contoh program di `contoh/` yang diuji CI.
- Penutupan proyek (rapi): semua milestone `[x]`, README dan SPEC lengkap dan akurat, tidak ada catatan usang di ROADMAP, versi dinaikkan sesuai aturan, CI hijau.
## Ide / Utang teknis
- Tipe awal menyatukan semua ukuran bilangan (`Int`, `Float`); pisahkan (`i32` vs `i64`) bila backend membutuhkannya.
- Parser belum mengenal akses `.`, `self`/metode dengan penerima, varian enum berdata, `match`, penugasan ke sasaran selain nama, `let` tanpa nilai awal, dan tipe non-sederhana (`&T`, generik). Operator biner melanjutkan ekspresi lintas baris (`a\n+ b` = `a + b`).
- Lexer: string hanya satu baris (tanpa string multibaris/raw), belum ada escape `\u{..}`/`\x..`, komentar blok tanpa nesting, belum ada literal bilangan heksa/biner.
- Evaluasi backend pertama setelah IR; JavaScript tetap kandidat awal.
- Tentukan strategi pengelolaan memori sebelum implementasi runtime (cakupan tipe awal sudah diputuskan: Int/Float/Bool/Unit).
- Sandbox (jika perlu cargo lokal): `apt-get update && apt-get install cargo rustfmt` (Rust 1.75, tanpa clippy); kode harus kompatibel Rust 1.75 selama dipakai.
- Penutupan M3: kriteria selesai terpenuhi untuk cakupan saat ini, tetapi `version` di `Cargo.toml` belum dinaikkan (M1/M2 juga belum); keputusan bump menunggu persetujuan pemilik (commit tersendiri + README/ROADMAP).
- Tipe never belum ada: `return` bertipe `()` dan `berakhir_dengan_return` menambal kasus badan fungsi; `let x: i32 = if c { return 1 } else { 2 }` mungkin ditolak.
- Nama metode hanya dicek unik per blok `impl`; metode bernama sama di dua `impl` untuk tipe yang sama belum ditolak. `==`/`!=` pada tipe pengguna lolos bila kedua sisi tipe sama (belum ada aturan `PartialEq`).
