// Pemuat kompiler Lontar (WASM) dan penjalan JS hasil kompilasi.
// Input: byte .wasm / kode JS; output: {ok, teks} atau {keluaran, galat}. Dipakai browser, worker, dan Node.
// Batasan: protokol memori harus sama dengan src/wasm.rs (header 5 byte: status + panjang LE).

export const TARGET = Object.freeze({ js: 0, py: 1, c: 2 });
const UKURAN_HEADER = 5;
const STATUS_OK = 0;
/** Batas baris keluaran agar program yang mencetak tanpa henti tidak menghabiskan memori. */
export const BATAS_BARIS = 1000;

/**
 * Menginstansiasi kompiler dari byte .wasm.
 * @param {BufferSource} byteWasm
 * @returns {Promise<{kompilasi: (sumber: string, target: keyof typeof TARGET) => {ok: boolean, teks: string}}>}
 */
export async function muatKompiler(byteWasm) {
  const { instance } = await WebAssembly.instantiate(byteWasm, {});
  const e = instance.exports;
  for (const nama of ["memory", "lontar_alokasi", "lontar_bebas", "lontar_kompilasi"]) {
    if (!(nama in e)) throw new Error(`ekspor WASM '${nama}' tidak ditemukan`);
  }

  function kompilasi(sumber, target) {
    if (!(target in TARGET)) throw new Error(`target tidak dikenal '${target}'`);
    const masuk = new TextEncoder().encode(sumber);
    const ptrMasuk = e.lontar_alokasi(masuk.length);
    let ptrHasil = 0;
    let panjangHasil = 0;
    try {
      // Tampilan dibuat setelah alokasi: memori bisa tumbuh dan membatalkan buffer lama.
      new Uint8Array(e.memory.buffer, ptrMasuk, masuk.length).set(masuk);
      ptrHasil = e.lontar_kompilasi(ptrMasuk, masuk.length, TARGET[target]);
      const header = new DataView(e.memory.buffer, ptrHasil, UKURAN_HEADER);
      const status = header.getUint8(0);
      panjangHasil = header.getUint32(1, true);
      const teks = new TextDecoder().decode(
        new Uint8Array(e.memory.buffer, ptrHasil + UKURAN_HEADER, panjangHasil),
      );
      return { ok: status === STATUS_OK, teks };
    } finally {
      e.lontar_bebas(ptrMasuk, masuk.length);
      if (ptrHasil) e.lontar_bebas(ptrHasil, UKURAN_HEADER + panjangHasil);
    }
  }

  return { kompilasi };
}

/**
 * Menjalankan JS hasil kompilasi dan memanggil `main()` bila ada.
 * `cetak` diterjemahkan backend menjadi console.log; di sini ditangkap, bukan dicetak ke konsol.
 * @param {string} kode
 * @returns {{keluaran: string[], galat: string|null, hasil: unknown}}
 */
export function jalankanJs(kode) {
  const keluaran = [];
  const konsol = {
    log: (...arg) => {
      if (keluaran.length >= BATAS_BARIS) {
        throw new Error(`keluaran melebihi ${BATAS_BARIS} baris; program dihentikan`);
      }
      keluaran.push(arg.map(String).join(" "));
    },
  };
  try {
    const badan = `${kode}\nreturn typeof main === "function" ? main() : undefined;`;
    const hasil = new Function("console", badan)(konsol);
    return { keluaran, galat: null, hasil };
  } catch (err) {
    return { keluaran, galat: String(err && err.message ? err.message : err), hasil: undefined };
  }
}
