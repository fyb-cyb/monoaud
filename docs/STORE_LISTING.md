# Chrome Web Store Listing (v1.0.0)

## Category & Metadata
- **Category:** Accessibility (or Productivity)
- **Languages:** English (`en`), Türkçe (`tr`), العربية (`ar`), বাংলা (`bn`), Español (`es`), Français (`fr`), हिन्दी (`hi`), Bahasa Indonesia (`id`), Português (`pt_BR`), Русский (`ru`), 简体中文 (`zh_CN`)
- **Privacy Policy:** `https://github.com/fyb-cyb/monoaud/blob/main/PRIVACY.md`
- **Homepage / Source:** `https://github.com/fyb-cyb/monoaud`

---

## English Listing

### Name
MonoAud – Stereo to Mono Audio for Tabs

### Short Description (<= 132 chars)
Convert stereo tab audio to mono in one click. Output routing, 200% boost, soft limiter, presets & live meter for single-ear listening.

### Full Description
MonoAud converts any browser tab's stereo or surround audio into clean, real-time mono inside an AudioWorklet powered by Rust and WebAssembly. Designed for single-earbud listening, one-sided hearing, podcasts, and poorly panned videos.

**Key Features**
- **One-click & shortcut toggle (`Alt+Shift+M`):** Turn mono on or off per tab without affecting other tabs.
- **4 Downmix Modes:** Average `(L+R)/2`, Equal Power `(L+R)/√2`, Left Only, and Right Only.
- **Output Ear Routing:** Send the mono mix to **Both ears**, **Left ear only**, or **Right ear only**.
- **Phase Invert (Right Channel):** Fix phase cancellation in out-of-phase stereo recordings.
- **Click-Free Parameter Smoothing:** Smooth real-time transitions when adjusting sliders or switching modes.
- **Balance & 200% Volume Boost + Soft Limiter:** Fine-tune channel balance, boost quiet audio up to 200%, and protect against clipping distortion.
- **Quick Presets:** Balanced, Single earbud, Podcast, and Safe boost.
- **Live Output Level Meter:** Real-time RMS/Peak meter with clipping alert (active only while the popup is open).
- **Multi-Tab & Per-Tab Settings:** Keep global defaults or override settings for individual tabs, and stop all active tabs in one click.
- **5.1 / 7.1 Surround Downmix:** Uses ITU-R BS.775 coefficients.
- **Zero Data Collection:** No analytics, no network requests, no host permissions, no content scripts.

---

## Türkçe Mağaza Metni (Turkish Listing)

### Ad
MonoAud – Sekme Sesi Stereo'dan Mono'ya

### Kısa Açıklama (<= 132 karakter)
Tek tıkla sekme sesini mono'ya çevirin. Kulaklık yönlendirme, %200 ses artışı, yumuşak sınırlayıcı, hazır profiller ve canlı seviye ölçer.

### Detaylı Açıklama
MonoAud, tarayıcı sekmelerinizdeki stereo veya surround sesi Rust + WebAssembly tabanlı bir AudioWorklet içinde gerçek zamanlı ve gecikmesiz olarak mono'ya dönüştürür. Tek kulaklık kullanımı, tek taraflı işitme, podcast'ler ve dengesiz mikslenmiş videolar için tasarlanmıştır.

**Öne Çıkan Özellikler**
- **Tek tıkla & kısayolla (`Alt+Shift+M`) kontrol:** Diğer sekmeleri etkilemeden sekme bazında mono'yu açıp kapatın.
- **4 Downmix Modu:** Ortalama `(L+R)/2`, Eşit Güç `(L+R)/√2`, Sadece Sol ve Sadece Sağ.
- **Çıkış Kulaklığı Yönlendirme:** Mono sinyali **İki kulaklığa**, **Sadece Sol** veya **Sadece Sağ** kulaklığa gönderin.
- **Faz Tersleme (Sağ Kanal):** Ters fazlı stereo kayıtlardaki ses sönümlemesini düzeltin.
- **Tıklamasız Yumuşatma:** Ses ve denge ayarlarını değiştirirken cızırtı veya patlama olmaz.
- **Denge, %200 Ses Artışı ve Yumuşak Sınırlayıcı:** Sesi %200'e kadar yükseltirken bozulmayı önleyin.
- **Hazır Profiller:** Dengeli, Tek kulaklık, Podcast ve Güvenli boost.
- **Canlı Çıkış Seviyesi Ölçeri:** Yalnızca popup açıkken çalışan anlık RMS/Peak göstergesi ve CLIP uyarısı.
- **Çoklu Sekme ve Sekme Bazlı Ayarlar:** İster tüm sekmeler için genel ayar kullanın, ister aktif sekmeye özel ayar verin; tek tuşla tümünü durdurun.
- **Sıfır Veri Toplama:** Ağ isteği yok, analitik yok, host izni yok, içerik betiği yok.

---

## Chrome Web Store Permission Justifications

- **`tabCapture`:** Captures the active tab's audio stream strictly upon user action (popup toggle or keyboard shortcut) so it can be downmixed to mono locally inside the browser.
- **`offscreen`:** Creates a Manifest V3 offscreen document to host the Web Audio `AudioContext` and `AudioWorklet` graph that processes captured tab audio in real time.
- **`storage`:** Stores user audio/theme preferences in `chrome.storage.local` / `chrome.storage.sync`, and temporarily keeps active tab IDs and per-tab session overrides in `chrome.storage.session`.
- **Single Purpose:** Convert browser tab audio to mono in real time with local-only DSP controls.

---

## Store Assets Checklist
- [x] Extension icons (`16`, `32`, `48`, `128` PNGs in `extension/icons/`)
- [x] Privacy policy (`PRIVACY.md`)
- [ ] Store screenshots (`1280x800` or `640x400`, light & dark theme, live meter + presets visible)
- [ ] Small promo tile (`440x280`, optional)
