//! Parser Lontar (M2, M2b): ekspresi (literal angka/string/char, nama, operator,
//! kurung, blok, panggilan fungsi, akses `a.b`, literal struct `P { a: 1 }`, `if`/`else`, `while`, `for x in a..b`, `return`,
//! penugasan `x = e`), pernyataan `let`, dan deklarasi tingkat atas `fn`,
//! `struct`, `enum` (varian tanpa data), `impl`. Tiap `Ekspr` membawa `Posisi`
//! token pertamanya (`(` untuk ekspresi berkurung). Penugasan berasosiasi kanan
//! dan terendah; rentang `a..b`/`a..=b` (tanpa rantai) tepat di atasnya.
//! Presedensi dari terendah: `||`, `&&`, perbandingan, `+ -`, `* / %`,
//! unary (`-`, `!`), panggilan, primer. `(` hanya memulai panggilan jika satu
//! baris dengan token sebelumnya.
//! Titik koma opsional: pernyataan berakhir di `;`, di `}`, atau saat token
//! berikutnya ada di baris lebih baru. Ekspresi terakhir blok tanpa `;` = nilai.

use crate::kesalahan::Kesalahan;
use crate::lexer::{Jenis, Token};

/// `PartialEq` yang membandingkan semua medan terdaftar kecuali `pos`,
/// agar tes AST tidak bergantung posisi.
macro_rules! sama_tanpa_pos {
    ($tipe:ty { $($medan:ident),+ }) => {
        impl PartialEq for $tipe {
            fn eq(&self, lain: &Self) -> bool {
                true $(&& self.$medan == lain.$medan)+
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Tambah,
    Kurang,
    Kali,
    Bagi,
    Sisa,
    Sama,
    BedaDari,
    KurangDari,
    KurangSama,
    LebihDari,
    LebihSama,
    Dan,
    Atau,
}

/// Posisi sumber (mulai dari 1, kolom per karakter, sama dengan lexer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posisi {
    pub baris: usize,
    pub kolom: usize,
}

/// Node ekspresi: `jenis` + posisi token pertamanya. `PartialEq` mengabaikan `pos`.
#[derive(Debug, Clone)]
pub struct Ekspr {
    pub jenis: JenisEkspr,
    pub pos: Posisi,
}

impl Ekspr {
    pub fn baru(jenis: JenisEkspr, pos: Posisi) -> Self {
        Ekspr { jenis, pos }
    }
}

impl PartialEq for Ekspr {
    fn eq(&self, lain: &Self) -> bool {
        self.jenis == lain.jenis
    }
}

fn posisi(t: &Token) -> Posisi {
    Posisi {
        baris: t.baris,
        kolom: t.kolom,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JenisEkspr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Nama(String),
    Str(String),
    Char(char),
    /// `objek.nama` (berantai); `a.b(c)` = `Panggil` pada `Akses`. Posisi = ekspresi paling kiri.
    Akses {
        objek: Box<Ekspr>,
        nama: String,
    },
    /// `Nama { a: e, b: f, }`; posisi = nama.
    LiteralStruct {
        nama: String,
        isi: Vec<(String, Ekspr)>,
    },
    Negasi(Box<Ekspr>),
    Tidak(Box<Ekspr>),
    Panggil {
        fungsi: Box<Ekspr>,
        arg: Vec<Ekspr>,
    },
    Biner {
        op: Op,
        kiri: Box<Ekspr>,
        kanan: Box<Ekspr>,
    },
    Blok(Blok),
    /// `if syarat { .. } [else { .. } | else if ..]`; `lainnya` = `Blok` atau `Jika`.
    Jika {
        syarat: Box<Ekspr>,
        maka: Blok,
        lainnya: Option<Box<Ekspr>>,
    },
    Selama {
        syarat: Box<Ekspr>,
        badan: Blok,
    },
    /// `for nama in iter { .. }`; `iter` biasanya `Rentang`.
    Untuk {
        nama: String,
        iter: Box<Ekspr>,
        badan: Blok,
    },
    /// `awal..akhir` (`termasuk` = false) atau `awal..=akhir` (true); kedua ujung wajib.
    Rentang {
        awal: Box<Ekspr>,
        akhir: Box<Ekspr>,
        termasuk: bool,
    },
    Balik(Option<Box<Ekspr>>),
    /// `Tipe::nama` (varian enum; `E::A(1)` = `Panggil` pada `Jalur`). Posisi = nama tipe.
    Jalur {
        tipe: String,
        nama: String,
    },
    /// `match nilai { pola => badan, .. }`; posisi = token `match`.
    Cocok {
        nilai: Box<Ekspr>,
        lengan: Vec<Lengan>,
    },
    /// `sasaran = nilai`; saat ini sasaran selalu `JenisEkspr::Nama`.
    Tugas {
        sasaran: Box<Ekspr>,
        nilai: Box<Ekspr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blok {
    pub pernyataan: Vec<Pernyataan>,
    /// Ekspresi terakhir tanpa `;` (nilai balik blok), jika ada.
    pub nilai: Option<Box<Ekspr>>,
}

#[derive(Debug, Clone)]
pub enum Pernyataan {
    /// `pos` = token `let`.
    Let {
        nama: String,
        ubah: bool,
        tipe: Option<NamaTipe>,
        nilai: Ekspr,
        pos: Posisi,
    },
    Ekspresi(Ekspr),
}

impl PartialEq for Pernyataan {
    fn eq(&self, lain: &Self) -> bool {
        match (self, lain) {
            (
                Pernyataan::Let {
                    nama: n1,
                    ubah: u1,
                    tipe: t1,
                    nilai: e1,
                    ..
                },
                Pernyataan::Let {
                    nama: n2,
                    ubah: u2,
                    tipe: t2,
                    nilai: e2,
                    ..
                },
            ) => n1 == n2 && u1 == u2 && t1 == t2 && e1 == e2,
            (Pernyataan::Ekspresi(a), Pernyataan::Ekspresi(b)) => a == b,
            _ => false,
        }
    }
}

/// Nama tipe pada anotasi (`i32`, nama `struct`); `pos` = tokennya.
#[derive(Debug, Clone)]
pub struct NamaTipe {
    pub nama: String,
    pub pos: Posisi,
}
sama_tanpa_pos!(NamaTipe { nama });

/// `pos` = nama parameter.
#[derive(Debug, Clone)]
pub struct Param {
    pub nama: String,
    pub tipe: NamaTipe,
    pub pos: Posisi,
}
sama_tanpa_pos!(Param { nama, tipe });

/// `pos` = token `fn`.
#[derive(Debug, Clone)]
pub struct Fungsi {
    pub nama: String,
    /// `true` jika parameter pertama adalah `self` (hanya di `impl`; tidak ada di `param`).
    pub penerima: bool,
    pub param: Vec<Param>,
    pub balik: Option<NamaTipe>,
    pub badan: Blok,
    pub pos: Posisi,
}
sama_tanpa_pos!(Fungsi {
    nama,
    penerima,
    param,
    balik,
    badan
});

/// `pos` = nama medan.
#[derive(Debug, Clone)]
pub struct Medan {
    pub nama: String,
    pub tipe: NamaTipe,
    pub pos: Posisi,
}
sama_tanpa_pos!(Medan { nama, tipe });

/// `pos` = token `struct`.
#[derive(Debug, Clone)]
pub struct Struktur {
    pub nama: String,
    pub medan: Vec<Medan>,
    pub pos: Posisi,
}
sama_tanpa_pos!(Struktur { nama, medan });

/// Pola pada lengan `match`; `pos` = token pertama pola.
#[derive(Debug, Clone)]
pub struct Pola {
    pub jenis: JenisPola,
    pub pos: Posisi,
}
sama_tanpa_pos!(Pola { jenis });

#[derive(Debug, Clone, PartialEq)]
pub enum JenisPola {
    Int(i64),
    Bool(bool),
    Str(String),
    Char(char),
    /// Nama pengikat (`x`).
    Nama(String),
    /// `_` (cocok dengan apa saja, tanpa mengikat).
    Semua,
    /// `Tipe::Varian` atau `Tipe::Varian(p, q)`; `isi` kosong bila tanpa kurung.
    Varian {
        tipe: String,
        nama: String,
        isi: Vec<Pola>,
    },
}

/// Satu lengan `match`: `pola => badan`.
#[derive(Debug, Clone)]
pub struct Lengan {
    pub pola: Pola,
    pub badan: Ekspr,
}
sama_tanpa_pos!(Lengan { pola, badan });

/// Varian `enum`: `A` (tanpa data) atau `A(T, U)` (`data` = tipe tiap data); `pos` = nama varian.
#[derive(Debug, Clone)]
pub struct Varian {
    pub nama: String,
    pub data: Vec<NamaTipe>,
    pub pos: Posisi,
}
sama_tanpa_pos!(Varian { nama, data });

/// `enum` dengan varian tanpa atau dengan data.
/// `pos` = token `enum`.
#[derive(Debug, Clone)]
pub struct Enumerasi {
    pub nama: String,
    pub varian: Vec<Varian>,
    pub pos: Posisi,
}
sama_tanpa_pos!(Enumerasi { nama, varian });

/// `impl Nama { fn .. }`; `untuk` = nama tipe yang dituju; `pos` = token `impl`.
#[derive(Debug, Clone)]
pub struct Impl {
    pub untuk: NamaTipe,
    pub fungsi: Vec<Fungsi>,
    pub pos: Posisi,
}
sama_tanpa_pos!(Impl { untuk, fungsi });

/// Isi berkas, dikelompokkan per jenis deklarasi (urutan antarjenis tidak disimpan).
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub fungsi: Vec<Fungsi>,
    pub struktur: Vec<Struktur>,
    pub enumerasi: Vec<Enumerasi>,
    pub impls: Vec<Impl>,
}

/// Mengurai seluruh berkas: deretan `fn`, `struct`, `enum`, dan `impl` tingkat atas.
pub fn parse_program(token: &[Token]) -> Result<Program, Kesalahan> {
    if token.is_empty() {
        return Err(Kesalahan::baru(
            "diharapkan 'fn', ditemukan akhir berkas",
            1,
            1,
        ));
    }
    let mut p = Parser {
        token,
        pos: 0,
        tanpa_struct: false,
    };
    let mut prog = Program {
        fungsi: Vec::new(),
        struktur: Vec::new(),
        enumerasi: Vec::new(),
        impls: Vec::new(),
    };
    loop {
        let t = p.lihat();
        match t.jenis {
            Jenis::Eof => break,
            Jenis::Fn => prog.fungsi.push(p.fungsi(false)?),
            Jenis::Struct => prog.struktur.push(p.struktur()?),
            Jenis::Enum => prog.enumerasi.push(p.enumerasi()?),
            Jenis::Impl => prog.impls.push(p.impl_blok()?),
            _ => return Err(harapan("'fn', 'struct', 'enum', atau 'impl'", t)),
        }
    }
    Ok(prog)
}

enum Akhir {
    TitikKoma,
    Tutup,
    BarisBaru,
}

/// Mengurai satu ekspresi dari token hasil `tokenisasi`; seluruh token harus habis.
pub fn parse_ekspr(token: &[Token]) -> Result<Ekspr, Kesalahan> {
    if token.is_empty() {
        return Err(Kesalahan::baru(
            "diharapkan ekspresi, ditemukan akhir berkas",
            1,
            1,
        ));
    }
    let mut p = Parser {
        token,
        pos: 0,
        tanpa_struct: false,
    };
    let e = p.ekspr()?;
    let sisa = p.lihat();
    if sisa.jenis != Jenis::Eof {
        return Err(Kesalahan::baru(
            format!(
                "token tidak terduga setelah ekspresi: {}",
                deskripsi(&sisa.jenis)
            ),
            sisa.baris,
            sisa.kolom,
        ));
    }
    Ok(e)
}

struct Parser<'a> {
    token: &'a [Token],
    pos: usize,
    /// Aktif saat mengurai syarat `if`/`while` dan iter `for`: `Nama {` dibaca sebagai blok.
    tanpa_struct: bool,
}

impl<'a> Parser<'a> {
    fn lihat(&self) -> &'a Token {
        let toks: &'a [Token] = self.token;
        &toks[self.pos]
    }

    /// Maju satu token; tidak melewati `Eof` terakhir.
    fn maju(&mut self) {
        if self.pos + 1 < self.token.len() {
            self.pos += 1;
        }
    }

    fn sebelumnya(&self) -> &'a Token {
        let toks: &'a [Token] = self.token;
        &toks[self.pos.saturating_sub(1)]
    }

    fn harap(&mut self, j: Jenis, apa: &str) -> Result<(), Kesalahan> {
        let t = self.lihat();
        if t.jenis != j {
            return Err(harapan(apa, t));
        }
        self.maju();
        Ok(())
    }

    fn ident(&mut self, apa: &str) -> Result<String, Kesalahan> {
        let t = self.lihat();
        match &t.jenis {
            Jenis::Ident(s) => {
                let s = s.clone();
                self.maju();
                Ok(s)
            }
            _ => Err(harapan(apa, t)),
        }
    }

    /// Penutup pernyataan: `;` (dikonsumsi), `}` (tidak dikonsumsi), atau baris baru.
    fn akhir(&mut self) -> Result<Akhir, Kesalahan> {
        let t = self.lihat();
        match t.jenis {
            Jenis::Semi => {
                self.maju();
                Ok(Akhir::TitikKoma)
            }
            Jenis::RBrace => Ok(Akhir::Tutup),
            Jenis::Eof => Ok(Akhir::BarisBaru),
            _ if t.baris > self.sebelumnya().baris => Ok(Akhir::BarisBaru),
            _ => Err(harapan("';' atau baris baru", t)),
        }
    }

    fn nama_tipe(&mut self, apa: &str) -> Result<NamaTipe, Kesalahan> {
        let pos = posisi(self.lihat());
        let nama = self.ident(apa)?;
        Ok(NamaTipe { nama, pos })
    }

    fn fungsi(&mut self, dalam_impl: bool) -> Result<Fungsi, Kesalahan> {
        let pos = posisi(self.lihat());
        self.harap(Jenis::Fn, "'fn'")?;
        let nama = self.ident("nama fungsi")?;
        self.harap(Jenis::LParen, "'('")?;
        let mut param = Vec::new();
        let mut penerima = false;
        while self.lihat().jenis != Jenis::RParen {
            let pos_param = posisi(self.lihat());
            let n = self.ident("nama parameter")?;
            if n == "self" {
                if !dalam_impl || !param.is_empty() || penerima {
                    return Err(Kesalahan::baru(
                        "'self' hanya boleh menjadi parameter pertama metode di dalam impl",
                        pos_param.baris,
                        pos_param.kolom,
                    ));
                }
                penerima = true;
                if self.lihat().jenis == Jenis::Comma {
                    self.maju();
                    continue;
                }
                break;
            }
            self.harap(Jenis::Colon, "':'")?;
            let tipe = self.nama_tipe("nama tipe")?;
            param.push(Param {
                nama: n,
                tipe,
                pos: pos_param,
            });
            if self.lihat().jenis == Jenis::Comma {
                self.maju();
            } else {
                break;
            }
        }
        self.harap(Jenis::RParen, "')'")?;
        let balik = if self.lihat().jenis == Jenis::Arrow {
            self.maju();
            Some(self.nama_tipe("nama tipe")?)
        } else {
            None
        };
        let badan = self.blok()?;
        Ok(Fungsi {
            nama,
            penerima,
            param,
            balik,
            badan,
            pos,
        })
    }

    fn struktur(&mut self) -> Result<Struktur, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `struct`
        let nama = self.ident("nama struct")?;
        self.harap(Jenis::LBrace, "'{'")?;
        let mut medan = Vec::new();
        while self.lihat().jenis != Jenis::RBrace {
            let pos_medan = posisi(self.lihat());
            let n = self.ident("nama medan")?;
            self.harap(Jenis::Colon, "':'")?;
            let tipe = self.nama_tipe("nama tipe")?;
            medan.push(Medan {
                nama: n,
                tipe,
                pos: pos_medan,
            });
            if self.lihat().jenis == Jenis::Comma {
                self.maju();
            } else {
                break;
            }
        }
        self.harap(Jenis::RBrace, "'}'")?;
        Ok(Struktur { nama, medan, pos })
    }

    fn enumerasi(&mut self) -> Result<Enumerasi, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `enum`
        let nama = self.ident("nama enum")?;
        self.harap(Jenis::LBrace, "'{'")?;
        let mut varian = Vec::new();
        while self.lihat().jenis != Jenis::RBrace {
            let pos_varian = posisi(self.lihat());
            let nama_varian = self.ident("nama varian")?;
            let mut data = Vec::new();
            if self.lihat().jenis == Jenis::LParen {
                self.maju();
                loop {
                    data.push(self.nama_tipe("tipe data varian")?);
                    if self.lihat().jenis != Jenis::Comma {
                        break;
                    }
                    self.maju();
                    if self.lihat().jenis == Jenis::RParen {
                        break;
                    }
                }
                self.harap(Jenis::RParen, "')'")?;
            }
            varian.push(Varian {
                nama: nama_varian,
                data,
                pos: pos_varian,
            });
            if self.lihat().jenis == Jenis::Comma {
                self.maju();
            } else {
                break;
            }
        }
        self.harap(Jenis::RBrace, "'}'")?;
        Ok(Enumerasi { nama, varian, pos })
    }

    fn impl_blok(&mut self) -> Result<Impl, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `impl`
        let untuk = self.nama_tipe("nama tipe")?;
        self.harap(Jenis::LBrace, "'{'")?;
        let mut fungsi = Vec::new();
        while self.lihat().jenis != Jenis::RBrace {
            if self.lihat().jenis != Jenis::Fn {
                return Err(harapan("'fn' atau '}'", self.lihat()));
            }
            fungsi.push(self.fungsi(true)?);
        }
        self.maju(); // `}`
        Ok(Impl { untuk, fungsi, pos })
    }

    fn pernyataan_let(&mut self) -> Result<Pernyataan, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `let`
        let ubah = self.lihat().jenis == Jenis::Mut;
        if ubah {
            self.maju();
        }
        let nama = self.ident("nama variabel")?;
        let tipe = if self.lihat().jenis == Jenis::Colon {
            self.maju();
            Some(self.nama_tipe("nama tipe")?)
        } else {
            None
        };
        self.harap(Jenis::Assign, "'='")?;
        let nilai = self.ekspr()?;
        Ok(Pernyataan::Let {
            nama,
            ubah,
            tipe,
            nilai,
            pos,
        })
    }

    /// Ekspresi dengan literal struct dilarang (posisi syarat).
    fn ekspr_tanpa_struct(&mut self) -> Result<Ekspr, Kesalahan> {
        let lama = std::mem::replace(&mut self.tanpa_struct, true);
        let hasil = self.ekspr();
        self.tanpa_struct = lama;
        hasil
    }

    /// Menjalankan `f` dengan literal struct diizinkan lagi (dalam `( )` dan `{ }`).
    fn dengan_struct<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Kesalahan>,
    ) -> Result<T, Kesalahan> {
        let lama = std::mem::replace(&mut self.tanpa_struct, false);
        let hasil = f(self);
        self.tanpa_struct = lama;
        hasil
    }

    fn blok(&mut self) -> Result<Blok, Kesalahan> {
        self.dengan_struct(|p| p.isi_blok())
    }

    fn isi_blok(&mut self) -> Result<Blok, Kesalahan> {
        self.harap(Jenis::LBrace, "'{'")?;
        let mut pernyataan = Vec::new();
        let mut nilai = None;
        loop {
            let t = self.lihat();
            match t.jenis {
                Jenis::RBrace => {
                    self.maju();
                    break;
                }
                Jenis::Eof => {
                    return Err(Kesalahan::baru(
                        "blok tidak ditutup: diharapkan '}', ditemukan akhir berkas",
                        t.baris,
                        t.kolom,
                    ))
                }
                Jenis::Semi => self.maju(),
                Jenis::Let => {
                    let p = self.pernyataan_let()?;
                    self.akhir()?;
                    pernyataan.push(p);
                }
                _ => {
                    let e = self.ekspr()?;
                    match self.akhir()? {
                        Akhir::Tutup => nilai = Some(Box::new(e)),
                        _ => pernyataan.push(Pernyataan::Ekspresi(e)),
                    }
                }
            }
        }
        Ok(Blok { pernyataan, nilai })
    }

    fn ekspr(&mut self) -> Result<Ekspr, Kesalahan> {
        if self.lihat().jenis == Jenis::Return {
            return self.balik();
        }
        let awal = self.lihat();
        let kiri = self.rentang()?;
        if self.lihat().jenis != Jenis::Assign {
            return Ok(kiri);
        }
        if !matches!(kiri.jenis, JenisEkspr::Nama(_)) {
            return Err(Kesalahan::baru(
                "sasaran penugasan harus berupa nama",
                awal.baris,
                awal.kolom,
            ));
        }
        self.maju();
        let nilai = self.ekspr()?;
        let pos = kiri.pos;
        Ok(Ekspr::baru(
            JenisEkspr::Tugas {
                sasaran: Box::new(kiri),
                nilai: Box::new(nilai),
            },
            pos,
        ))
    }

    /// `a..b` atau `a..=b`; tidak bisa dirantai (`a..b..c` ditolak oleh pemanggil).
    fn rentang(&mut self) -> Result<Ekspr, Kesalahan> {
        let awal = self.atau()?;
        let termasuk = match self.lihat().jenis {
            Jenis::DotDot => false,
            Jenis::DotDotEq => true,
            _ => return Ok(awal),
        };
        self.maju();
        let akhir = self.atau()?;
        let pos = awal.pos;
        Ok(Ekspr::baru(
            JenisEkspr::Rentang {
                awal: Box::new(awal),
                akhir: Box::new(akhir),
                termasuk,
            },
            pos,
        ))
    }

    fn untuk(&mut self) -> Result<Ekspr, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `for`
        let nama = self.ident("nama variabel")?;
        self.harap(Jenis::In, "'in'")?;
        let iter = Box::new(self.ekspr_tanpa_struct()?);
        let badan = self.blok()?;
        Ok(Ekspr::baru(JenisEkspr::Untuk { nama, iter, badan }, pos))
    }

    /// `return [e]`: nilai dilewati jika token berikutnya `;`, `}`, `)`, `,`,
    /// akhir berkas, atau ada di baris lain.
    fn balik(&mut self) -> Result<Ekspr, Kesalahan> {
        let kata = self.lihat();
        self.maju();
        let t = self.lihat();
        let ada = t.baris == kata.baris
            && !matches!(
                t.jenis,
                Jenis::Semi | Jenis::RBrace | Jenis::RParen | Jenis::Comma | Jenis::Eof
            );
        let nilai = if ada {
            Some(Box::new(self.ekspr()?))
        } else {
            None
        };
        Ok(Ekspr::baru(JenisEkspr::Balik(nilai), posisi(kata)))
    }

    fn jika(&mut self) -> Result<Ekspr, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `if`
        let syarat = Box::new(self.ekspr_tanpa_struct()?);
        let maka = self.blok()?;
        let lainnya = if self.lihat().jenis == Jenis::Else {
            self.maju();
            if self.lihat().jenis == Jenis::If {
                Some(Box::new(self.jika()?))
            } else {
                let pos_blok = posisi(self.lihat());
                let b = self.blok()?;
                Some(Box::new(Ekspr::baru(JenisEkspr::Blok(b), pos_blok)))
            }
        } else {
            None
        };
        Ok(Ekspr::baru(
            JenisEkspr::Jika {
                syarat,
                maka,
                lainnya,
            },
            pos,
        ))
    }

    fn selama(&mut self) -> Result<Ekspr, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `while`
        let syarat = Box::new(self.ekspr_tanpa_struct()?);
        let badan = self.blok()?;
        Ok(Ekspr::baru(JenisEkspr::Selama { syarat, badan }, pos))
    }

    fn atau(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut kiri = self.dan()?;
        while self.lihat().jenis == Jenis::OrOr {
            self.maju();
            let kanan = self.dan()?;
            kiri = biner(Op::Atau, kiri, kanan);
        }
        Ok(kiri)
    }

    fn dan(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut kiri = self.banding()?;
        while self.lihat().jenis == Jenis::AndAnd {
            self.maju();
            let kanan = self.banding()?;
            kiri = biner(Op::Dan, kiri, kanan);
        }
        Ok(kiri)
    }

    fn banding(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut kiri = self.tambah()?;
        while let Some(op) = op_banding(&self.lihat().jenis) {
            self.maju();
            let kanan = self.tambah()?;
            kiri = biner(op, kiri, kanan);
        }
        Ok(kiri)
    }

    fn tambah(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut kiri = self.kali()?;
        while let Some(op) = op_tambah(&self.lihat().jenis) {
            self.maju();
            let kanan = self.kali()?;
            kiri = biner(op, kiri, kanan);
        }
        Ok(kiri)
    }

    fn kali(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut kiri = self.unary()?;
        while let Some(op) = op_kali(&self.lihat().jenis) {
            self.maju();
            let kanan = self.unary()?;
            kiri = biner(op, kiri, kanan);
        }
        Ok(kiri)
    }

    fn unary(&mut self) -> Result<Ekspr, Kesalahan> {
        let t = self.lihat();
        if t.jenis == Jenis::Minus {
            self.maju();
            let e = self.unary()?;
            return Ok(Ekspr::baru(JenisEkspr::Negasi(Box::new(e)), posisi(t)));
        }
        if t.jenis == Jenis::Bang {
            self.maju();
            let e = self.unary()?;
            return Ok(Ekspr::baru(JenisEkspr::Tidak(Box::new(e)), posisi(t)));
        }
        self.panggilan()
    }

    /// Postfix: panggilan `(..)` (harus satu baris dengan token sebelumnya) dan
    /// akses `.nama` (boleh di baris baru, seperti operator biner).
    fn panggilan(&mut self) -> Result<Ekspr, Kesalahan> {
        let mut e = self.primer()?;
        let pos = e.pos;
        loop {
            let t = self.lihat();
            if t.jenis == Jenis::LParen && t.baris == self.sebelumnya().baris {
                self.maju();
                let mut arg = Vec::new();
                while self.lihat().jenis != Jenis::RParen {
                    arg.push(self.dengan_struct(|p| p.ekspr())?);
                    if self.lihat().jenis == Jenis::Comma {
                        self.maju();
                    } else {
                        break;
                    }
                }
                self.harap(Jenis::RParen, "')'")?;
                e = Ekspr::baru(
                    JenisEkspr::Panggil {
                        fungsi: Box::new(e),
                        arg,
                    },
                    pos,
                );
            } else if t.jenis == Jenis::Dot {
                self.maju();
                let nama = self.ident("nama anggota")?;
                e = Ekspr::baru(
                    JenisEkspr::Akses {
                        objek: Box::new(e),
                        nama,
                    },
                    pos,
                );
            } else {
                return Ok(e);
            }
        }
    }

    /// `Nama {` di baris yang sama lalu `}` atau `ident :`, di luar posisi syarat.
    fn awal_literal_struct(&self) -> bool {
        if self.tanpa_struct {
            return false;
        }
        let nama = self.lihat();
        let di = |i: usize| self.token.get(self.pos + i);
        match (di(1), di(2), di(3)) {
            (Some(buka), Some(b), c) if buka.jenis == Jenis::LBrace && buka.baris == nama.baris => {
                match (&b.jenis, c) {
                    (Jenis::RBrace, _) => true,
                    (Jenis::Ident(_), Some(c)) => c.jenis == Jenis::Colon,
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn literal_struct(&mut self) -> Result<Ekspr, Kesalahan> {
        let pos = posisi(self.lihat());
        let nama = self.ident("nama struct")?;
        self.maju(); // `{`
        let mut isi = Vec::new();
        self.dengan_struct(|p| {
            while p.lihat().jenis != Jenis::RBrace {
                let medan = p.ident("nama medan")?;
                p.harap(Jenis::Colon, "':'")?;
                isi.push((medan, p.ekspr()?));
                if p.lihat().jenis == Jenis::Comma {
                    p.maju();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.harap(Jenis::RBrace, "'}'")?;
        Ok(Ekspr::baru(JenisEkspr::LiteralStruct { nama, isi }, pos))
    }

    /// Pola lengan `match`: literal (`-1` boleh), `_`, nama pengikat, `Tipe::Varian[(pola, ..)]`.
    fn pola(&mut self) -> Result<Pola, Kesalahan> {
        let t = self.lihat();
        let pos = posisi(t);
        let jenis = match &t.jenis {
            Jenis::Int(n) => JenisPola::Int(*n),
            Jenis::True => JenisPola::Bool(true),
            Jenis::False => JenisPola::Bool(false),
            Jenis::Str(s) => JenisPola::Str(s.clone()),
            Jenis::Char(c) => JenisPola::Char(*c),
            Jenis::Minus => {
                self.maju();
                let Jenis::Int(n) = self.lihat().jenis else {
                    return Err(harapan(
                        "bilangan bulat setelah '-' pada pola",
                        self.lihat(),
                    ));
                };
                JenisPola::Int(-n)
            }
            Jenis::Ident(s) if self.token_ke(1) == Some(&Jenis::ColonColon) => {
                self.maju();
                self.maju();
                let nama = self.ident("nama varian setelah '::'")?;
                let mut isi = Vec::new();
                if self.lihat().jenis == Jenis::LParen {
                    self.maju();
                    loop {
                        isi.push(self.pola()?);
                        if self.lihat().jenis != Jenis::Comma {
                            break;
                        }
                        self.maju();
                        if self.lihat().jenis == Jenis::RParen {
                            break;
                        }
                    }
                    self.harap(Jenis::RParen, "')'")?;
                }
                return Ok(Pola {
                    jenis: JenisPola::Varian {
                        tipe: s.clone(),
                        nama,
                        isi,
                    },
                    pos,
                });
            }
            Jenis::Ident(s) if s == "_" => JenisPola::Semua,
            Jenis::Ident(s) => JenisPola::Nama(s.clone()),
            _ => return Err(harapan("pola", t)),
        };
        self.maju();
        Ok(Pola { jenis, pos })
    }

    /// `match nilai { pola => badan, .. }`; koma opsional setelah badan berupa blok.
    fn pencocokan(&mut self) -> Result<Ekspr, Kesalahan> {
        let pos = posisi(self.lihat());
        self.maju(); // `match`
        let nilai = Box::new(self.ekspr_tanpa_struct()?);
        self.harap(Jenis::LBrace, "'{'")?;
        let mut lengan = Vec::new();
        self.dengan_struct(|p| {
            while p.lihat().jenis != Jenis::RBrace {
                let pola = p.pola()?;
                p.harap(Jenis::FatArrow, "'=>'")?;
                let badan = if p.lihat().jenis == Jenis::LBrace {
                    let pos_blok = posisi(p.lihat());
                    Ekspr::baru(JenisEkspr::Blok(p.isi_blok()?), pos_blok)
                } else {
                    p.ekspr()?
                };
                let seperti_blok = matches!(
                    badan.jenis,
                    JenisEkspr::Blok(_)
                        | JenisEkspr::Jika { .. }
                        | JenisEkspr::Selama { .. }
                        | JenisEkspr::Untuk { .. }
                        | JenisEkspr::Cocok { .. }
                );
                lengan.push(Lengan { pola, badan });
                if p.lihat().jenis == Jenis::Comma {
                    p.maju();
                } else if p.lihat().jenis != Jenis::RBrace && !seperti_blok {
                    return Err(harapan("',' atau '}'", p.lihat()));
                }
            }
            Ok(())
        })?;
        self.harap(Jenis::RBrace, "'}'")?;
        Ok(Ekspr::baru(JenisEkspr::Cocok { nilai, lengan }, pos))
    }

    /// Jenis token `n` posisi di depan (`0` = token sekarang); `None` melewati akhir.
    fn token_ke(&self, n: usize) -> Option<&'a Jenis> {
        let toks: &'a [Token] = self.token;
        toks.get(self.pos + n).map(|t| &t.jenis)
    }

    fn primer(&mut self) -> Result<Ekspr, Kesalahan> {
        let t = self.lihat();
        let pos = posisi(t);
        let jenis = match &t.jenis {
            Jenis::Int(n) => JenisEkspr::Int(*n),
            Jenis::Float(f) => JenisEkspr::Float(*f),
            Jenis::True => JenisEkspr::Bool(true),
            Jenis::False => JenisEkspr::Bool(false),
            Jenis::Str(s) => JenisEkspr::Str(s.clone()),
            Jenis::Char(c) => JenisEkspr::Char(*c),
            Jenis::Match => return self.pencocokan(),
            Jenis::Ident(s) if self.token_ke(1) == Some(&Jenis::ColonColon) => {
                let tipe = s.clone();
                self.maju();
                self.maju();
                let nama = self.ident("nama varian setelah '::'")?;
                return Ok(Ekspr::baru(JenisEkspr::Jalur { tipe, nama }, pos));
            }
            Jenis::Ident(_) if self.awal_literal_struct() => return self.literal_struct(),
            Jenis::Ident(s) => JenisEkspr::Nama(s.clone()),
            Jenis::LBrace => {
                let b = self.blok()?;
                return Ok(Ekspr::baru(JenisEkspr::Blok(b), pos));
            }
            Jenis::If => return self.jika(),
            Jenis::While => return self.selama(),
            Jenis::For => return self.untuk(),
            Jenis::LParen => {
                self.maju();
                let mut e = self.dengan_struct(|p| p.ekspr())?;
                let tutup = self.lihat();
                if tutup.jenis != Jenis::RParen {
                    return Err(Kesalahan::baru(
                        format!("diharapkan ')', ditemukan {}", deskripsi(&tutup.jenis)),
                        tutup.baris,
                        tutup.kolom,
                    ));
                }
                self.maju();
                e.pos = pos;
                return Ok(e);
            }
            _ => {
                return Err(Kesalahan::baru(
                    format!("diharapkan ekspresi, ditemukan {}", deskripsi(&t.jenis)),
                    t.baris,
                    t.kolom,
                ))
            }
        };
        self.maju();
        Ok(Ekspr::baru(jenis, pos))
    }
}

fn biner(op: Op, kiri: Ekspr, kanan: Ekspr) -> Ekspr {
    let pos = kiri.pos;
    Ekspr::baru(
        JenisEkspr::Biner {
            op,
            kiri: Box::new(kiri),
            kanan: Box::new(kanan),
        },
        pos,
    )
}

fn op_banding(j: &Jenis) -> Option<Op> {
    match j {
        Jenis::EqEq => Some(Op::Sama),
        Jenis::NotEq => Some(Op::BedaDari),
        Jenis::Lt => Some(Op::KurangDari),
        Jenis::LtEq => Some(Op::KurangSama),
        Jenis::Gt => Some(Op::LebihDari),
        Jenis::GtEq => Some(Op::LebihSama),
        _ => None,
    }
}

fn op_tambah(j: &Jenis) -> Option<Op> {
    match j {
        Jenis::Plus => Some(Op::Tambah),
        Jenis::Minus => Some(Op::Kurang),
        _ => None,
    }
}

fn op_kali(j: &Jenis) -> Option<Op> {
    match j {
        Jenis::Star => Some(Op::Kali),
        Jenis::Slash => Some(Op::Bagi),
        Jenis::Percent => Some(Op::Sisa),
        _ => None,
    }
}

fn harapan(apa: &str, t: &Token) -> Kesalahan {
    Kesalahan::baru(
        format!("diharapkan {}, ditemukan {}", apa, deskripsi(&t.jenis)),
        t.baris,
        t.kolom,
    )
}

fn deskripsi(j: &Jenis) -> String {
    match j {
        Jenis::AndAnd => "'&&'".to_string(),
        Jenis::OrOr => "'||'".to_string(),
        Jenis::Bang => "'!'".to_string(),
        Jenis::Semi => "';'".to_string(),
        Jenis::LBrace => "'{'".to_string(),
        Jenis::RBrace => "'}'".to_string(),
        Jenis::LParen => "'('".to_string(),
        Jenis::RParen => "')'".to_string(),
        Jenis::Colon => "':'".to_string(),
        Jenis::Comma => "','".to_string(),
        Jenis::Assign => "'='".to_string(),
        Jenis::Arrow => "'->'".to_string(),
        Jenis::Fn => "'fn'".to_string(),
        Jenis::Let => "'let'".to_string(),
        Jenis::If => "'if'".to_string(),
        Jenis::Else => "'else'".to_string(),
        Jenis::While => "'while'".to_string(),
        Jenis::Return => "'return'".to_string(),
        Jenis::For => "'for'".to_string(),
        Jenis::Struct => "'struct'".to_string(),
        Jenis::Enum => "'enum'".to_string(),
        Jenis::Impl => "'impl'".to_string(),
        Jenis::In => "'in'".to_string(),
        Jenis::DotDot => "'..'".to_string(),
        Jenis::DotDotEq => "'..='".to_string(),
        Jenis::Dot => "'.'".to_string(),
        Jenis::Str(s) => format!("string \"{}\"", s),
        Jenis::Char(c) => format!("char '{}'", c),
        Jenis::Int(n) => format!("angka '{}'", n),
        Jenis::Float(f) => format!("angka '{}'", f),
        Jenis::Ident(s) => format!("nama '{}'", s),
        Jenis::Eof => "akhir berkas".to_string(),
        _ => "token tidak terduga".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenisasi;

    fn ekspr(jenis: JenisEkspr) -> Ekspr {
        Ekspr::baru(jenis, Posisi { baris: 0, kolom: 0 })
    }

    fn parse(s: &str) -> Result<Ekspr, Kesalahan> {
        let t = tokenisasi(s)?;
        parse_ekspr(&t)
    }

    fn nama(s: &str) -> Ekspr {
        ekspr(JenisEkspr::Nama(s.to_string()))
    }

    fn int(n: i64) -> Ekspr {
        ekspr(JenisEkspr::Int(n))
    }

    #[test]
    fn angka_tunggal() {
        assert_eq!(parse("42").unwrap(), int(42));
    }

    #[test]
    fn kali_lebih_kuat_dari_tambah() {
        assert_eq!(
            parse("1 + 2 * 3").unwrap(),
            biner(Op::Tambah, int(1), biner(Op::Kali, int(2), int(3)))
        );
    }

    #[test]
    fn kurang_asosiatif_kiri() {
        assert_eq!(
            parse("10 - 4 - 3").unwrap(),
            biner(Op::Kurang, biner(Op::Kurang, int(10), int(4)), int(3))
        );
    }

    #[test]
    fn kurung_mengubah_urutan() {
        assert_eq!(
            parse("(1 + 2) * 3").unwrap(),
            biner(Op::Kali, biner(Op::Tambah, int(1), int(2)), int(3))
        );
    }

    #[test]
    fn negasi_unary_lebih_kuat_dari_kali() {
        assert_eq!(
            parse("-x * 2").unwrap(),
            biner(
                Op::Kali,
                ekspr(JenisEkspr::Negasi(Box::new(nama("x")))),
                int(2)
            )
        );
    }

    #[test]
    fn perbandingan_paling_rendah() {
        assert_eq!(
            parse("a + 1 == b * 2").unwrap(),
            biner(
                Op::Sama,
                biner(Op::Tambah, nama("a"), int(1)),
                biner(Op::Kali, nama("b"), int(2))
            )
        );
    }

    #[test]
    fn literal_float_dan_bool() {
        assert_eq!(parse("2.5").unwrap(), ekspr(JenisEkspr::Float(2.5)));
        assert_eq!(parse("true").unwrap(), ekspr(JenisEkspr::Bool(true)));
    }

    #[test]
    fn kurung_tidak_tertutup_ditolak() {
        let e = parse("(1 + 2").unwrap_err();
        assert!(e.pesan.contains("diharapkan ')'"), "{}", e);
        assert_eq!((e.baris, e.kolom), (1, 7));
    }

    #[test]
    fn token_sisa_ditolak() {
        let e = parse("1 2").unwrap_err();
        assert!(e.pesan.contains("setelah ekspresi"), "{}", e);
        assert_eq!(e.kolom, 3);
    }

    #[test]
    fn ekspresi_kosong_ditolak() {
        let e = parse("").unwrap_err();
        assert!(e.pesan.contains("diharapkan ekspresi"), "{}", e);
    }

    fn prog(s: &str) -> Result<Program, Kesalahan> {
        let t = tokenisasi(s)?;
        parse_program(&t)
    }

    /// Mengurai `isi` sebagai badan `fn f() { isi }` lalu mengembalikan bloknya.
    fn badan(isi: &str) -> Result<Blok, Kesalahan> {
        let mut p = prog(&format!("fn f() {{ {} }}", isi))?;
        Ok(p.fungsi.remove(0).badan)
    }

    fn p0() -> Posisi {
        Posisi { baris: 0, kolom: 0 }
    }

    fn tn(x: &str) -> NamaTipe {
        NamaTipe {
            nama: x.to_string(),
            pos: p0(),
        }
    }

    fn s(x: &str) -> String {
        x.to_string()
    }

    #[test]
    fn let_sederhana() {
        let b = badan("let x = 1 + 2").unwrap();
        assert_eq!(
            b.pernyataan,
            vec![Pernyataan::Let {
                nama: s("x"),
                ubah: false,
                tipe: None,
                nilai: biner(Op::Tambah, int(1), int(2)),
                pos: p0(),
            }]
        );
        assert_eq!(b.nilai, None);
    }

    #[test]
    fn let_mut_dengan_tipe() {
        let b = badan("let mut n: i32 = 5;").unwrap();
        assert_eq!(
            b.pernyataan,
            vec![Pernyataan::Let {
                nama: s("n"),
                ubah: true,
                tipe: Some(tn("i32")),
                nilai: int(5),
                pos: p0(),
            }]
        );
    }

    #[test]
    fn titik_koma_opsional_antar_baris() {
        let b = badan("let a = 1\nlet b = a\nb").unwrap();
        assert_eq!(b.pernyataan.len(), 2);
        assert_eq!(b.nilai, Some(Box::new(nama("b"))));
    }

    #[test]
    fn ekspresi_terakhir_jadi_nilai_blok() {
        let b = badan("1; 2").unwrap();
        assert_eq!(b.pernyataan, vec![Pernyataan::Ekspresi(int(1))]);
        assert_eq!(b.nilai, Some(Box::new(int(2))));
    }

    #[test]
    fn titik_koma_di_akhir_membuang_nilai() {
        let b = badan("a;").unwrap();
        assert_eq!(b.pernyataan, vec![Pernyataan::Ekspresi(nama("a"))]);
        assert_eq!(b.nilai, None);
    }

    #[test]
    fn dua_pernyataan_satu_baris_tanpa_pemisah_ditolak() {
        let e = badan("let a = 1 let b = 2").unwrap_err();
        assert!(e.pesan.contains("';' atau baris baru"), "{}", e);
        assert_eq!((e.baris, e.kolom), (1, 20));
    }

    #[test]
    fn blok_sebagai_ekspresi() {
        assert_eq!(
            parse("{ 1 }").unwrap(),
            ekspr(JenisEkspr::Blok(Blok {
                pernyataan: vec![],
                nilai: Some(Box::new(int(1))),
            }))
        );
    }

    #[test]
    fn fn_lengkap() {
        let p = prog("fn tambah(a: i32, b: i32) -> i32 { a + b }").unwrap();
        assert_eq!(
            p.fungsi,
            vec![Fungsi {
                nama: s("tambah"),
                penerima: false,
                param: vec![
                    Param {
                        nama: s("a"),
                        tipe: tn("i32"),
                        pos: p0(),
                    },
                    Param {
                        nama: s("b"),
                        tipe: tn("i32"),
                        pos: p0(),
                    },
                ],
                balik: Some(tn("i32")),
                pos: p0(),
                badan: Blok {
                    pernyataan: vec![],
                    nilai: Some(Box::new(biner(Op::Tambah, nama("a"), nama("b")))),
                },
            }]
        );
    }

    #[test]
    fn fn_tanpa_tipe_balik_dan_koma_akhir() {
        let p = prog("fn f(a: i32,) {}").unwrap();
        assert_eq!(p.fungsi[0].param.len(), 1);
        assert_eq!(p.fungsi[0].balik, None);
    }

    #[test]
    fn beberapa_fungsi_berurutan() {
        let p = prog("fn a() {}\nfn b() {}").unwrap();
        assert_eq!(p.fungsi.len(), 2);
        assert_eq!(p.fungsi[1].nama, "b");
    }

    #[test]
    fn blok_tidak_ditutup_ditolak() {
        let e = prog("fn f() { 1").unwrap_err();
        assert!(e.pesan.contains("blok tidak ditutup"), "{}", e);
    }

    #[test]
    fn tingkat_atas_selain_fn_ditolak() {
        let e = prog("let x = 1").unwrap_err();
        assert!(e.pesan.contains("diharapkan 'fn'"), "{}", e);
        assert_eq!((e.baris, e.kolom), (1, 1));
    }

    #[test]
    fn let_tanpa_nilai_ditolak() {
        let e = badan("let x").unwrap_err();
        assert!(e.pesan.contains("diharapkan '='"), "{}", e);
    }

    #[test]
    fn param_tanpa_tipe_ditolak() {
        let e = prog("fn f(a) {}").unwrap_err();
        assert!(e.pesan.contains("diharapkan ':'"), "{}", e);
    }

    fn tidak(e: Ekspr) -> Ekspr {
        ekspr(JenisEkspr::Tidak(Box::new(e)))
    }

    fn panggil(f: Ekspr, arg: Vec<Ekspr>) -> Ekspr {
        ekspr(JenisEkspr::Panggil {
            fungsi: Box::new(f),
            arg,
        })
    }

    #[test]
    fn dan_lebih_kuat_dari_atau() {
        assert_eq!(
            parse("a || b && c").unwrap(),
            biner(Op::Atau, nama("a"), biner(Op::Dan, nama("b"), nama("c")))
        );
    }

    #[test]
    fn perbandingan_lebih_kuat_dari_dan() {
        assert_eq!(
            parse("a < 1 && b").unwrap(),
            biner(Op::Dan, biner(Op::KurangDari, nama("a"), int(1)), nama("b"))
        );
    }

    #[test]
    fn tidak_unary_dan_bersarang() {
        assert_eq!(
            parse("!a && b").unwrap(),
            biner(Op::Dan, tidak(nama("a")), nama("b"))
        );
        assert_eq!(parse("!!x").unwrap(), tidak(tidak(nama("x"))));
    }

    #[test]
    fn panggilan_tanpa_dan_dengan_argumen() {
        assert_eq!(parse("f()").unwrap(), panggil(nama("f"), vec![]));
        assert_eq!(
            parse("f(1, a + 2,)").unwrap(),
            panggil(
                nama("f"),
                vec![int(1), biner(Op::Tambah, nama("a"), int(2))]
            )
        );
    }

    #[test]
    fn panggilan_bersarang_dan_berantai() {
        assert_eq!(
            parse("f(g(1))").unwrap(),
            panggil(nama("f"), vec![panggil(nama("g"), vec![int(1)])])
        );
        assert_eq!(
            parse("f(1)(2)").unwrap(),
            panggil(panggil(nama("f"), vec![int(1)]), vec![int(2)])
        );
    }

    #[test]
    fn panggilan_lebih_kuat_dari_negasi() {
        assert_eq!(
            parse("-f(1)").unwrap(),
            ekspr(JenisEkspr::Negasi(Box::new(panggil(
                nama("f"),
                vec![int(1)]
            ))))
        );
    }

    #[test]
    fn kurung_di_baris_baru_bukan_panggilan() {
        let b = badan("a\n(b)").unwrap();
        assert_eq!(b.pernyataan, vec![Pernyataan::Ekspresi(nama("a"))]);
        assert_eq!(b.nilai, Some(Box::new(nama("b"))));
    }

    #[test]
    fn argumen_tidak_tertutup_ditolak() {
        let e = parse("f(1").unwrap_err();
        assert!(e.pesan.contains("diharapkan ')'"), "{}", e);
        assert_eq!((e.baris, e.kolom), (1, 4));
    }

    fn blok_nilai(e: Ekspr) -> Blok {
        Blok {
            pernyataan: vec![],
            nilai: Some(Box::new(e)),
        }
    }

    fn kosong() -> Blok {
        Blok {
            pernyataan: vec![],
            nilai: None,
        }
    }

    #[test]
    fn jika_tanpa_else() {
        assert_eq!(
            parse("if a { 1 }").unwrap(),
            ekspr(JenisEkspr::Jika {
                syarat: Box::new(nama("a")),
                maka: blok_nilai(int(1)),
                lainnya: None,
            })
        );
    }

    #[test]
    fn jika_dengan_else_dan_syarat_majemuk() {
        assert_eq!(
            parse("if a < 1 && b { 1 } else { 2 }").unwrap(),
            ekspr(JenisEkspr::Jika {
                syarat: Box::new(biner(
                    Op::Dan,
                    biner(Op::KurangDari, nama("a"), int(1)),
                    nama("b")
                )),
                maka: blok_nilai(int(1)),
                lainnya: Some(Box::new(ekspr(JenisEkspr::Blok(blok_nilai(int(2)))))),
            })
        );
    }

    #[test]
    fn else_if_berantai() {
        let e = parse("if a { 1 } else if b { 2 } else { 3 }").unwrap();
        let Ekspr {
            jenis: JenisEkspr::Jika { lainnya, .. },
            ..
        } = e
        else {
            panic!("diharapkan Jika");
        };
        assert_eq!(
            *lainnya.unwrap(),
            ekspr(JenisEkspr::Jika {
                syarat: Box::new(nama("b")),
                maka: blok_nilai(int(2)),
                lainnya: Some(Box::new(ekspr(JenisEkspr::Blok(blok_nilai(int(3)))))),
            })
        );
    }

    #[test]
    fn else_di_baris_baru_tetap_menyambung() {
        let e = parse("if a { 1 }\nelse { 2 }").unwrap();
        assert!(matches!(
            e,
            Ekspr {
                jenis: JenisEkspr::Jika {
                    lainnya: Some(_),
                    ..
                },
                ..
            }
        ));
    }

    #[test]
    fn jika_sebagai_nilai_let_dan_blok() {
        let b = badan("let x = if a { 1 } else { 2 }\nx").unwrap();
        assert!(matches!(
            &b.pernyataan[0],
            Pernyataan::Let {
                nilai: Ekspr {
                    jenis: JenisEkspr::Jika { .. },
                    ..
                },
                ..
            }
        ));
        let b = badan("if a { 1 } else { 2 }").unwrap();
        assert!(matches!(
            b.nilai.as_deref(),
            Some(Ekspr {
                jenis: JenisEkspr::Jika { .. },
                ..
            })
        ));
    }

    #[test]
    fn jika_pernyataan_tanpa_titik_koma_lalu_baris_baru() {
        let b = badan("if a { f() }\nlet y = 1\ny").unwrap();
        assert_eq!(b.pernyataan.len(), 2);
        assert_eq!(b.nilai.as_deref(), Some(&nama("y")));
    }

    #[test]
    fn selama_dengan_badan() {
        assert_eq!(
            parse("while i < 3 { i = i + 1 }").unwrap(),
            ekspr(JenisEkspr::Selama {
                syarat: Box::new(biner(Op::KurangDari, nama("i"), int(3))),
                badan: blok_nilai(ekspr(JenisEkspr::Tugas {
                    sasaran: Box::new(nama("i")),
                    nilai: Box::new(biner(Op::Tambah, nama("i"), int(1))),
                })),
            })
        );
    }

    #[test]
    fn balik_dengan_dan_tanpa_nilai() {
        assert_eq!(
            parse("return a + 1").unwrap(),
            ekspr(JenisEkspr::Balik(Some(Box::new(biner(
                Op::Tambah,
                nama("a"),
                int(1)
            )))))
        );
        assert_eq!(parse("return").unwrap(), ekspr(JenisEkspr::Balik(None)));
        let b = badan("return;\nreturn\n1").unwrap();
        assert_eq!(b.pernyataan.len(), 2);
        assert_eq!(
            b.pernyataan[0],
            Pernyataan::Ekspresi(ekspr(JenisEkspr::Balik(None)))
        );
        assert_eq!(
            b.pernyataan[1],
            Pernyataan::Ekspresi(ekspr(JenisEkspr::Balik(None)))
        );
        assert_eq!(b.nilai.as_deref(), Some(&int(1)));
    }

    #[test]
    fn balik_di_dalam_jika_menjadi_nilai_blok() {
        let b = badan("if a { return 1 }").unwrap();
        let Some(Ekspr {
            jenis: JenisEkspr::Jika { maka, .. },
            ..
        }) = b.nilai.as_deref()
        else {
            panic!("diharapkan Jika");
        };
        assert_eq!(
            maka.nilai.as_deref(),
            Some(&ekspr(JenisEkspr::Balik(Some(Box::new(int(1))))))
        );
    }

    #[test]
    fn penugasan_asosiatif_kanan_dan_terendah() {
        assert_eq!(
            parse("a = b = 1 || c").unwrap(),
            ekspr(JenisEkspr::Tugas {
                sasaran: Box::new(nama("a")),
                nilai: Box::new(ekspr(JenisEkspr::Tugas {
                    sasaran: Box::new(nama("b")),
                    nilai: Box::new(biner(Op::Atau, int(1), nama("c"))),
                })),
            })
        );
    }

    #[test]
    fn penugasan_sebagai_pernyataan() {
        let b = badan("let mut x = 0\nx = x + 1\nx").unwrap();
        assert!(matches!(
            &b.pernyataan[1],
            Pernyataan::Ekspresi(Ekspr {
                jenis: JenisEkspr::Tugas { .. },
                ..
            })
        ));
    }

    #[test]
    fn sasaran_penugasan_bukan_nama_ditolak() {
        let e = parse("1 + 2 = 3").unwrap_err();
        assert_eq!(e.pesan, "sasaran penugasan harus berupa nama");
        assert_eq!((e.baris, e.kolom), (1, 1));
    }

    #[test]
    fn jika_tanpa_kurung_kurawal_ditolak() {
        let e = parse("if a 1").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '{', ditemukan angka '1'");
    }

    #[test]
    fn else_tanpa_if_ditolak() {
        let e = parse("else { 1 }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ekspresi, ditemukan 'else'");
    }

    #[test]
    fn selama_tanpa_badan_ditolak() {
        let e = parse("while a").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '{', ditemukan akhir berkas");
    }

    #[test]
    fn blok_kosong_di_jika() {
        assert!(matches!(
            parse("if a {}").unwrap(),
            Ekspr { jenis: JenisEkspr::Jika { maka, .. }, .. } if maka == kosong()
        ));
    }

    fn rentang(a: Ekspr, b: Ekspr, termasuk: bool) -> Ekspr {
        ekspr(JenisEkspr::Rentang {
            awal: Box::new(a),
            akhir: Box::new(b),
            termasuk,
        })
    }

    #[test]
    fn untuk_rentang_eksklusif_dan_inklusif() {
        assert_eq!(
            parse("for i in 0..n { f(i) }").unwrap(),
            ekspr(JenisEkspr::Untuk {
                nama: "i".to_string(),
                iter: Box::new(rentang(int(0), nama("n"), false)),
                badan: blok_nilai(panggil(nama("f"), vec![nama("i")])),
            })
        );
        let Ekspr {
            jenis: JenisEkspr::Untuk { iter, .. },
            ..
        } = parse("for i in 1..=5 {}").unwrap()
        else {
            panic!("diharapkan Untuk");
        };
        assert_eq!(*iter, rentang(int(1), int(5), true));
    }

    #[test]
    fn rentang_lebih_rendah_dari_aritmetika_dan_logika() {
        assert_eq!(
            parse("a + 1..b * 2").unwrap(),
            rentang(
                biner(Op::Tambah, nama("a"), int(1)),
                biner(Op::Kali, nama("b"), int(2)),
                false
            )
        );
        assert_eq!(
            parse("a || b..c").unwrap(),
            rentang(biner(Op::Atau, nama("a"), nama("b")), nama("c"), false)
        );
    }

    #[test]
    fn untuk_bersarang_dan_pernyataan_tanpa_titik_koma() {
        let b = badan("for i in 0..3 { if i == 1 { return } }\nlet y = 1\ny").unwrap();
        assert_eq!(b.pernyataan.len(), 2);
        assert!(matches!(
            &b.pernyataan[0],
            Pernyataan::Ekspresi(Ekspr {
                jenis: JenisEkspr::Untuk { .. },
                ..
            })
        ));
        assert_eq!(b.nilai.as_deref(), Some(&nama("y")));
    }

    #[test]
    fn rentang_tanpa_ujung_ditolak() {
        let e = parse("1..").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ekspresi, ditemukan akhir berkas");
        let e = parse("..3").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ekspresi, ditemukan '..'");
    }

    #[test]
    fn rentang_tidak_bisa_dirantai() {
        let e = parse("1..2..3").unwrap_err();
        assert_eq!(e.pesan, "token tidak terduga setelah ekspresi: '..'");
    }

    #[test]
    fn untuk_tanpa_in_atau_tanpa_nama_ditolak() {
        let e = parse("for x 0..3 {}").unwrap_err();
        assert_eq!(e.pesan, "diharapkan 'in', ditemukan angka '0'");
        let e = parse("for 1 in a {}").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama variabel, ditemukan angka '1'");
    }

    #[test]
    fn untuk_tanpa_badan_ditolak() {
        let e = parse("for i in 0..3").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '{', ditemukan akhir berkas");
    }

    #[test]
    fn rentang_sebagai_sasaran_penugasan_ditolak() {
        let e = parse("a..b = 1").unwrap_err();
        assert_eq!(e.pesan, "sasaran penugasan harus berupa nama");
    }

    fn medan(n: &str, t: &str) -> Medan {
        Medan {
            nama: n.to_string(),
            tipe: tn(t),
            pos: p0(),
        }
    }

    #[test]
    fn struct_dengan_medan_dan_koma_akhir() {
        let p = prog("struct Titik { x: i32, y: i32, }").unwrap();
        assert_eq!(
            p.struktur,
            vec![Struktur {
                nama: "Titik".to_string(),
                medan: vec![medan("x", "i32"), medan("y", "i32")],
                pos: p0(),
            }]
        );
        let p = prog("struct T { a: f64 }\nstruct K {}").unwrap();
        assert_eq!(p.struktur.len(), 2);
        assert!(p.struktur[1].medan.is_empty());
    }

    #[test]
    fn enum_dengan_varian_dan_koma_akhir() {
        let p = prog("enum Arah { Atas, Bawah, Kiri, }").unwrap();
        assert_eq!(p.enumerasi[0].nama, "Arah");
        let v: Vec<&str> = p.enumerasi[0]
            .varian
            .iter()
            .map(|v| v.nama.as_str())
            .collect();
        assert_eq!(v, vec!["Atas", "Bawah", "Kiri"]);
        assert!(prog("enum Kosong {}").unwrap().enumerasi[0]
            .varian
            .is_empty());
    }

    #[test]
    fn impl_berisi_fungsi() {
        let p = prog("impl Titik { fn nol() -> i32 { 0 }\nfn satu() -> i32 { 1 } }").unwrap();
        assert_eq!(p.impls[0].untuk.nama, "Titik");
        assert_eq!(p.impls[0].fungsi.len(), 2);
        assert_eq!(p.impls[0].fungsi[1].nama, "satu");
        assert!(prog("impl K {}").unwrap().impls[0].fungsi.is_empty());
    }

    #[test]
    fn deklarasi_campuran_dikelompokkan_per_jenis() {
        let p =
            prog("fn a() {}\nstruct S {}\nenum E { X }\nimpl S { fn b() {} }\nfn c() {}").unwrap();
        assert_eq!(p.fungsi.len(), 2);
        assert_eq!(p.struktur.len(), 1);
        assert_eq!(p.enumerasi.len(), 1);
        assert_eq!(p.impls.len(), 1);
    }

    #[test]
    fn struct_medan_tanpa_tipe_atau_tanpa_koma_ditolak() {
        let e = prog("struct S { a }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ':', ditemukan '}'");
        let e = prog("struct S { a: i32 b: i32 }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '}', ditemukan nama 'b'");
    }

    #[test]
    fn struct_enum_tanpa_nama_atau_tidak_ditutup_ditolak() {
        let e = prog("struct { }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama struct, ditemukan '{'");
        let e = prog("enum E { A, B").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '}', ditemukan akhir berkas");
        let e = prog("enum E { 1 }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama varian, ditemukan angka '1'");
    }

    #[test]
    fn metode_dengan_penerima_self() {
        let p = prog("impl P { fn a(self) -> i32 { 1 } fn b(self, n: i32) {} fn c(self,) {} }")
            .unwrap();
        let f = &p.impls[0].fungsi;
        assert!(f[0].penerima && f[0].param.is_empty());
        assert!(f[1].penerima && f[1].param.len() == 1 && f[1].param[0].nama == "n");
        assert!(f[2].penerima && f[2].param.is_empty());
    }

    #[test]
    fn fungsi_terkait_tanpa_self_tidak_punya_penerima() {
        let p = prog("impl P { fn baru(x: i32) -> P { P { x: x } } }").unwrap();
        assert!(!p.impls[0].fungsi[0].penerima);
    }

    #[test]
    fn self_di_luar_impl_atau_bukan_pertama_ditolak() {
        let pesan = "'self' hanya boleh menjadi parameter pertama metode di dalam impl";
        let e = prog("fn f(self) {}").unwrap_err();
        assert_eq!((e.pesan.as_str(), e.baris, e.kolom), (pesan, 1, 6));
        let e = prog("impl P { fn f(a: i32, self) {} }").unwrap_err();
        assert_eq!((e.pesan.as_str(), e.baris, e.kolom), (pesan, 1, 23));
        let e = prog("impl P { fn f(self, self) {} }").unwrap_err();
        assert_eq!((e.pesan.as_str(), e.baris, e.kolom), (pesan, 1, 21));
    }

    #[test]
    fn self_dengan_tipe_ditolak_dan_self_di_badan_diurai() {
        let e = prog("impl P { fn f(self: P) {} }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ')', ditemukan ':'");
        let p = prog("impl P { fn f(self) -> i32 { self.x } }").unwrap();
        assert!(p.impls[0].fungsi[0].badan.nilai.is_some());
    }

    #[test]
    fn impl_berisi_selain_fn_ditolak() {
        let e = prog("impl S { let x = 1 }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan 'fn' atau '}', ditemukan 'let'");
        let e = prog("impl S { fn f() {}").unwrap_err();
        assert_eq!(e.pesan, "diharapkan 'fn' atau '}', ditemukan akhir berkas");
        let e = prog("impl { }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama tipe, ditemukan '{'");
    }

    #[test]
    fn tingkat_atas_selain_deklarasi_menyebut_semua_jenis() {
        let e = prog("1 + 2").unwrap_err();
        assert_eq!(
            e.pesan,
            "diharapkan 'fn', 'struct', 'enum', atau 'impl', ditemukan angka '1'"
        );
    }

    fn pos(e: &Ekspr) -> (usize, usize) {
        (e.pos.baris, e.pos.kolom)
    }

    #[test]
    fn posisi_biner_dan_operan() {
        let e = parse("a + b * c").unwrap();
        assert_eq!(pos(&e), (1, 1));
        let JenisEkspr::Biner { kanan, .. } = &e.jenis else {
            panic!("diharapkan Biner");
        };
        assert_eq!(pos(kanan), (1, 5));
    }

    #[test]
    fn posisi_panggilan_dan_argumen() {
        let e = parse("f(x, 12)").unwrap();
        assert_eq!(pos(&e), (1, 1));
        let JenisEkspr::Panggil { arg, .. } = &e.jenis else {
            panic!("diharapkan Panggil");
        };
        assert_eq!((pos(&arg[0]), pos(&arg[1])), ((1, 3), (1, 6)));
    }

    #[test]
    fn posisi_ekspresi_di_baris_kedua_blok() {
        let e = parse("{\n  1 + 2\n}").unwrap();
        assert_eq!(pos(&e), (1, 1));
        let JenisEkspr::Blok(b) = &e.jenis else {
            panic!("diharapkan Blok");
        };
        assert_eq!(pos(b.nilai.as_deref().unwrap()), (2, 3));
    }

    #[test]
    fn posisi_if_bersarang_dan_else() {
        let e = parse("if a {\n  if b { 1 } else { 2 }\n}").unwrap();
        assert_eq!(pos(&e), (1, 1));
        let JenisEkspr::Jika { maka, .. } = &e.jenis else {
            panic!("diharapkan Jika");
        };
        let dalam = maka.nilai.as_deref().unwrap();
        assert_eq!(pos(dalam), (2, 3));
        let JenisEkspr::Jika { lainnya, .. } = &dalam.jenis else {
            panic!("diharapkan Jika");
        };
        assert_eq!(pos(lainnya.as_deref().unwrap()), (2, 19));
    }

    #[test]
    fn posisi_kurung_unary_tugas_dan_kata_kunci() {
        assert_eq!(pos(&parse("(a + b) * c").unwrap()), (1, 1));
        let JenisEkspr::Biner { kiri, .. } = parse("(a + b) * c").unwrap().jenis else {
            panic!("diharapkan Biner");
        };
        assert_eq!(pos(&kiri), (1, 1));
        assert_eq!(pos(&parse("  -x").unwrap()), (1, 3));
        assert_eq!(pos(&parse("x = 1").unwrap()), (1, 1));
        assert_eq!(pos(&parse("for i in 0..3 {}").unwrap()), (1, 1));
        assert_eq!(pos(&parse("return 1").unwrap()), (1, 1));
        assert_eq!(pos(&parse("while a {}").unwrap()), (1, 1));
    }

    fn pp(p: Posisi) -> (usize, usize) {
        (p.baris, p.kolom)
    }

    #[test]
    fn posisi_fungsi_parameter_dan_tipe_balik() {
        let p = prog("fn tambah(a: i32, b: i32) -> i32 { a }").unwrap();
        let f = &p.fungsi[0];
        assert_eq!(pp(f.pos), (1, 1));
        assert_eq!(pp(f.param[0].pos), (1, 11));
        assert_eq!(pp(f.param[0].tipe.pos), (1, 14));
        assert_eq!(pp(f.param[1].pos), (1, 19));
        assert_eq!(pp(f.balik.as_ref().unwrap().pos), (1, 30));
    }

    #[test]
    fn posisi_let_dan_anotasi_tipe() {
        let p = prog("fn f() {\n  let mut n: i32 = 5\n}").unwrap();
        let Pernyataan::Let { pos, tipe, .. } = &p.fungsi[0].badan.pernyataan[0] else {
            panic!("diharapkan Let");
        };
        assert_eq!(pp(*pos), (2, 3));
        assert_eq!(pp(tipe.as_ref().unwrap().pos), (2, 14));
    }

    #[test]
    fn posisi_struct_medan_dan_tipenya() {
        let p = prog("struct S {\n  x: i32,\n}").unwrap();
        assert_eq!(pp(p.struktur[0].pos), (1, 1));
        assert_eq!(pp(p.struktur[0].medan[0].pos), (2, 3));
        assert_eq!(pp(p.struktur[0].medan[0].tipe.pos), (2, 6));
    }

    #[test]
    fn posisi_enum_dan_varian() {
        let p = prog("enum E {\n  A,\n  B,\n}").unwrap();
        assert_eq!(pp(p.enumerasi[0].pos), (1, 1));
        assert_eq!(pp(p.enumerasi[0].varian[0].pos), (2, 3));
        assert_eq!(pp(p.enumerasi[0].varian[1].pos), (3, 3));
    }

    #[test]
    fn posisi_impl_dan_metodenya() {
        let p = prog("impl S {\n  fn g() {}\n}").unwrap();
        assert_eq!(pp(p.impls[0].pos), (1, 1));
        assert_eq!(pp(p.impls[0].untuk.pos), (1, 6));
        assert_eq!(pp(p.impls[0].fungsi[0].pos), (2, 3));
    }

    #[test]
    fn nama_tipe_dan_deklarasi_sama_meski_posisi_beda() {
        let a = prog("fn f(x: i32) {}").unwrap();
        let b = prog("\n\nfn f(x:   i32) {}").unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn literal_string_dan_char() {
        assert_eq!(
            parse("\"halo\"").unwrap(),
            ekspr(JenisEkspr::Str("halo".to_string()))
        );
        assert_eq!(
            parse("\"a\\nb\"").unwrap(),
            ekspr(JenisEkspr::Str("a\nb".to_string()))
        );
        assert_eq!(parse("'a'").unwrap(), ekspr(JenisEkspr::Char('a')));
    }

    fn akses(objek: Ekspr, n: &str) -> Ekspr {
        ekspr(JenisEkspr::Akses {
            objek: Box::new(objek),
            nama: n.to_string(),
        })
    }

    #[test]
    fn akses_sederhana_dan_berantai() {
        assert_eq!(parse("a.b").unwrap(), akses(nama("a"), "b"));
        assert_eq!(parse("a.b.c").unwrap(), akses(akses(nama("a"), "b"), "c"));
    }

    #[test]
    fn akses_dan_panggilan_bercampur() {
        let panggil = |f: Ekspr, arg: Vec<Ekspr>| {
            ekspr(JenisEkspr::Panggil {
                fungsi: Box::new(f),
                arg,
            })
        };
        assert_eq!(
            parse("f(x).y").unwrap(),
            akses(panggil(nama("f"), vec![nama("x")]), "y")
        );
        assert_eq!(
            parse("a.b(c)").unwrap(),
            panggil(akses(nama("a"), "b"), vec![nama("c")])
        );
        assert_eq!(
            parse("a.b(c).d").unwrap(),
            akses(panggil(akses(nama("a"), "b"), vec![nama("c")]), "d")
        );
    }

    #[test]
    fn posisi_akses_adalah_ekspresi_paling_kiri() {
        let e = parse("  a.b.c").unwrap();
        assert_eq!(e.pos, Posisi { baris: 1, kolom: 3 });
        match e.jenis {
            JenisEkspr::Akses { objek, .. } => {
                assert_eq!(objek.pos, Posisi { baris: 1, kolom: 3 })
            }
            _ => panic!("harus Akses"),
        }
    }

    #[test]
    fn titik_di_baris_baru_melanjutkan_ekspresi() {
        assert_eq!(parse("a\n.b").unwrap(), akses(nama("a"), "b"));
    }

    #[test]
    fn rentang_tidak_terpengaruh_akses() {
        assert_eq!(
            parse("a.b..c").unwrap(),
            ekspr(JenisEkspr::Rentang {
                awal: Box::new(akses(nama("a"), "b")),
                akhir: Box::new(nama("c")),
                termasuk: false,
            })
        );
        assert_eq!(
            parse("1..2").unwrap(),
            ekspr(JenisEkspr::Rentang {
                awal: Box::new(int(1)),
                akhir: Box::new(int(2)),
                termasuk: false,
            })
        );
    }

    #[test]
    fn penugasan_ke_akses_tetap_ditolak() {
        let e = parse("a.b = 1").unwrap_err();
        assert!(e.pesan.contains("sasaran penugasan harus berupa nama"));
    }

    #[test]
    fn akses_tanpa_nama_ditolak_berposisi() {
        let e = parse("a.").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama anggota, ditemukan akhir berkas");
        assert_eq!(e.baris, 1);
        let e = parse("a.1").unwrap_err();
        assert_eq!(e.pesan, "diharapkan nama anggota, ditemukan angka '1'");
        assert_eq!((e.baris, e.kolom), (1, 3));
    }

    fn lit(n: &str, isi: Vec<(&str, Ekspr)>) -> Ekspr {
        ekspr(JenisEkspr::LiteralStruct {
            nama: n.to_string(),
            isi: isi.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        })
    }

    #[test]
    fn literal_struct_dasar_koma_akhir_dan_kosong() {
        let ok = lit("P", vec![("a", int(1)), ("b", int(2))]);
        assert_eq!(parse("P { a: 1, b: 2 }").unwrap(), ok);
        assert_eq!(parse("P { a: 1, b: 2, }").unwrap(), ok);
        assert_eq!(parse("P {}").unwrap(), lit("P", vec![]));
    }

    #[test]
    fn literal_struct_bersarang_dan_beregkspresi() {
        let dalam = lit("Q", vec![("b", int(1))]);
        let tambah = ekspr(JenisEkspr::Biner {
            op: Op::Tambah,
            kiri: Box::new(nama("x")),
            kanan: Box::new(int(1)),
        });
        assert_eq!(
            parse("P { a: Q { b: 1 }, c: x + 1 }").unwrap(),
            lit("P", vec![("a", dalam), ("c", tambah)])
        );
        assert_eq!(
            parse("P {\n a: 1,\n b: 2,\n}").unwrap(),
            lit("P", vec![("a", int(1)), ("b", int(2))])
        );
    }

    #[test]
    fn posisi_literal_struct_adalah_nama() {
        let e = parse("  P { a: 1 }").unwrap();
        assert_eq!(e.pos, Posisi { baris: 1, kolom: 3 });
    }

    #[test]
    fn syarat_if_while_for_membaca_blok_bukan_literal() {
        match parse("if x { }").unwrap().jenis {
            JenisEkspr::Jika { syarat, maka, .. } => {
                assert_eq!(*syarat, nama("x"));
                assert!(maka.pernyataan.is_empty() && maka.nilai.is_none());
            }
            _ => panic!("harus Jika"),
        }
        match parse("while x { }").unwrap().jenis {
            JenisEkspr::Selama { syarat, .. } => assert_eq!(*syarat, nama("x")),
            _ => panic!("harus Selama"),
        }
        match parse("for i in xs { }").unwrap().jenis {
            JenisEkspr::Untuk { iter, .. } => assert_eq!(*iter, nama("xs")),
            _ => panic!("harus Untuk"),
        }
    }

    #[test]
    fn literal_struct_dalam_kurung_pada_syarat() {
        match parse("if (P { a: 1 }) { }").unwrap().jenis {
            JenisEkspr::Jika { syarat, .. } => {
                assert_eq!(*syarat, lit("P", vec![("a", int(1))]))
            }
            _ => panic!("harus Jika"),
        }
        match parse("if f(P { a: 1 }) { }").unwrap().jenis {
            JenisEkspr::Jika { syarat, .. } => match syarat.jenis {
                JenisEkspr::Panggil { arg, .. } => {
                    assert_eq!(arg[0], lit("P", vec![("a", int(1))]))
                }
                _ => panic!("harus Panggil"),
            },
            _ => panic!("harus Jika"),
        }
    }

    #[test]
    fn literal_struct_di_dalam_badan_blok_syarat() {
        match parse("if x { P { a: 1 } }").unwrap().jenis {
            JenisEkspr::Jika { maka, .. } => {
                assert_eq!(*maka.nilai.unwrap(), lit("P", vec![("a", int(1))]))
            }
            _ => panic!("harus Jika"),
        }
    }

    #[test]
    fn kurung_kurawal_di_baris_baru_bukan_literal() {
        assert!(parse("P\n{ a: 1 }").is_err());
        assert!(parse("P { 1: 2 }").is_err());
    }

    #[test]
    fn literal_struct_salah_ditolak_berposisi() {
        let e = parse("P { a }").unwrap_err();
        assert_eq!(e.baris, 1);
        let e = parse("P { a: }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan ekspresi, ditemukan '}'");
        assert_eq!((e.baris, e.kolom), (1, 8));
        let e = parse("P { a: 1 b: 2 }").unwrap_err();
        assert_eq!(e.pesan, "diharapkan '}', ditemukan nama 'b'");
        assert_eq!((e.baris, e.kolom), (1, 10));
    }

    fn pola(j: JenisPola) -> Pola {
        Pola {
            jenis: j,
            pos: p0(),
        }
    }

    fn lengan(j: JenisPola, badan: Ekspr) -> Lengan {
        Lengan {
            pola: pola(j),
            badan,
        }
    }

    fn cocok(nilai: Ekspr, lengan: Vec<Lengan>) -> Ekspr {
        ekspr(JenisEkspr::Cocok {
            nilai: Box::new(nilai),
            lengan,
        })
    }

    fn pola_varian(tipe: &str, nama: &str, isi: Vec<Pola>) -> JenisPola {
        JenisPola::Varian {
            tipe: s(tipe),
            nama: s(nama),
            isi,
        }
    }

    #[test]
    fn match_dengan_pola_literal_dan_semua() {
        assert_eq!(
            parse("match x { 1 => 2, _ => 3 }").unwrap(),
            cocok(
                nama("x"),
                vec![
                    lengan(JenisPola::Int(1), int(2)),
                    lengan(JenisPola::Semua, int(3))
                ]
            )
        );
    }

    #[test]
    fn pola_bilangan_negatif_bool_string_char_dan_nama() {
        let Ekspr {
            jenis: JenisEkspr::Cocok { lengan, .. },
            ..
        } = parse("match x { -1 => 0, true => 0, \"a\" => 0, 'b' => 0, n => n }").unwrap()
        else {
            panic!("diharapkan Cocok");
        };
        let pola: Vec<JenisPola> = lengan.into_iter().map(|l| l.pola.jenis).collect();
        assert_eq!(
            pola,
            vec![
                JenisPola::Int(-1),
                JenisPola::Bool(true),
                JenisPola::Str(s("a")),
                JenisPola::Char('b'),
                JenisPola::Nama(s("n")),
            ]
        );
    }

    #[test]
    fn pola_varian_dengan_dan_tanpa_data_serta_bersarang() {
        assert_eq!(
            parse("match x { E::A(a, _) => a, E::B => 0, E::C(F::D(1),) => 1 }").unwrap(),
            cocok(
                nama("x"),
                vec![
                    lengan(
                        pola_varian(
                            "E",
                            "A",
                            vec![pola(JenisPola::Nama(s("a"))), pola(JenisPola::Semua)]
                        ),
                        nama("a")
                    ),
                    lengan(pola_varian("E", "B", vec![]), int(0)),
                    lengan(
                        pola_varian(
                            "E",
                            "C",
                            vec![pola(pola_varian("F", "D", vec![pola(JenisPola::Int(1))]))]
                        ),
                        int(1)
                    ),
                ]
            )
        );
    }

    #[test]
    fn match_koma_akhir_blok_tanpa_koma_dan_kosong() {
        assert!(parse("match x { 1 => 2, _ => 3, }").is_ok());
        assert_eq!(
            parse("match x { 1 => { 2 } _ => 3 }").unwrap(),
            cocok(
                nama("x"),
                vec![
                    lengan(
                        JenisPola::Int(1),
                        ekspr(JenisEkspr::Blok(blok_nilai(int(2))))
                    ),
                    lengan(JenisPola::Semua, int(3))
                ]
            )
        );
        assert_eq!(parse("match x {}").unwrap(), cocok(nama("x"), vec![]));
    }

    #[test]
    fn match_nilai_tanpa_struct_tetapi_badan_dan_kurung_boleh() {
        assert!(parse("match x { _ => P { a: 1 } }").is_ok());
        assert!(parse("match (P { a: 1 }) { _ => 0 }").is_ok());
        let e = parse("match P { a: 1 } { _ => 0 }").unwrap_err();
        assert!(e.pesan.contains("diharapkan"), "{}", e);
    }

    #[test]
    fn match_sebagai_nilai_let_dan_pernyataan() {
        let b = badan("let y = match x { _ => 1 }\ny").unwrap();
        assert!(matches!(
            &b.pernyataan[0],
            Pernyataan::Let {
                nilai: Ekspr {
                    jenis: JenisEkspr::Cocok { .. },
                    ..
                },
                ..
            }
        ));
        assert_eq!(b.nilai, Some(Box::new(nama("y"))));
        let b = badan("match x { _ => 1 }\nx").unwrap();
        assert!(matches!(
            &b.pernyataan[0],
            Pernyataan::Ekspresi(Ekspr {
                jenis: JenisEkspr::Cocok { .. },
                ..
            })
        ));
        assert_eq!(b.nilai, Some(Box::new(nama("x"))));
    }

    #[test]
    fn posisi_match_dan_pola() {
        let e = parse("match x { 1 => 2 }").unwrap();
        assert_eq!((e.pos.baris, e.pos.kolom), (1, 1));
        let JenisEkspr::Cocok { lengan, .. } = e.jenis else {
            panic!("diharapkan Cocok");
        };
        assert_eq!(
            (lengan[0].pola.pos.baris, lengan[0].pola.pos.kolom),
            (1, 11)
        );
    }

    #[test]
    fn kesalahan_match() {
        let k = |src: &str| {
            let e = parse(src).unwrap_err();
            (e.pesan, e.baris, e.kolom)
        };
        let (pesan, b, kol) = k("match x { 1 => 2 _ => 3 }");
        assert_eq!(pesan, "diharapkan ',' atau '}', ditemukan nama '_'");
        assert_eq!((b, kol), (1, 18));
        let (pesan, b, kol) = k("match x { 1 2 }");
        assert_eq!(pesan, "diharapkan '=>', ditemukan angka '2'");
        assert_eq!((b, kol), (1, 13));
        let (pesan, b, kol) = k("match x { + => 1 }");
        assert!(pesan.starts_with("diharapkan pola, ditemukan"), "{}", pesan);
        assert_eq!((b, kol), (1, 11));
        let (pesan, b, kol) = k("match x { - a => 1 }");
        assert!(
            pesan.starts_with("diharapkan bilangan bulat setelah '-' pada pola"),
            "{}",
            pesan
        );
        assert_eq!((b, kol), (1, 13));
        let (pesan, _, _) = k("match x { 1 => 2");
        assert!(pesan.starts_with("diharapkan ',' atau '}'"), "{}", pesan);
    }

    #[test]
    fn jalur_dan_konstruksi_varian() {
        let jalur = ekspr(JenisEkspr::Jalur {
            tipe: s("E"),
            nama: s("A"),
        });
        assert_eq!(parse("E::A").unwrap(), jalur);
        assert_eq!(
            parse("E::A(1, 2)").unwrap(),
            panggil(jalur, vec![int(1), int(2)])
        );
        let e = parse("E::").unwrap_err();
        assert!(
            e.pesan.starts_with("diharapkan nama varian setelah '::'"),
            "{}",
            e
        );
        assert_eq!((e.baris, e.kolom), (1, 4));
    }

    #[test]
    fn enum_varian_berdata() {
        let p = prog("enum E { A(i32, bool), B, C(f64,) }").unwrap();
        assert_eq!(
            p.enumerasi[0].varian,
            vec![
                Varian {
                    nama: s("A"),
                    data: vec![tn("i32"), tn("bool")],
                    pos: p0()
                },
                Varian {
                    nama: s("B"),
                    data: vec![],
                    pos: p0()
                },
                Varian {
                    nama: s("C"),
                    data: vec![tn("f64")],
                    pos: p0()
                },
            ]
        );
    }

    #[test]
    fn enum_varian_data_salah() {
        let e = prog("enum E { A() }").unwrap_err();
        assert!(e.pesan.starts_with("diharapkan tipe data varian"), "{}", e);
        assert_eq!((e.baris, e.kolom), (1, 12));
        let e = prog("enum E { A(i32 }").unwrap_err();
        assert!(e.pesan.starts_with("diharapkan ')'"), "{}", e);
    }
}
