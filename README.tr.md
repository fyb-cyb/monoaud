# MonoAud

> Açık Chrome sekmesinin sesini **mono**'ya çevirir. Rust ile yazıldı, WebAssembly'ye derlenir. Açık kaynak.

[English](README.md)

**Durum:** 🚧 erken geliştirme — yalnızca iskelet. Bkz. [docs/TASKS.md](docs/TASKS.md).

## Neden?
- Tek kulakta işitme kaybı
- Tek kulaklıkla dinleme
- Kötü miksajlı stereo kayıtlar

Windows/macOS'ta sistem geneli mono ayarı var; MonoAud bunu **sekme bazında** yapar.

## Planlanan özellikler
- Tek tıkla mono
- Modlar: ortalama, eşit güç, sadece sol, sadece sağ
- Denge ve ses seviyesi
- 5.1 / 7.1 desteği
- Klavye kısayolu `Alt+Shift+M`
- Veri toplamaz, internete bağlanmaz

## Kaynaktan derleme
```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # sürüm Cargo.lock ile aynı olmalı
cargo xtask build
```
`chrome://extensions` → **Geliştirici modu** → **Paketlenmemiş öğe yükle** → `dist/` klasörü.

## Lisans
[MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE), tercihinize göre.
