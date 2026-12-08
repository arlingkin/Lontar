// Tes asap playground: node playground/uji.mjs <lontar.wasm> <folder-contoh>
// Memuat .wasm asli, mengompilasi tiap contoh ke 3 target, menjalankan hasil JS, dan memeriksa galat.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { muatKompiler, jalankanJs, BATAS_BARIS } from "./lontar.mjs";

const [, , berkasWasm, folderContoh] = process.argv;
assert.ok(berkasWasm && folderContoh, "pemakaian: node uji.mjs <lontar.wasm> <folder-contoh>");

const { kompilasi } = await muatKompiler(readFileSync(berkasWasm));

const halo = kompilasi(readFileSync(join(folderContoh, "halo.lontar"), "utf8"), "js");
assert.ok(halo.ok, halo.teks);
assert.deepEqual(jalankanJs(halo.teks).keluaran, ["halo, dunia", "42", "false"]);

const faktorial = kompilasi(readFileSync(join(folderContoh, "faktorial.lontar"), "utf8"), "js");
assert.ok(faktorial.ok, faktorial.teks);
assert.deepEqual(jalankanJs(faktorial.teks).keluaran, ["1", "2", "6", "24", "120", "55"]);

for (const nama of readdirSync(folderContoh).filter((n) => n.endsWith(".lontar"))) {
  const sumber = readFileSync(join(folderContoh, nama), "utf8");
  for (const target of ["js", "py", "c"]) {
    const r = kompilasi(sumber, target);
    assert.ok(r.ok && r.teks.length > 0, `${nama} -> ${target}: ${r.teks}`);
  }
}

// Setiap contoh harus berjalan di JS tanpa galat dan menghasilkan keluaran.
for (const nama of readdirSync(folderContoh).filter((n) => n.endsWith(".lontar"))) {
  const r = kompilasi(readFileSync(join(folderContoh, nama), "utf8"), "js");
  const jalan = jalankanJs(r.teks);
  assert.equal(jalan.galat, null, `${nama}: ${jalan.galat}`);
  assert.ok(jalan.keluaran.length > 0, `${nama}: tanpa keluaran`);
}

const salah = kompilasi("fn main() -> i32 { @ }", "js");
assert.equal(salah.ok, false);
assert.match(salah.teks, /^kesalahan di baris 1, kolom \d+:/);

const berulang = jalankanJs('for(;;){console.log("x")}');
assert.equal(berulang.keluaran.length, BATAS_BARIS);
assert.match(berulang.galat, /melebihi/);

// Banyak panggilan beruntun: memastikan alokasi/pembebasan tidak merusak memori.
for (let i = 0; i < 200; i++) assert.ok(kompilasi("fn main() -> i32 { 0 }", "js").ok);

console.log("playground: semua tes asap lulus");
