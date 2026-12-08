// Worker: menjalankan JS hasil kompilasi di luar thread utama agar loop tak berujung bisa dihentikan.
// Input pesan: {kode: string}; output pesan: hasil jalankanJs.
import { jalankanJs } from "./lontar.mjs";

self.onmessage = (ev) => {
  self.postMessage(jalankanJs(String(ev.data.kode)));
};
