# Tasks

Pick the first unchecked task, implement it, tick it, update `CHANGELOG.md`.
Each task lists the files to touch and how to verify it.

## v0.1 — Mono works in one tab

- [ ] **Toolchain check** — `cargo test --workspace` and `cargo xtask build` succeed on the skeleton.
- [ ] **DSP: stereo modes** — implement `downmix_stereo` for all `Mode`s + balance + gain.
  Files: `crates/mono-dsp/src/lib.rs`. Verify: un-`#[ignore]` tests, add tests for each mode.
- [ ] **DSP: soft clip** — tanh-style soft clipper when `params.soft_clip`. Add tests.
- [ ] **DSP: multichannel** — `downmix_multichannel` for 1, 2, 6, 8 channels (ITU-R BS.775).
  Files: `lib.rs`, `layout.rs`.
- [ ] **Worklet: process** — implement `mono_process` in `crates/mono-worklet/src/lib.rs`.
- [ ] **Worklet JS** — create channel views, copy in → `mono_process` → copy out.
  File: `extension/worklet/processor.js`.
- [ ] **Offscreen: init** — AudioContext, `addModule`, compile worklet wasm, send `Ready`.
  File: `crates/mono-ext/src/offscreen.rs`.
- [ ] **Offscreen: start/stop tab** — `getUserMedia` with tab stream id, build graph, per-tab map.
- [ ] **Background: offscreen lifecycle** — `ensure_offscreen_document`, wait for `Ready`.
- [ ] **Background: toggle** — `getMediaStreamId`, send `Start`/`Stop`, badge "M".
- [ ] **Background: tab closed** — stop on `tabs.onRemoved`; close offscreen when idle.
- [ ] **State** — persist active tabs in `chrome.storage.session`.
- [ ] **Popup: toggle** — query active tab, show status, toggle button.
- [ ] **Manual test** — YouTube stereo test video, both earbuds get identical audio.

## v0.2 — Settings & UX

- [ ] Popup: mode select, balance and volume sliders → `UpdateSettings`.
- [ ] Persist settings in `chrome.storage.sync`; apply to running tabs.
- [ ] Worklet: handle `params` port messages.
- [ ] Keyboard shortcut `toggle-mono` (Alt+Shift+M).
- [ ] Multiple tabs simultaneously.
- [ ] Error display in popup (`#error`).

## v0.3 — Polish & release

- [ ] i18n: fill `[data-i18n]` elements in popup from `chrome.i18n`.
- [ ] Icons (16/32/48/128) + manifest entries.
- [ ] README screenshots / GIF.
- [ ] `wasm-bindgen-test` headless tests for `mono-ext` message (de)serialization.
- [ ] Tag `v0.3.0` → verify GitHub Release zip.

## v1.0 — Chrome Web Store

- [ ] Store listing text (EN/TR), screenshots, privacy policy link (`PRIVACY.md`).
- [ ] Publish.
