# ROADMAP
## Status singkat
M0 (fondasi), M1 (lexer), dan M2 (parser lengkap) selesai. M3 (pemeriksa tipe) berjalan: langkah 1 (`src/tipe.rs`), 2-3 (posisi pada seluruh AST), 4 (`src/pemeriksa.rs`: lingkungan dan ekspresi dasar), 5 (`if`/`while`/`for`/rentang/penugasan), dan 6 (`return`, fungsi, panggilan, `periksa_program`) selesai; 139 tes lulus, CI hijau pada 4f53f15.
**Tugas sesi berikutnya: M3 langkah 7 (tipe pengguna `struct`/`enum`/`impl` di pemeriksa; rincian di Berikutnya #1).**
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
- [x] 2026-11-30: M3 langkah 6: `src/pemeriksa.rs` memeriksa `return` (hanya dalam fungsi; tipe sama dengan tipe balik), panggilan (fungsi ada, jumlah dan tipe argumen), dan `periksa_program` (tanda tangan dikumpulkan dulu sehingga panggilan sebelum definisi dan rekursi sah; nama fungsi ganda ditolak; parameter tidak `mut`; badan cocok dengan tipe balik); kesalahan berposisi. 14 tes baru; 139 tes lulus; CI hijau pada 4f53f15 (Rust stable dan 1.75.0). Dokumen direkonsiliasi pada sesi berikutnya.
## Berikutnya
1. **M3 langkah 7: tipe pengguna (`struct`/`enum`/`impl`) di pemeriksa** (tugas sesi depan, ambil apa adanya)
   - Tujuan: `periksa_program` juga memeriksa deklarasi `struct`/`enum`/`impl`, dan nama tipe pengguna sah sebagai tipe parameter, tipe balik, dan anotasi `let`. Belum ada nilai bertipe pengguna (literal struct, `.`, varian berdata menunggu M2b), jadi cakupan hanya deklarasi dan penggunaan sebagai nama tipe.
   - Berkas: `src/tipe.rs` (tambah `Tipe::Nama(String)`, perluas `dari_nama` atau tambah pemeta yang menerima himpunan nama tipe pengguna), `src/pemeriksa.rs`; perbarui SPEC.md (Pemeriksa tipe, "Belum didukung") dan README.md (baris `src/pemeriksa.rs`, Status). Baca `Struktur`/`Medan`/`Enumerasi`/`Varian`/`Impl` di `src/parser.rs` dan semua pemakai `Tipe` (grep) sebelum menulis.
   - Langkah:
     1. `Tipe::Nama(String)` dengan `Display`/pesan kesalahan memakai nama tipe; grep semua `match` pada `Tipe` agar tetap lengkap; tes di `tipe.rs`.
     2. Kumpulkan nama `struct` dan `enum` dulu (tabel nama tipe); nama ganda lintas keduanya atau bentrok dengan tipe dasar (`i32`, dst.) = kesalahan di posisi deklarasi kedua. Resolusi `NamaTipe`: tipe dasar dulu, lalu tabel; tak dikenal = kesalahan di posisi `NamaTipe`. Pakai resolusi ini juga untuk parameter, tipe balik, dan `let` beranotasi (ganti pemanggilan `dari_nama` langsung).
     3. `struct`: nama medan unik (ganda = kesalahan di posisi medan kedua); tipe medan dikenal. `enum`: nama varian unik (ganda = posisi varian kedua).
     4. `impl Nama`: `Nama` harus tipe pengguna yang ada (selain itu kesalahan di posisi `untuk`); tiap `fn` diperiksa seperti fungsi biasa; nama metode unik per `impl`. Metode tidak masuk tabel fungsi global (belum dapat dipanggil sampai M2b ada `.`/`Tipe::f`).
     5. Tes (minimal 12): tiap aturan lolos dan gagal dengan posisi, tipe pengguna sebagai parameter/balik/`let`, tipe tak dikenal, nama ganda, bentrok dengan tipe dasar, `impl` untuk tipe tak ada, dan perbandingan `Nama` vs `Nama` sama tipe.
   - Selesai bila: tes lama dan baru lulus, `cargo fmt --check` bersih, 0 warning, CI hijau (Rust 1.75.0 dan stable); SPEC.md dan README.md cocok dengan kenyataan.
   - Awas: jangan mengubah parser atau lexer; operator pada `Tipe::Nama` tetap ditolak oleh `tipe_biner` (tidak perlu aturan baru); `return` belum bertipe never (utang yang sama dengan langkah 6).
2. **M2b langkah 1: lexer string, char, escape, `/* */`, `1_000`** (rinci ringkas)
   - Berkas: `src/lexer.rs` (`Jenis` baru: `Str`, `Char`), tes lexer, SPEC.md. Tanpa mengubah parser.
   - Selesai bila: literal string/char dengan escape `\n \t \\ \" \'` dan komentar blok (tanpa nesting) di-token dengan posisi; string/komentar tak tertutup = kesalahan berposisi berbahasa Indonesia; tes per aturan.
3. M2b langkah 2: parser literal string/char, akses `.`, literal struct `Nama { a: e }`.
4. M2b langkah 3: `match` dan varian enum berdata (parser, lalu pemeriksa pada M6).
5. M4: IR sederhana dari AST yang sudah diperiksa (lihat Peta jalan; putuskan AST berketik atau tidak di awal).
## Peta jalan sampai selesai
- M3 selesai bila: `periksa_program` menerima program contoh valid dan menolak tiap kategori kesalahan (tipe tak sama, nama tak ada, argumen salah, penugasan ke non-`mut`, dst.) dengan pesan berposisi; ada tes per aturan; SPEC.md bagian Tipe lengkap. Langkah 4-6 selesai; langkah 7 = tipe pengguna (`struct`/`enum`/`impl`), rincian di Berikutnya.
- M2b (susulan, sebelum M5): lexer string/char/escape/`/* */`; parser akses `.`, literal struct, `match`, varian enum berdata; tiap fitur dengan tes dan SPEC.
- M4 IR: `src/ir.rs` dan `turunkan(&Program) -> Ir`; putuskan di awal apakah memakai AST berketik; selesai bila program contoh diturunkan dan format IR terdokumentasi di SPEC.md.
- M5 backend JavaScript: `ke_js(&Ir) -> String`; selesai bila tes snapshot lulus dan satu tes menjalankan hasilnya dengan `node` (tersedia di runner CI).
- M6 `match` dan enum lengkap lintas pemeriksa, IR, dan JS.
- M7 backend Python, lalu C (satu backend per sesi).
- M8 CLI (`lontar berkas.lontar --target js`), stdlib mini (cetak), playground, contoh program di `contoh/` yang diuji CI.
- Penutupan proyek (rapi): semua milestone `[x]`, README dan SPEC lengkap dan akurat, tidak ada catatan usang di ROADMAP, versi dinaikkan sesuai aturan, CI hijau.
## Ide / Utang teknis
- Tipe awal menyatukan semua ukuran bilangan (`Int`, `Float`); pisahkan (`i32` vs `i64`) bila backend membutuhkannya.
- Parser belum mengenal akses `.`, `self`/metode dengan penerima, varian enum berdata, `match`, penugasan ke sasaran selain nama, `let` tanpa nilai awal, dan tipe non-sederhana (`&T`, generik). Operator biner melanjutkan ekspresi lintas baris (`a\n+ b` = `a + b`).
- Lexer belum mengenal string, char, `/* */`, pemisah angka `1_000`, dan escape; tambahkan saat dibutuhkan parser.
- Evaluasi backend pertama setelah IR; JavaScript tetap kandidat awal.
- Tentukan strategi pengelolaan memori sebelum implementasi runtime (cakupan tipe awal sudah diputuskan: Int/Float/Bool/Unit).
- Sandbox (jika perlu cargo lokal): `apt-get update && apt-get install cargo rustfmt` (Rust 1.75, tanpa clippy); kode harus kompatibel Rust 1.75 selama dipakai.
