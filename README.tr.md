<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Açık Chrome sekmesinin sesini **mono**'ya çevirir. Rust ile yazıldı, WebAssembly'ye derlenir. Açık kaynak.

[English](README.md)

**Durum:** ✅ çekirdek özellikler tamamlandı ve `dist/` içine paketlendi. Chrome'da paketlenmemiş olarak yüklenmeye hazır; bkz. [docs/TASKS.md](docs/TASKS.md).

## Neden?
- Tek kulakta işitme kaybı
- Tek kulaklıkla dinleme
- Kötü miksajlı stereo kayıtlar

Windows/macOS'ta sistem geneli mono ayarı var; MonoAud bunu **sekme bazında** yapar.

## Özellikler
- Tek tıkla mono (aynı anda birden fazla sekmeyi destekler)
- Modlar: ortalama, eşit güç, sadece sol, sadece sağ
- Denge, ses seviyesi ve yumuşak sınırlayıcı (soft limiter)
- 5.1 / 7.1 surround desteği (ITU-R BS.775)
- Klavye kısayolu `Alt+Shift+M`
- Türkçe ve İngilizce arayüz desteği (`_locales/{tr,en}`)
- Veri toplamaz, internete bağlanmaz, host izni istemez

## Kaynaktan derleme
```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # sürüm Cargo.lock ile aynı olmalı
cargo xtask build
```
`chrome://extensions` → **Geliştirici modu** → **Paketlenmemiş öğe yükle** → `dist/` klasörü.

## Gizlilik ve Destek
- **Gizlilik:** MonoAud sesi %100 yerel olarak işler; veri toplamaz ve ağ isteği yapmaz — bkz. [PRIVACY.md](PRIVACY.md).
- **Destek ve Hata Bildirimi:** Sorularınız veya karşılaştığınız sorunlar için [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues) üzerinden kayıt açabilirsiniz.

## Lisans
[MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE), tercihinize göre.
