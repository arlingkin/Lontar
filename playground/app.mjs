// UI playground: memuat lontar.wasm, mengompilasi isi editor, menjalankan hasil JS di worker.
// Input: interaksi pengguna; output: DOM. Batasan: berkas lontar.wasm dan contoh/*.lontar sejajar dengan halaman.
import { muatKompiler } from "./lontar.mjs";

/** Batas waktu menjalankan program pengguna sebelum worker dihentikan. */
const BATAS_WAKTU_MS = 3000;
const el = (id) => document.getElementById(id);
const ui = {
  contoh: el("contoh"), target: el("target"), jalan: el("jalan"),
  sumber: el("sumber"), deskripsi: el("deskripsi"), status: el("status"), kode: el("kode"), keluaran: el("keluaran"),
};
let kompiler = null;

function tampilkan(kotak, teks, galat = false) {
  kotak.textContent = teks;
  kotak.classList.toggle("galat", galat);
}

async function ambilTeks(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`gagal memuat ${url} (HTTP ${res.status})`);
  return res.text();
}

/** Menjalankan kode JS di worker; mengembalikan {keluaran, galat} atau galat batas waktu. */
function jalankanDiWorker(kode) {
  return new Promise((selesai) => {
    const worker = new Worker(new URL("./worker.mjs", import.meta.url), { type: "module" });
    const timer = setTimeout(() => {
      worker.terminate();
      selesai({ keluaran: [], galat: `melebihi batas waktu ${BATAS_WAKTU_MS / 1000} detik; program dihentikan` });
    }, BATAS_WAKTU_MS);
    worker.onmessage = (ev) => { clearTimeout(timer); worker.terminate(); selesai(ev.data); };
    worker.onerror = (ev) => { clearTimeout(timer); worker.terminate(); selesai({ keluaran: [], galat: ev.message || "worker gagal" }); };
    worker.postMessage({ kode });
  });
}

async function kompilasiLalu() {
  if (!kompiler) return;
  ui.jalan.disabled = true;
  tampilkan(ui.keluaran, "");
  try {
    const target = ui.target.value;
    const hasil = kompiler.kompilasi(ui.sumber.value, target);
    if (!hasil.ok) {
      tampilkan(ui.kode, hasil.teks, true);
      ui.status.textContent = "Kompilasi gagal.";
      return;
    }
    tampilkan(ui.kode, hasil.teks);
    if (target !== "js") {
      ui.status.textContent = "Kompilasi berhasil. Menjalankan hanya tersedia untuk target JavaScript.";
      tampilkan(ui.keluaran, "(tidak dijalankan)");
      return;
    }
    ui.status.textContent = "Menjalankan...";
    const jalan = await jalankanDiWorker(hasil.teks);
    const teks = jalan.keluaran.join("\n");
    if (jalan.galat) {
      tampilkan(ui.keluaran, `${teks}${teks ? "\n" : ""}galat saat dijalankan: ${jalan.galat}`, true);
      ui.status.textContent = "Program berhenti dengan galat.";
    } else {
      tampilkan(ui.keluaran, teks || "(tidak ada keluaran)");
      ui.status.textContent = "Selesai.";
    }
  } catch (err) {
    tampilkan(ui.kode, `galat internal: ${err.message}`, true);
    ui.status.textContent = "Terjadi galat internal pada kompiler.";
  } finally {
    ui.jalan.disabled = false;
  }
}

/** Baris komentar `//` pertama contoh dipakai sebagai deskripsi; kosong bila tidak ada. */
function deskripsiContoh(sumber) {
  const baris = sumber.split("\n", 1)[0];
  return baris.startsWith("//") ? baris.slice(2).trim() : "";
}

async function muatContoh(nama) {
  try {
    ui.sumber.value = await ambilTeks(`contoh/${encodeURIComponent(nama)}.lontar`);
    ui.deskripsi.textContent = deskripsiContoh(ui.sumber.value);
  } catch (err) {
    ui.status.textContent = err.message;
  }
}

async function mulai() {
  try {
    const byteWasm = await (await fetch("lontar.wasm")).arrayBuffer();
    kompiler = await muatKompiler(byteWasm);
    await muatContoh(ui.contoh.value);
    ui.status.textContent = "Siap.";
    ui.jalan.disabled = false;
    await kompilasiLalu();
  } catch (err) {
    ui.status.textContent = `Gagal memuat kompiler: ${err.message}. Buka lewat server web, bukan file://.`;
  }
}

ui.jalan.addEventListener("click", kompilasiLalu);
ui.target.addEventListener("change", kompilasiLalu);
ui.contoh.addEventListener("change", async () => { await muatContoh(ui.contoh.value); await kompilasiLalu(); });
ui.sumber.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) { ev.preventDefault(); kompilasiLalu(); }
});
mulai();
