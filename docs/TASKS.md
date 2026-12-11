# Tasks

Pick the first unchecked task, implement it, tick it, update `CHANGELOG.md`.
Each task lists the files to touch and how to verify it.

## v0.1 — Mono works in one tab

- [x] **Toolchain check** — `cargo test --workspace` and `cargo xtask build` succeed on the skeleton.
- [x] **DSP: stereo modes** — implement `downmix_stereo` for all `Mode`s + balance + gain.
  Files: `crates/mono-dsp/src/lib.rs`. Verify: un-`#[ignore]` tests, add tests for each mode.
- [x] **DSP: soft clip** — tanh-style soft clipper when `params.soft_clip`. Add tests.
- [x] **DSP: multichannel** — `downmix_multichannel` for 1, 2, 6, 8 channels (ITU-R BS.775).
  Files: `lib.rs`, `layout.rs`.
- [x] **Worklet: process** — implement `mono_process` in `crates/mono-worklet/src/lib.rs`.
- [x] **Worklet JS** — create channel views, copy in → `mono_process` → copy out.
  File: `extension/worklet/processor.js`.
- [x] **Offscreen: init** — AudioContext, `addModule`, compile worklet wasm, send `Ready`.
  File: `crates/mono-ext/src/offscreen.rs`.
- [x] **Offscreen: start/stop tab** — `getUserMedia` with tab stream id, build graph, per-tab map.
- [x] **Background: offscreen lifecycle** — `ensure_offscreen_document`, wait for `Ready`.
- [x] **Background: toggle** — `getMediaStreamId`, send `Start`/`Stop`, badge "M".
- [x] **Background: tab closed** — stop on `tabs.onRemoved`; close offscreen when idle.
- [x] **State** — persist active tabs in `chrome.storage.session`.
- [x] **Popup: toggle** — query active tab, show status, toggle button.
- [ ] **Manual test** — YouTube stereo test video, both earbuds get identical audio.

## v0.2 — Settings & UX

- [x] Popup: mode select, balance and volume sliders → `UpdateSettings`.
- [x] Persist settings in `chrome.storage.sync`; apply to running tabs.
- [x] Worklet: handle `params` port messages.
- [x] Keyboard shortcut `toggle-mono` (Alt+Shift+M).
- [x] Multiple tabs simultaneously.
- [x] Error display in popup (`#error`).

## v0.3 — Polish & release

- [x] i18n: fill `[data-i18n]` elements in popup from `chrome.i18n`.
- [x] Icons (16/32/48/128) + manifest entries.
- [ ] README screenshots / GIF.
- [x] `wasm-bindgen-test` headless tests for `mono-ext` message (de)serialization.
- [ ] Tag `v0.3.0` → verify GitHub Release zip.

## v1.0 — Features & Chrome Web Store

- [x] Advanced DSP: parameter smoothing, output ear routing (`Both`/`Left`/`Right`), right-channel phase invert.
- [x] Live output level meter (RMS/Peak + clipping alert) active only while popup is open.
- [x] Built-in audio presets (`Balanced`, `Single earbud`, `Podcast`, `Safe boost`).
- [x] Multi-tab controls (active tab count, Stop all) and `Global` / `This tab` settings scope.
- [x] Store listing text (EN/TR), permission justifications (`docs/STORE_LISTING.md`), privacy policy (`PRIVACY.md`).
- [ ] Capture store screenshots and publish.
