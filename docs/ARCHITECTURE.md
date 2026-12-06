# MonoAud — Proje Mimarisi

Aktif sekmenin sesini gerçek zamanlı olarak **mono**'ya çeviren, Rust → WebAssembly ile yazılmış, açık kaynak bir Chrome (Manifest V3) eklentisi.

> [!NOTE]
> Chrome eklentileri mutlaka bir `manifest.json` ve JS giriş dosyalarıyla başlamak zorunda. Bu yüzden JS yalnızca **ince bir önyükleme (bootstrap)** katmanı olarak kalacak (dosya başına birkaç satır). Ses işleme, durum yönetimi ve eklenti mantığının tamamı Rust'ta olacak.

---

## 1. Nasıl çalışıyor?

Chrome'da sekme sesini değiştirmenin tek resmi yolu `chrome.tabCapture`. Sekme yakalandığında sekmenin kendi sesi kesilir. Biz sesi yakalayıp mono'ya çevirir ve hoparlöre geri göndeririz.

```mermaid
sequenceDiagram
    actor U as Kullanıcı
    participant P as Popup (Rust/WASM)
    participant SW as Service Worker (Rust/WASM)
    participant OD as Offscreen Document (Rust/WASM)
    participant AW as AudioWorklet (Rust DSP/WASM)

    U->>P: "Mono" düğmesine tıklar
    P->>SW: Toggle(tabId)
    SW->>SW: tabCapture.getMediaStreamId(tabId)
    SW->>OD: gerekirse offscreen belgesini oluştur
    SW->>OD: Start{tabId, streamId, mode}
    OD->>OD: getUserMedia(chromeMediaSource: "tab")
    OD->>AW: MediaStreamSource → MonoWorkletNode → destination
    AW-->>U: Mono ses hoparlörden çıkar
    SW->>SW: Rozeti "M" yap, durumu kaydet
```

### Ses akışı (offscreen belgesinde)

```mermaid
flowchart LR
    A["Sekme sesi (MediaStream)"] --> B["MediaStreamAudioSourceNode"]
    B --> C["AudioWorkletNode: mono-processor"]
    C --> D["GainNode (çıkış seviyesi)"]
    D --> E["AudioContext.destination"]
    C -. "her 128 örnekte" .-> F["Rust DSP: downmix()"]
```

---

## 2. Bileşenler

| Bileşen | Çalıştığı yer | Dil | Görevi |
|---|---|---|---|
| `mono-dsp` | – (saf kütüphane) | Rust, `no_std` | Downmix algoritmaları. Tarayıcıdan bağımsız, birim testli. |
| `mono-worklet` | AudioWorklet thread | Rust → WASM (C ABI, wasm-bindgen **yok**) | Gerçek zamanlı ses işleme. Bellek ayırmaz, kilitlenmez. |
| `mono-ext` | Service worker, offscreen, popup | Rust → WASM (`wasm-bindgen` + `web-sys`) | Mesajlaşma, sekme durumu, tabCapture, offscreen yönetimi, popup UI. |
| `extension/` | Chrome | JSON + ince JS | Manifest, HTML ve WASM'ı yükleyen önyükleme dosyaları. |
| `xtask` | Geliştirici makinesi / CI | Rust | Derleme, `dist/` paketleme, zip oluşturma. |

### Neden worklet'te wasm-bindgen yok?
`AudioWorkletGlobalScope` içinde `fetch`, `TextDecoder` gibi API'ler yok ve wasm-bindgen'in ürettiği yapıştırıcı kod orada çalışmıyor. Bu yüzden:
- Offscreen belgesi `.wasm` dosyasını derler (`WebAssembly.compile`)
- Derlenmiş `WebAssembly.Module`'ü `port.postMessage` ile worklet'e gönderir
- Worklet modülü örnekler ve `extern "C"` fonksiyonlarını doğrudan çağırır

---

## 3. Mono modları (DSP)

| Mod | Formül | Kullanım |
|---|---|---|
| **Ortalama** (varsayılan) | `m = (L + R) / 2` | Genel kullanım, tek kulaklık |
| **Eşit güç** | `m = (L + R) · 0.7071` | Faz farkı olan içerikte daha az ses kaybı |
| **Sadece sol** | `m = L` | Bir kanalı bozuk kayıtlar |
| **Sadece sağ** | `m = R` | Aynısı |
| **Denge (balance)** | `L·(1-b) + R·b`, ardından mono | İşitme farkına göre ayar |

Ek kurallar:
- 1 kanallı giriş → olduğu gibi geçer
- 5.1 / 7.1 giriş → ITU-R BS.775 katsayılarıyla stereoya, oradan mono'ya
- Çıkış her iki kanala aynı sinyal olarak yazılır
- Kırpmayı (clipping) önlemek için yumuşak sınırlayıcı (soft clip) seçeneği

```rust
// mono-worklet C ABI (taslak)
#[no_mangle] pub extern "C" fn alloc_buffers(frames: u32, channels: u32) -> *mut f32;
#[no_mangle] pub extern "C" fn set_mode(mode: u32);
#[no_mangle] pub extern "C" fn set_balance(b: f32);
#[no_mangle] pub extern "C" fn process(frames: u32, channels: u32);
```

---

## 4. Klasör yapısı

```
monoaud/
├── Cargo.toml                  # workspace
├── rust-toolchain.toml         # sabit Rust sürümü + wasm32-unknown-unknown hedefi
├── crates/
│   ├── mono-dsp/               # saf algoritmalar + testler + benchmark
│   │   └── src/{lib.rs, modes.rs, layout.rs}
│   ├── mono-worklet/           # cdylib, C ABI, gerçek zamanlı işleyici
│   │   └── src/lib.rs
│   └── mono-ext/               # cdylib, wasm-bindgen
│       └── src/
│           ├── lib.rs
│           ├── chrome.rs       # chrome.* API'leri için extern bağlamalar
│           ├── messages.rs     # serde ile tipli mesajlar (SW ⇄ offscreen ⇄ popup)
│           ├── background.rs   # service worker mantığı
│           ├── offscreen.rs    # AudioContext + worklet grafiği
│           ├── popup.rs        # popup arayüzü
│           └── state.rs        # sekme başına durum, chrome.storage
├── extension/
│   ├── manifest.json
│   ├── background.js           # ~5 satır: WASM'ı yükle, Rust'ı başlat
│   ├── offscreen.html / offscreen.js
│   ├── worklet/processor.js    # AudioWorkletProcessor kabuğu → Rust process()
│   ├── popup/{popup.html, popup.css, popup.js}
│   ├── icons/
│   └── _locales/{en,tr}/messages.json
├── xtask/                      # `cargo xtask build | dist | watch`
├── .github/
│   ├── workflows/ci.yml        # fmt, clippy, test, wasm derleme
│   ├── workflows/release.yml   # tag → zip → GitHub Release
│   └── ISSUE_TEMPLATE/
├── README.md (+ README.tr.md)
├── CONTRIBUTING.md
├── PRIVACY.md                  # "hiçbir veri toplanmaz / gönderilmez"
├── CHANGELOG.md
└── LICENSE-MIT, LICENSE-APACHE
```

---

## 5. Manifest (taslak)

```json
{
  "manifest_version": 3,
  "name": "__MSG_name__",
  "version": "0.1.0",
  "minimum_chrome_version": "116",
  "default_locale": "en",
  "permissions": ["tabCapture", "offscreen", "storage"],
  "background": { "service_worker": "background.js", "type": "module" },
  "action": { "default_popup": "popup/popup.html" },
  "commands": {
    "toggle-mono": { "suggested_key": { "default": "Alt+Shift+M" }, "description": "Toggle mono" }
  },
  "content_security_policy": {
    "extension_pages": "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"
  }
}
```

- **Host izni yok**, içerik betiği yok → gizlilik dostu, Web Store incelemesi kolay.
- `'wasm-unsafe-eval'` MV3'te WASM çalıştırmak için gerekli.

---

## 6. Durum ve yaşam döngüsü

```mermaid
stateDiagram-v2
    [*] --> Kapalı
    Kapalı --> Başlatılıyor: Toggle / kısayol
    Başlatılıyor --> Mono: stream + worklet hazır
    Başlatılıyor --> Hata: izin / yakalama hatası
    Mono --> Kapalı: Toggle
    Mono --> Kapalı: sekme kapandı (tabs.onRemoved)
    Hata --> Kapalı
```

- Offscreen belgesi **birden fazla sekmeyi** aynı anda yönetir (`HashMap<TabId, AudioGraph>`).
- Hiç aktif sekme kalmazsa offscreen belgesi kapatılır (kaynak tasarrufu).
- Service worker uykuya geçebilir; durum `chrome.storage.session`'da tutulur.
- Kullanıcı tercihleri (mod, denge) `chrome.storage.sync`'te.

---

## 7. Bilinen kısıtlar

> [!WARNING]
> - `tabCapture` **kullanıcı hareketi** gerektirir (popup tıklaması veya klavye kısayolu). Sayfa açılınca otomatik mono yapılamaz.
> - Yakalama sırasında Chrome sekmede "paylaşılıyor" göstergesi gösterebilir.
> - ~10–20 ms ek gecikme olur (video senkronunda fark edilmez).
> - `chrome://` sayfaları ve Web Store yakalanamaz.

---

## 8. Test ve CI

| Seviye | Araç |
|---|---|
| DSP birim testleri | `cargo test -p mono-dsp` (sinüs, faz tersliği, 5.1 katsayıları) |
| WASM testleri | `wasm-bindgen-test` (headless Chrome) |
| Lint | `cargo fmt --check`, `cargo clippy -D warnings` |
| Uçtan uca (sonra) | Puppeteer ile paketlenmemiş eklenti yükleme |
| Release | `v*` tag'i → `monoaud-vX.Y.Z.zip` GitHub Release'e eklenir |

---

## 9. Geliştirme ortamı gereksinimleri

Gerekenler:
- `rustup` (stable) + `rustup target add wasm32-unknown-unknown`
- `wasm-bindgen-cli` (sürümü `Cargo.lock` ile eşleşmeli)
- İsteğe bağlı: `wasm-opt` (binaryen) — WASM boyutunu küçültmek için
- `git` ve GitHub hesabı / `gh` CLI (yükleme için)

---

## 10. Yol haritası

1. **v0.1** — Workspace iskeleti, `mono-dsp` + testler, worklet, tek sekmede aç/kapat
2. **v0.2** — Popup UI (mod seçimi, denge kaydırıcısı), rozet, klavye kısayolu, çoklu sekme
3. **v0.3** — i18n (TR/EN), CI + release otomasyonu, README ekran görüntüleri
4. **v1.0** — Chrome Web Store yayını
