# SPEC

## Tujuan
Lontar adalah bahasa pemrograman bertipe statis dengan sintaks familier bagi pengguna Rust, dirancang agar lebih mudah dipelajari dan dapat ditargetkan ke beberapa platform.

## Prinsip awal
- Implementasi kompiler ditulis dalam Rust.
- Tidak mengadopsi borrow checker atau lifetime Rust.
- Semantik nilai dibuat sederhana; strategi pengelolaan memori ditetapkan sebelum fitur runtime dibangun.
- Fitur bahasa ditambahkan bertahap, dengan tes pada setiap tahap.

## Sintaks sasaran
`fn`, `let`, `let mut`, `struct`, `enum`, `impl`, `match`, `if/else`, `for`, `while`, anotasi tipe seperti `n: i32`, serta tipe balik `-> i32`.

## Semantik awal
- Tipe statis dengan inferensi lokal.
- Ekspresi terakhir dalam blok menjadi nilai blok.
- Titik koma opsional.
- Diagnostik menyertakan baris dan kolom serta menggunakan bahasa Indonesia.

## Tata bahasa yang sudah didukung parser
```
program    := (fn | struct | enum | impl)*
fn         := 'fn' nama '(' [param (',' param)* [',']] ')' ['->' tipe] blok
param      := nama ':' tipe
struct     := 'struct' nama '{' [medan (',' medan)* [',']] '}';  medan := nama ':' tipe
enum       := 'enum' nama '{' [varian (',' varian)* [',']] '}';  varian := nama ['(' tipe (',' tipe)* [','] ')']
impl       := 'impl' nama '{' fn* '}'   -- di dalam impl, parameter pertama boleh `self` (tanpa tipe) = penerima
blok       := '{' (pernyataan | ';')* [ekspr] '}'     // ekspr terakhir tanpa ';' = nilai blok
pernyataan := 'let' ['mut'] nama [':' tipe] '=' ekspr | ekspr
ekspr      := 'return' [ekspr] | nama '=' ekspr | rentang   // penugasan: asosiatif kanan, terendah
rentang    := atau [('..' | '..=') atau]                      // tidak bisa dirantai
atau       := dan ('||' dan)*;  dan := banding ('&&' banding)*
banding    := tambah (('==' | '!=' | '<' | '<=' | '>' | '>=') tambah)*
tambah     := kali (('+' | '-') kali)*;  kali := unary (('*' | '/' | '%') unary)*
unary      := ('-' | '!') unary | panggilan
panggilan  := primer ('(' [ekspr (',' ekspr)* [',']] ')' | '.' nama)*   // '(' satu baris dengan token sebelumnya; '.' boleh di baris baru
primer     := Int | Float | Str | Char | 'true' | 'false' | nama | literal | '(' ekspr ')' | blok | jika | selama | untuk | cocok | jalur
jalur      := nama '::' nama                                 // varian enum; `E::A(1)` = panggilan pada jalur
cocok      := 'match' ekspr '{' [lengan (',' lengan)* [',']] '}'   // nilai tanpa literal struct (seperti syarat `if`)
lengan     := pola '=>' ekspr                                 // koma boleh dihilangkan setelah badan berupa blok '{ .. }' atau if/while/for/match
pola       := Int | '-' Int | 'true' | 'false' | Str | Char | '_' | nama | nama '::' nama ['(' pola (',' pola)* [','] ')']
literal    := nama '{' [nama ':' ekspr (',' nama ':' ekspr)* [',']] '}'   // literal struct; '{' satu baris dengan nama
jika       := 'if' ekspr blok ['else' (jika | blok)]          // ekspresi; syarat tanpa kurung
selama     := 'while' ekspr blok
untuk      := 'for' nama 'in' ekspr blok
```
Tipe saat ini hanya nama sederhana (mis. `i32`). Operator biner asosiatif kiri. `a.b.c` dan `a.b(c)` (= panggilan pada akses) asosiatif kiri; posisi node = ekspresi paling kiri. Literal struct hanya dikenali bila `nama {` satu baris lalu `}` atau `ident :`; di syarat `if`/`while` dan iter `for` `nama {` dibaca sebagai blok (literal harus dalam `( )`). Nama medan ganda ditolak di pemeriksa, bukan di parser.

## Aturan titik koma opsional
Pernyataan berakhir di `;`, di `}`, atau saat token berikutnya berada di baris lebih baru. Dua pernyataan dalam satu baris wajib dipisah `;`. `(` hanya memulai panggilan jika satu baris dengan token sebelumnya. Operator biner tetap melanjutkan ekspresi lintas baris. `return` tanpa nilai jika diikuti `;`, `}`, `)`, `,`, akhir berkas, atau baris baru; `else` boleh di baris baru setelah `}`.

## Lexer: string, char, komentar blok, pemisah angka
- String `"..."` (`Jenis::Str`) dan char `'a'` (`Jenis::Char`, tepat satu karakter) dalam satu baris. Escape: `\n \t \r \0 \\ \" \'`; escape lain ditolak di posisi `\`.
- Komentar blok `/* .. */` tanpa nesting (berakhir di `*/` pertama) dan boleh lintas baris; `//` tetap komentar baris.
- Pemisah angka: `1_000`, `1_0.2_5`; `_` hanya sah di antara dua digit (`1_` dan `1__0` ditolak). `_1` tetap identifier.
- Kesalahan berposisi: `string tidak ditutup`, `char tidak ditutup`, `char kosong tidak diperbolehkan`, `char hanya boleh satu karakter` (di tanda kutip pembuka), `komentar blok tidak ditutup` (di `/*`), `escape '\q' tidak dikenal`.

## Belum didukung
penugasan ke sasaran selain nama (mis. `a.b = e`), `let` tanpa nilai awal, `self` bertipe/`mut self`, tipe majemuk (`&T`, generik), pola tuple/rentang/`|`/penjaga `if`. Parser sudah mengurai string, char, akses `.`, literal struct, `match`, varian enum berdata, dan jalur `E::A`, dan pemeriksa menerima semuanya (M3b langkah 1-3), termasuk metode `a.f(x)` dan fungsi terkait `Tipe::f(x)`. Medan `data` varian enum sudah diperiksa tipenya (tipe harus dikenal).

## Tipe (M3, cakupan awal)
Tipe awal: `Int` (semua `i8..i128`, `u8..u128`, `isize`, `usize`), `Float` (`f32`, `f64`), `Bool`, `str` (string), `char`, dan `()` (unit). Pembedaan ukuran bilangan menyusul. Tipe pengguna: nama `struct`/`enum` menjadi `Tipe::Nama(nama)`; dua tipe pengguna sama bila namanya sama.
| Ekspresi | Aturan | Hasil |
|---|---|---|
| `+ - * / %` | kedua sisi sama, `Int` atau `Float` | tipe operand |
| `< <= > >=` | kedua sisi sama, `Int` atau `Float` | `Bool` |
| `== !=` | kedua sisi bertipe sama | `Bool` |
| `&& \|\|` | kedua sisi `Bool` | `Bool` |
| `-e` | `Int` atau `Float` | tipe `e` |
| `!e` | `Bool` | `Bool` |
Tidak ada konversi implisit (`1 + 2.0` ditolak). Pada tipe pengguna hanya `==`/`!=` (kedua sisi tipe sama) yang lolos; aritmetika, urutan, `&&`/`||`, dan negasi ditolak. Aturan ini ada di `src/tipe.rs`.

## Posisi pada AST (`Ekspr`, deklarasi, dan nama tipe sudah berposisi)
`Posisi { baris, kolom }` (mulai dari 1, kolom per karakter, sama dengan lexer) = posisi token pertama node. `Ekspr` adalah `struct { jenis: JenisEkspr, pos: Posisi }`; `PartialEq` mengabaikan `pos` agar perbandingan AST di tes tidak bergantung posisi. `Biner`, `Panggil`, `Tugas`, dan `Rentang` berposisi token pertama operan/fungsi/sasaran kiri; `Negasi`/`Tidak` pada `-`/`!`; ekspresi berkurung pada `(`; `Jika`/`Selama`/`Untuk`/`Balik` pada kata kuncinya; `else { .. }` pada `{`. Deklarasi: `Pernyataan::Let` pada `let`; `Fungsi` pada `fn`; `Param` dan `Medan` pada nama; `Struktur`/`Enumerasi`/`Impl` pada `struct`/`enum`/`impl`; `Varian` pada nama. Nama tipe pada anotasi (`let`, parameter, tipe balik, medan, sasaran `impl`) adalah `NamaTipe { nama, pos }` (posisi tokennya). Semua `PartialEq` deklarasi dan `NamaTipe` mengabaikan `pos`; `Enumerasi.varian` kini `Vec<Varian>`.

## Pemeriksa tipe (sebagian diimplementasi)
Sudah ada (langkah 4-7): `Lingkungan`, `periksa_ekspr`, `periksa_blok`, `periksa_program` di `src/pemeriksa.rs` untuk literal, nama, operator, blok, `let`, `if`/`else`, `while`, `for`, rentang, penugasan, panggilan, dan `return`; `periksa_program(&Program) -> Result<(), Kesalahan>` memeriksa seluruh program (nama tipe, `struct`/`enum`, `fn` tingkat atas, lalu `impl`) dan melapor kesalahan pertama. Lingkungan: tumpukan lingkup `nama -> (tipe, ubah)`, tabel fungsi `nama -> (parameter, balik)`, dan himpunan nama tipe pengguna. Selain tabel operator di atas:
- Literal bulat `Int`, desimal `Float`, `true`/`false` `Bool`, string `str`, char `char`. `str` dan `char` hanya mendukung `==`/`!=` pada tipe sama (tanpa `+`, urutan, negasi); nama `struct`/`enum` bernama `str`/`char` bentrok dengan tipe dasar.
- Nama harus sudah didefinisikan: `nama 'x' belum didefinisikan`. Bayangan (`let` nama sama) diperbolehkan.
- `let x [: T] = e`: tipe `x` = tipe `e`; anotasi harus sama dengan tipe `e` dan dikenal (`Tipe::dari_nama`), selain itu `tipe 'Foo' tidak dikenal`.
- `x = e`: `x` harus sudah ada dan `mut` (`'x' tidak dapat diubah; tambahkan 'mut'`, di posisi `x`) dan tipenya sama dengan `e` (beda: kesalahan di posisi `e`); hasil `()`.
- Blok: tipe = tipe nilai akhir bila ada, selain itu `()`; membuka lingkup baru.
- `if c { a } else { b }`: `c` `Bool` (kesalahan di posisi `c`); tipe `a` = tipe `b` (atau salah satu cabang berakhir dengan `return`, sehingga mengambil tipe cabang lainnya); tanpa `else`: `a` harus `()` atau berakhir dengan `return`.
- `while c { .. }`: `c` `Bool`, hasil `()`. `for i in a..b` (atau `a..=b`): `a` dan `b` `Int` (kesalahan di posisi ujung yang salah), `i` bertipe `Int` dan tidak `mut`, hanya terlihat di badan, hasil `()`. `for` hanya berulang pada rentang, dan rentang tidak boleh dipakai di luar `for`.
- `return e`: hanya di dalam fungsi; tipe `e` = tipe balik fungsi (beda: kesalahan di posisi `e`); tanpa nilai: tipe balik harus `()` (kesalahan di posisi `return`). Hasil `return` bertipe `()` (tipe never belum ada).
- Fungsi: tanda tangan semua fungsi dikumpulkan dulu, jadi panggilan boleh mendahului definisi; nama fungsi ganda dan parameter ganda ditolak; tipe parameter dan balik harus dikenal. Tipe badan = tipe balik (tanpa `->`: `()`), kecuali badan berakhir dengan `return` (nilai akhir atau pernyataan terakhir); beda: kesalahan di posisi nilai akhir, selain itu posisi `fn`. Parameter tidak `mut` dan hanya terlihat di badannya.
- Panggilan `f(a, b)`: `f` harus nama fungsi yang ada (di posisi `f`); jumlah argumen sama (di posisi panggilan); tipe tiap argumen = tipe parameter (di posisi argumen); hasil = tipe balik.
- Tipe pengguna: nama `struct` lalu `enum` didaftarkan dulu (urutan antarjenis tidak disimpan di `Program`), jadi tipe boleh dipakai sebelum dideklarasikan. Nama ganda: `tipe 'P' sudah didefinisikan`; nama yang sama dengan tipe dasar (`i32`, ...): `nama tipe 'i32' bentrok dengan tipe dasar`; keduanya di posisi deklarasi yang belakangan. Nama tipe pada parameter, tipe balik, `let`, dan medan diselesaikan: tipe dasar dulu, lalu tipe pengguna, selain itu `tipe 'Q' tidak dikenal` di posisi nama tipe.
- `struct`: nama medan harus unik (`medan 'x' pada struct 'P' ganda`, di posisi medan kedua) dan tipe medan dikenal. `enum`: nama varian unik (`varian 'A' pada enum 'E' ganda`, di posisi varian kedua).
- `impl T { .. }`: `T` harus `struct`/`enum` yang ada (`tipe 'Q' tidak dikenal`, atau `impl hanya untuk struct atau enum, bukan 'i32'`, di posisi `T`). Tiap metode diperiksa seperti fungsi (boleh memanggil fungsi global); nama metode unik per tipe, juga lintas `impl` (`metode 'f' pada impl 'P' sudah didefinisikan`, di posisi `fn` kedua), dan tidak boleh sama dengan varian enum (`metode 'A' bentrok dengan varian enum 'E'`). Semua tanda tangan metode `(tipe, nama) -> (penerima, [param], balik)` dikumpulkan sebelum badan diperiksa, jadi panggilan boleh mendahului definisi. Penerima: parameter pertama `self` tanpa tipe (parser: `'self' hanya boleh menjadi parameter pertama metode di dalam impl`, di posisi `self`); di badan, `self` bertipe tipe `impl` dan tidak `mut`; tidak masuk daftar parameter pada panggilan. Fungsi tanpa `self` = fungsi terkait; `self` tidak ada di badannya.
- Metode: `a.f(x)`: `a` harus bertipe struct/enum (`tipe Int tidak punya metode 'f'`) dan `f` harus metode berpenerima (`struct 'P' tidak punya metode 'f'` / `enum ...`, termasuk bila `f` fungsi terkait), semuanya di posisi `a`; jumlah/tipe argumen seperti fungsi (`metode 'P::f' butuh 1 argumen, diberi 0`, di posisi panggilan; tipe di posisi argumen); hasil = tipe balik. `Tipe::f(x)`: varian enum diprioritaskan; selain itu `f` harus fungsi terkait (tanpa `self`; `metode 'P::f' butuh penerima; panggil sebagai a.f(..)` bila berpenerima); tak ada: `tipe 'P' tidak punya fungsi terkait 'f'`; argumen diperiksa sama.
- `struct`: medan disimpan di tabel `nama -> [(medan, tipe)]` (urutan deklarasi) sebelum badan fungsi diperiksa. Literal struct `P { a: e }`: `P` harus struct (`tipe 'X' tidak dikenal`, `'X' bukan struct`, di posisi literal); tiap medan harus ada (`struct 'P' tidak punya medan 'q'`), tidak ganda (`medan 'a' pada literal struct 'P' ganda`), bertipe sama dengan deklarasi (`nilai medan 'a' bertipe X tidak cocok dengan tipe medan Y`), semuanya di posisi nilai medan; medan yang kurang dilaporkan di posisi literal (`medan 'b' pada literal struct 'P' belum diisi`); hasil `Tipe::Nama(P)`. Akses `a.b`: `a` harus struct (`akses '.' hanya untuk struct, bukan Int`), medan harus ada; tipe = tipe medan; kesalahan di posisi ekspresi akses (ekspresi paling kiri). Penugasan ke `a.b` tetap ditolak parser. 
- `enum`: varian disimpan di tabel `nama -> [(varian, [tipe data])]`. `E::A` (varian tanpa data) bertipe `E`; varian berdata tanpa argumen ditolak (`varian 'E::A' berdata; gunakan 'E::A(..)'`). `E::A(x, y)`: jumlah data sama (`varian 'E::A' butuh 2 data, diberi 1`, di posisi panggilan) dan tiap argumen bertipe sama dengan data (`argumen bertipe X tidak cocok dengan data varian bertipe Y`, di posisi argumen); varian tak ada: `enum 'E' tidak punya varian 'Z'`.
- `match e { pola => badan, .. }`: tipe pola cocok dengan tipe `e` (`pola bertipe Bool tidak cocok dengan nilai bertipe Int`, di posisi pola). Pola: literal `Int`/`Bool`/`str`/`char`, `_`, nama pengikat (bertipe nilai yang dicocokkan, tidak `mut`, hanya berlaku di badan lengannya, tidak boleh ganda dalam satu pola), `E::A` dan `E::A(p, q)` (jumlah dan tipe sub-pola mengikuti data varian; `'P' bukan enum` bila bukan enum). Semua badan non-`return` harus bertipe sama; hasil = tipe itu (`()` bila semua `return` atau tanpa lengan). Kelengkapan rekursif (`pola_baris_lengkap`): memeriksa `Bool`, varian `enum` beserta sub-pola bersarang, serta `_`/pengikat; selain itu `match tidak lengkap: tambahkan cabang '_'`. Lengan yang tak terjangkau belum dideteksi.
- Semua pesan berbahasa Indonesia dan berposisi: `kesalahan di baris B, kolom K: ...`.

## Arsitektur kompiler
Sumber -> lexer -> parser dan AST -> pemeriksa tipe -> IR sederhana -> backend.

## IR (M4, diimplementasi)
`src/ir.rs`: `Ir { jenis: JenisIr, tipe: Tipe }`, pohon ekspresi berketik tanpa posisi, diturunkan dari AST yang sudah lolos pemeriksa. Tipe tiap node dihitung saat turun dengan aturan `src/tipe.rs` dan tipe nama dari `Lingkungan` (hasilnya sama dengan `periksa_ekspr`). `turunkan_ekspr(&Ekspr, &mut Lingkungan) -> Result<Ir, Kesalahan>` mencakup:
- literal `Int`/`Float`/`Bool`/`Str`/`Char`; `Nama` (tipe dari `Lingkungan`; tak ada: `nama 'x' belum didefinisikan`).
- `Negasi`, `Tidak`, `Biner { op, kiri, kanan }` (tipe tak cocok: pesan aturan tipe, di posisi ekspresi).
- `Blok { pernyataan, nilai }`: `PernyataanIr::Let { nama, ubah, nilai }` atau `Ekspresi`; tipe blok = tipe `nilai`, atau `()`; `let` hanya berlaku di blok itu.
- Kontrol alur (langkah 2): `Jika { syarat, maka, lainnya }` (`maka` = `Blok`, `lainnya` = `Blok` atau `Jika` untuk `else if`; tipe = tipe `maka`, tanpa `else` = `()`; syarat bukan `Bool`: `syarat if harus Bool, bukan X`; cabang beda tipe ditolak), `Selama { syarat, badan }`, `Untuk { nama, awal, akhir, termasuk, badan }` (hanya pada rentang; `nama` bertipe `Int` hanya di `badan`), `Tugas { nama, nilai }` (nama harus ada), dan `Balik(Option<..>)`; semuanya selain `Jika` bertipe `()`.
- Panggilan (langkah 3): `Panggil { fungsi, arg }` untuk `f(a, b)` pada fungsi tingkat atas; tipe = tipe balik dari tanda tangan di `Lingkungan`.
- Program (langkah 3): `turunkan(&Program) -> Result<ProgramIr, Kesalahan>` menghasilkan `ProgramIr { struktur: Vec<StrukturIr>, enumerasi: Vec<EnumIr>, fungsi: Vec<FungsiIr>, metode: Vec<MetodeIr> }` dengan `FungsiIr { nama, param: Vec<(String, Tipe)>, balik, badan }` (`badan` = `Blok`; parameter tidak `mut`). Tanda tangan semua fungsi dikumpulkan dulu, jadi panggilan boleh mendahului definisi dan rekursi sah. `impl` diturunkan menjadi `metode` (langkah 6).
- `struct` (langkah 4): `StrukturIr { nama, medan }` (urutan deklarasi) di `ProgramIr.struktur`; `LiteralStruct { nama, medan }` (medan menurut urutan penulisan, yaitu urutan evaluasi; tipe `Tipe::Nama`); `Medan { objek, nama }` untuk `a.b` (tipe = tipe medan). Tipe pengguna sah pada parameter, balik, dan medan; urutan deklarasi `struct` dan fungsi bebas.
- `enum` dan `match` (langkah 5): `EnumIr { nama, varian: Vec<(String, Vec<Tipe>)> }` (urutan deklarasi) di `ProgramIr.enumerasi`; nama `struct`/`enum` didaftarkan dulu, lalu medan dan varian, jadi urutan deklarasi bebas. `Varian { enumerasi, varian, arg }` untuk `E::A` (`arg` kosong) dan `E::A(x, y)` (tipe = `Tipe::Nama(enumerasi)`; enum atau varian tak ada: `tipe 'E' bukan enum` / `enum 'E' tidak punya varian 'Z'`). `Cocok { nilai, lengan: Vec<(PolaIr, Ir)> }` menurut urutan penulisan; tipe = tipe badan lengan (semua sama, beda tipe ditolak berposisi di badan lengan), `()` bila tanpa lengan. `PolaIr`: `Literal(Ir)` (Int/Bool/Str/Char), `Bebas` (`_`), `Ikat(nama)` (bertipe bagian nilai yang dicocokkan, hanya berlaku di badan lengan), `Varian { enumerasi, varian, sub }`. Keluasan `match` sudah diperiksa pemeriksa; IR tidak memeriksanya lagi.
- `impl` (langkah 6): tiap fungsi di `impl T` menjadi `MetodeIr { tipe: "T", penerima, fungsi: FungsiIr }` di `ProgramIr.metode`, menurut urutan penulisan (antar `impl` dan di dalamnya); `fungsi.nama` = nama metode. Bila `penerima`, parameter pertama `fungsi.param` adalah `("self", Tipe::Nama(T))` (tidak `mut`), lalu parameter biasa. Tanda tangan semua metode dikumpulkan dulu (sebelum badan fungsi dan metode), jadi urutan deklarasi bebas dan metode boleh saling memanggil. `PanggilMetode { tipe, metode, arg }` untuk `a.f(x)` (`arg = [a, x]`: penerima menjadi argumen pertama; `a` harus bertipe `struct`/`enum` yang punya metode berpenerima `f`) dan `T::f(y)` (`arg = [y]`; fungsi terkait tanpa penerima; varian enum bernama sama diprioritaskan); tipe = tipe balik. Tipe tak punya metode: `tipe X tidak punya metode 'f'`. Backend memakai `MetodeIr.penerima` dan `tipe` untuk memetakan panggilan ke metode.
Jenis lain (callee selain nama, `a.f`, atau `T::f`; `T::f` tanpa fungsi terkait itu; rentang di luar `for`) ditolak: `ekspresi ini belum dapat diturunkan ke IR` di posisi ekspresi. Keputusan: IR membawa tipe tiap ekspresi (backend tidak menghitung ulang).

## Tahapan backend
Backend awal akan dipilih setelah bentuk IR ditetapkan. JavaScript merupakan backend pertama; backend lain ditambahkan berdasarkan kebutuhan dan tes.

## Backend JavaScript (M5 langkah 1-3, diimplementasi)
`src/js.rs`: `ke_js(&ProgramIr) -> Result<String, Kesalahan>` menghasilkan kode JavaScript:
- `Int` dan `Float` dipetakan ke `number` JS (presisi bulat aman sampai `2^53 - 1`); `/` pada `Int` memakai `Math.trunc(a / b)`.
- `Bool` -> `boolean`, `Str`/`Char` -> `string` JS, `()` -> `undefined`.
- `==`/`!=` dipetakan ke `===`/`!==`; untuk tipe pengguna (`Tipe::Nama`), dipetakan ke helper struktural `_lontar_sama(a, b)` (hanya disertakan bila dipakai).
- `struct` dipetakan ke objek polos `{ medan: nilai, ... }`; akses `a.b` menjadi `a.b`.
- `enum` dipetakan ke objek bertag `{ tag: "Varian", data: [...] }`.
- `match` dipetakan ke rantai `if`/`else if`/`else` dengan pengikatan variabel pola (`let v = _t.data[0];`) dan dukungan pola bersarang.
- `impl` (metode berpenerima `self` dan fungsi terkait) diturunkan menjadi fungsi JS `_m_<Tipe>_<metode>(...)`; panggilan `a.f(x)` dan `T::f(y)` memanggil fungsi tersebut dengan argumen dari IR.
- Blok, `if`/`else`, dan `match` yang dipakai sebagai nilai diturunkan ke pernyataan dengan variabel sementara (`_t0`, `_t1`, ...), bukan IIFE, agar `return` tetap keluar dari fungsi.
- Bayangan `let` dalam lingkup yang sama diganti namanya (`x_0`, ...) agar sah di JS; kata kunci tercadang JS diberi awalan `_js_`.

## Backend Python (M7 langkah 1, diimplementasi)
`src/py.rs`: `ke_py(&ProgramIr) -> Result<String, Kesalahan>` menghasilkan kode Python 3:
- `Int`/`Float`/`Bool`/`Str`/`Char`/`()` -> `int`/`float`/`bool`/`str`/`None`. Pembagian `Int` memakai `_lontar_bagi` (pembulatan menuju nol).
- `struct` -> `dict` (`{"x": ...}`), `enum` -> `tuple` bertag `("Varian", ...)`, sehingga `==`/`!=` bekerja secara struktural.
- `match` -> rantai `if`/`elif`/`else`; `impl` -> `_m_<Tipe>_<metode>(...)`.
- Bayangan `let` di lingkup mana pun diganti namanya agar tidak menimpa variabel lingkup luar.

## Backend C (M7 langkah 2, diimplementasi)
`src/c.rs`: `ke_c(&ProgramIr) -> Result<String, Kesalahan>` menghasilkan kode C99:
- `Int`/`Float`/`Bool`/`str`/`char`/`()` -> `int64_t`/`double`/`bool`/`const char*`/`uint32_t`/`LontarUnit` (tipe balik `void`).
- `struct` -> `typedef struct`; `enum` -> tagged union `{ <Enum>_Tag tag; union { ... } data; }` dengan pengurutan topologi agar tipe pengguna terdefinisi sebelum dipakai.
- `==`/`!=` pada `str` memakai `strcmp`, dan pada `struct`/`enum` memakai `_lontar_eq_<Nama>`.
- `fn main` diturunkan sebagai `lontar_main`, sedangkan `impl` menjadi `_m_<Tipe>_<metode>(...)`.

## CLI (M8 langkah 1, diimplementasi)
`src/kompilasi.rs`: `kompilasi(sumber, Target) -> Result<String, Kesalahan>` menjalankan tokenisasi, `parse_program`, `periksa_program`, `turunkan`, lalu `ke_js`/`ke_py`/`ke_c`. Biner: `lontar` (tanpa argumen mencetak `salam()`), `lontar berkas.lontar [--target js|py|c]` (bawaan `js`) mencetak hasil ke stdout. Kesalahan kompilasi ke stderr sebagai `<berkas>: kesalahan di baris B, kolom K: <pesan>` dengan kode keluar 1; argumen salah, target tak dikenal, atau berkas tak terbaca: pesan ke stderr dengan kode keluar 2.

## Pustaka standar mini (M8 langkah 2, diimplementasi)
`cetak(x)`: fungsi bawaan, satu argumen bertipe `i32`, `f64`/`f32`, `bool`, `str`, atau `char`; mencetak satu baris dan bernilai `()`. Tipe lain atau jumlah argumen salah = kesalahan berposisi; mendefinisikan `fn cetak` ditolak (`'cetak' adalah fungsi bawaan`). Di IR berupa `Panggil { fungsi: "cetak" }` bertipe `()`. Keluaran sama di semua backend: `true`/`false` untuk `bool`. JS `console.log`, Python `print` (bool lewat `"true"`/`"false"`), C `printf`. Format seragam (diputuskan 2026-12-20): `f64` = desimal terpendek yang kembali ke nilai sama, selalu bertitik (`3.0`, `0.1`, `-1.25`), dijamin sama di ketiga backend untuk 1e-4 <= |x| < 1e16 dan 0 (di luar itu, juga `-0.0`, `NaN`, `inf`, bentuk eksponen/hasil bergantung backend); `char` = karakternya sendiri dalam UTF-8. C memakai helper `_lontar_cetak_f64`/`_lontar_cetak_char` yang hanya disisipkan bila dipakai; JS memakai `toFixed(1)` untuk nilai bulat; Python `print` apa adanya.

## Playground WASM (diimplementasi)
`src/wasm.rs` mengekspor C-ABI untuk `wasm32-unknown-unknown` (tanpa dependensi): `lontar_alokasi(n) -> ptr`, `lontar_kompilasi(ptr, n, kode_target) -> ptr` (0 = js, 1 = py, 2 = c), `lontar_bebas(ptr, n)`. Hasil = `[status u8][panjang u32 LE][teks UTF-8]`; status 0 = kode hasil, 1 = pesan kesalahan (format `Kesalahan`, atau target/UTF-8 tidak valid). Pemanggil membebaskan masukan dan hasil dengan `lontar_bebas` (ukuran hasil = 5 + panjang). `playground/lontar.mjs` memuat modul dan menjalankan JS hasil kompilasi (`cetak` ditangkap, batas 1000 baris); `playground/worker.mjs` menjalankannya di Web Worker.

## Verifikasi
Tes tiap tahap dijalankan oleh CI GitHub Actions (`.github/workflows/ci.yml`) pada setiap push ke `main`: `cargo fmt --check`, `cargo build`, `cargo test` pada Rust 1.75.0 dan stable, ditambah job `Playground (WASM)` (build `wasm32-unknown-unknown` dan `playground/uji.mjs` dengan `node`). Fitur dianggap selesai setelah CI hijau.

## Di luar cakupan fondasi
Self-hosting, borrow checker, lifetime, dan pustaka standar luas tidak termasuk tahap awal.
