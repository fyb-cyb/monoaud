<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Convert the current Chrome tab's audio to **mono**. Written in Rust, compiled to WebAssembly. Open source.

**English** · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**Status:** ✅ core features implemented and packaged in `dist/`. Ready to load unpacked in Chrome; see [docs/TASKS.md](docs/TASKS.md).

## Why?
- Hearing loss in one ear
- Using a single earbud
- Badly mixed stereo (e.g. instruments panned to one side)

Windows/macOS have a system-wide mono switch. MonoAud does it **per tab**.

## Features
- One-click mono for the current tab (supports multiple tabs simultaneously)
- Modes: average, equal-power, left only, right only
- Balance, volume, and soft limiter controls
- 5.1 / 7.1 surround downmix (ITU-R BS.775)
- Keyboard shortcut `Alt+Shift+M`
- Localization in 11 languages with RTL support (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- No data collection, no network access, no host permissions

## Build from source
Requirements: [Rust](https://rustup.rs), the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # version must match Cargo.lock
cargo xtask build
```

Then open `chrome://extensions`, enable **Developer mode**, click **Load unpacked** and select the `dist/` folder.

## How it works
`chrome.tabCapture` → offscreen document → `AudioWorklet` running Rust DSP → speakers.
Details in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privacy & Support
- **Privacy:** MonoAud processes audio 100% locally with zero data collection or network requests — see [PRIVACY.md](PRIVACY.md).
- **Support & Bugs:** Open an issue on [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

## License
Licensed under the [MIT License](LICENSE).
