<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Açık Chrome sekmesinin sesini **mono**'ya çevirir. Rust ile yazıldı, WebAssembly'ye derlenir. Açık kaynak.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · **Türkçe**

**Durum:** ✅ çekirdek özellikler tamamlandı ve `dist/` içine paketlendi. Chrome'da paketlenmemiş olarak yüklenmeye hazır; bkz. [docs/TASKS.md](docs/TASKS.md).

## Neden?
- Tek kulakta işitme kaybı
- Tek kulaklıkla dinleme
- Kötü miksajlı stereo kayıtlar (ör. bir tarafa yatırılmış enstrümanlar)

Windows/macOS'ta sistem geneli mono ayarı var; MonoAud bunu **sekme bazında** yapar.

## Özellikler
- Tek tıkla mono (aynı anda birden fazla sekmeyi destekler)
- Modlar: ortalama, eşit güç, sadece sol, sadece sağ
- Denge, ses seviyesi ve yumuşak sınırlayıcı (soft limiter)
- 5.1 / 7.1 surround desteği (ITU-R BS.775)
- Klavye kısayolu `Alt+Shift+M`
- RTL destekli 11 dilde arayüz yerelleştirmesi (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Veri toplamaz, internete bağlanmaz, host izni istemez

## Kaynaktan derleme
Gereksinimler: [Rust](https://rustup.rs), `wasm32-unknown-unknown` hedefi ve `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # sürüm Cargo.lock ile aynı olmalı
cargo xtask build
```

Ardından `chrome://extensions` sayfasını açın, **Geliştirici modu**nu etkinleştirin, **Paketlenmemiş öğe yükle**ye tıklayın ve `dist/` klasörünü seçin.

## Nasıl çalışır?
`chrome.tabCapture` → offscreen belgesi → Rust DSP çalıştıran `AudioWorklet` → hoparlörler.
Ayrıntılar için bkz. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Gizlilik ve Destek
- **Gizlilik:** MonoAud sesi %100 yerel olarak işler; veri toplamaz ve ağ isteği yapmaz — bkz. [PRIVACY.md](PRIVACY.md).
- **Destek ve Hata Bildirimi:** Sorularınız veya karşılaştığınız sorunlar için [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues) üzerinden kayıt açabilirsiniz.

## Katkıda bulunma
Bkz. [CONTRIBUTING.md](CONTRIBUTING.md) ve [AGENTS.md](AGENTS.md).

## Lisans
[MIT Lisansı](LICENSE) altında lisanslanmıştır.
