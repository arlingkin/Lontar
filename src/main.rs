use lontar::kompilasi::{kompilasi, Target};
use std::process::ExitCode;

const BANTUAN: &str = "pemakaian: lontar <berkas.lontar> [--target js|py|c]";

fn gagal(pesan: &str) -> ExitCode {
    eprintln!("{}", pesan);
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!("{}", lontar::salam());
        return ExitCode::SUCCESS;
    }
    let mut berkas: Option<String> = None;
    let mut target = Target::Js;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--target" {
            i += 1;
            let nama = match args.get(i) {
                Some(n) => n,
                None => return gagal("nilai --target belum diberikan"),
            };
            target = match Target::dari_nama(nama) {
                Some(t) => t,
                None => {
                    let pesan = format!("target tidak dikenal '{}'", nama);
                    return gagal(&pesan);
                }
            };
        } else if berkas.is_none() {
            berkas = Some(args[i].clone());
        } else {
            let pesan = format!("argumen berlebih '{}'", args[i]);
            return gagal(&pesan);
        }
        i += 1;
    }
    let berkas = match berkas {
        Some(b) => b,
        None => return gagal(BANTUAN),
    };
    let sumber = match std::fs::read_to_string(&berkas) {
        Ok(s) => s,
        Err(e) => {
            let pesan = format!("tidak dapat membaca '{}': {}", berkas, e);
            return gagal(&pesan);
        }
    };
    match kompilasi(&sumber, target) {
        Ok(keluaran) => {
            print!("{}", keluaran);
            ExitCode::SUCCESS
        }
        Err(k) => {
            eprintln!("{}: {}", berkas, k);
            ExitCode::from(1)
        }
    }
}
