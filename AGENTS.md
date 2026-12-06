# AGENTS.md — Guide for AI coding agents (and humans)

This file is the entry point for vibe coding on MonoAud. Read it first.

## What this project is
A Chrome MV3 extension that converts the current tab's audio to **mono**.
All logic is Rust compiled to WebAssembly. JS exists only as tiny bootstraps.

Full design: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
Work queue: [`docs/TASKS.md`](docs/TASKS.md) — pick the first unchecked task.

## Map
| Path | What | Runs in |
|---|---|---|
| `crates/mono-dsp` | Pure downmix algorithms, `no_std`, unit tested | anywhere |
| `crates/mono-worklet` | Raw C-ABI wasm wrapping `mono-dsp` | AudioWorklet thread |
| `crates/mono-ext/src/background.rs` | Service worker logic | service worker |
| `crates/mono-ext/src/offscreen.rs` | AudioContext + per-tab audio graph | offscreen document |
| `crates/mono-ext/src/popup.rs` | Popup UI logic | popup |
| `crates/mono-ext/src/messages.rs` | **Single source of truth** for the message protocol | – |
| `crates/mono-ext/src/chrome.rs` | Hand-written `chrome.*` bindings | – |
| `crates/mono-ext/src/state.rs` | `chrome.storage` helpers | – |
| `extension/` | manifest, HTML, CSS, JS bootstraps, locales | Chrome |
| `xtask/` | `cargo xtask build | dist | clean` | dev machine / CI |

## Commands
```sh
cargo test --workspace                       # unit tests (native)
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -p mono-ext -p mono-worklet -- -D warnings
cargo fmt --all
cargo xtask build                            # -> dist/  (Load unpacked in chrome://extensions)
cargo xtask dist                             # -> target/monoaud-<ver>.zip
```

One-time setup:
```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <same as wasm-bindgen in Cargo.lock>
```

## Hard rules (do not break)
1. **JS stays thin.** Bootstrap files only load wasm and forward events. New logic goes in Rust.
2. **Listeners in JS, logic in Rust.** MV3 service workers must register listeners
   synchronously on the first tick. Add new `chrome.*.onX.addListener` calls in
   `extension/background.js` and forward to a `#[wasm_bindgen] pub async fn background_on_x`.
3. **Worklet is real-time.** In `mono-worklet` and `processor.js#process()`: no allocation,
   no logging, no panics, no locks. Buffers are allocated once.
4. **No wasm-bindgen in the worklet.** The worklet scope has no `fetch`/`TextDecoder`.
   The offscreen doc compiles `mono_worklet.wasm` and passes the `WebAssembly.Module`
   via `processorOptions.module`.
5. **`mono-dsp` is pure.** `no_std`, slice-in/slice-out, every function tested.
6. **Message protocol** changes go in `messages.rs` only (serde, `type` tag, snake_case).
   Every message carries `target: "background" | "offscreen"`.
7. **`Mode` ABI values are stable** (`0 Average, 1 EqualPower, 2 LeftOnly, 3 RightOnly`).
   Keep `mono_dsp::Mode` and `messages::MonoMode` in sync.
8. **Privacy.** No network requests, no analytics, no host permissions, no content scripts.
9. New `chrome.*` APIs → add bindings to `chrome.rs`; new `web-sys` types → add features in
   `crates/mono-ext/Cargo.toml`.
10. User-facing strings go in `extension/_locales/{en,tr}/messages.json`.

## Conventions
- TODO markers: `TODO(vX.Y): ...` matching the roadmap in `docs/TASKS.md`.
- When you finish a task: tick it in `docs/TASKS.md`, add a line to `CHANGELOG.md`,
  remove the matching `#[allow(dead_code)]` / `#[ignore]`.
- Conventional commits: `feat(dsp): ...`, `fix(offscreen): ...`, `chore(ci): ...`.

## Debugging tips
- Service worker logs: `chrome://extensions` → MonoAud → "service worker".
- Offscreen logs: `chrome://extensions` → MonoAud → "Inspect views: offscreen.html".
- After `cargo xtask build`, press the reload button on the extension card.
- `tabCapture.getMediaStreamId` needs a user gesture (popup open or keyboard shortcut).
