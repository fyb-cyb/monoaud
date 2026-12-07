<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Ubah audio tab Chrome saat ini ke **mono**. Ditulis dengan Rust, dikompilasi ke WebAssembly. Sumber terbuka.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · **Bahasa Indonesia** · [Türkçe](README.tr.md)

**Status:** ✅ fitur inti telah selesai dan dikemas di `dist/`. Siap dimuat sebagai ekstensi unpacked di Chrome; lihat [docs/TASKS.md](docs/TASKS.md).

## Mengapa?
- Gangguan pendengaran di satu telinga
- Mendengarkan hanya dengan satu earphone
- Mixing stereo yang tidak seimbang (misalnya instrumen atau vokal hanya terdengar di satu sisi)

Windows/macOS hanya memiliki sakelar mono untuk seluruh sistem. MonoAud melakukannya **per tab**.

## Fitur
- Mono satu klik untuk tab saat ini (mendukung beberapa tab sekaligus)
- Mode: rata-rata, daya setara, hanya kiri, hanya kanan
- Kontrol balance, boost volume (hingga 200%), dan soft limiter
- Downmix surround 5.1 / 7.1 (ITU-R BS.775)
- Pintasan keyboard `Alt+Shift+M`
- Lokalisasi dalam 11 bahasa dengan dukungan RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Tanpa pengumpulan data, tanpa akses jaringan, tanpa izin akses situs

## Bangun dari kode sumber
Prasyarat: [Rust](https://rustup.rs), target `wasm32-unknown-unknown`, dan `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # versi harus sesuai dengan Cargo.lock
cargo xtask build
```

Lalu buka `chrome://extensions`, aktifkan **Mode pengembang**, klik **Muat ekstensi yang belum dibuka kemasannya**, dan pilih folder `dist/`.

## Cara kerja
`chrome.tabCapture` → dokumen offscreen → `AudioWorklet` yang menjalankan DSP Rust → speaker.
Detail lengkap di [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privasi & Dukungan
- **Privasi:** MonoAud memproses audio 100% secara lokal tanpa pengumpulan data maupun permintaan jaringan — lihat [PRIVACY.md](PRIVACY.md).
- **Dukungan & Bug:** Buat laporan di [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Berkontribusi
Lihat [CONTRIBUTING.md](CONTRIBUTING.md) dan [AGENTS.md](AGENTS.md).

## Lisensi
Berlisensi di bawah [Lisensi MIT](LICENSE).
