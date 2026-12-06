# MonoAud

> Convert the current Chrome tab's audio to **mono**. Written in Rust, compiled to WebAssembly. Open source.

[Türkçe](README.tr.md)

**Status:** 🚧 early development — skeleton only. See [docs/TASKS.md](docs/TASKS.md).

## Why?
- Hearing loss in one ear
- Using a single earbud
- Badly mixed stereo (e.g. instruments panned to one side)

Windows/macOS have a system-wide mono switch. MonoAud does it **per tab**.

## Features (planned)
- One-click mono for the current tab
- Modes: average, equal-power, left only, right only
- Balance & volume control
- 5.1 / 7.1 downmix
- Keyboard shortcut `Alt+Shift+M`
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

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

## License
Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
