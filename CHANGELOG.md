# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [1.0.0] - 2026-12-11
### Added
- `mono-dsp` & `mono-worklet`: one-pole exponential parameter smoothing (`ParamSmoother`, `StereoSmoother`) to eliminate zipper/click noise during slider and mode changes.
- `mono-dsp` & `mono-worklet`: output ear routing (`OutputRoute`: `Both`, `LeftOnly`, `RightOnly`) and right-channel phase inversion (`phase_invert_right`) for fixing out-of-phase stereo cancellation.
- `mono-dsp`, `mono-worklet` & `popup`: real-time RMS/Peak level meter (`LevelMeter`) with `CLIP` alert, streamed at ~20 Hz only while the popup is connected via `chrome.runtime.connect`.
- `mono-ext` & `popup`: four quick audio presets (`Balanced`, `Single earbud`, `Podcast`, `Safe boost`), per-tab settings scope (`Global` / `This tab` stored in `chrome.storage.session`), and multi-tab active counter with one-click `Stop all`.
- `extension/_locales/*`: localized all new v1.0 controls and status messages across all 11 supported languages.
- `crates/mono-ext/tests/wasm_messages.rs`: `wasm-bindgen-test` browser round-trip tests for message envelopes and legacy settings deserialization.
- `docs/STORE_LISTING.md`: Chrome Web Store listing copy (EN/TR), permission justifications, and submission checklist.

### Changed
- Bumped workspace and extension manifest version to `1.0.0`, and updated `PRIVACY.md` for local/session per-tab settings and popup-only level metering.

## [0.5.5-pre] - 2026-12-08
### Added
- `spec/spec-process-cicd-ci.md`, `spec/spec-process-cicd-release.md`: formal CI/CD workflow specifications covering triggers, quality gates, security controls, and release validation.

### Changed
- `.github/workflows/ci.yml`: add `workflow_dispatch` trigger, non-`main` concurrency cancellation, job timeouts, `wasm-bindgen-cli` caching, and strict artifact upload with 14-day retention.
- `.github/workflows/release.yml`: scope root permissions to `contents: read` (granting `contents: write` only to `release`), add `verify` job checking tag/manifest/`Cargo.toml` version alignment and running fmt/clippy/test gates, cache `wasm-bindgen-cli`, generate SHA-256 checksums for release archives, and pass `--verify-tag` when creating releases.

## [0.5.0-pre] - 2026-12-07
### Changed
- `Cargo.toml`: enable `opt-level = 3` in release builds for `mono-dsp` and `mono-worklet` while keeping `opt-level = "s"` for `mono-ext`.
- `mono-dsp`: hoist parameter sanitization, mode/balance weight calculation, and `const SOFT_CLIP: bool` dispatch out of inner sample loops; add `process_mono` identity fast-path; switch N-channel fallback downmix to cache-friendly channel-major accumulation; add unit tests covering `LeftOnly`/`RightOnly` NaN isolation, `EqualPower`, `process_mono` fast-path, and multichannel soft clipping.
- `mono-worklet`: enable `#![cfg_attr(all(not(test), target_arch = "wasm32"), no_std)]` with `wasm32::unreachable()` panic handler and move multichannel scratch buffer into static `WorkletState` (reducing release `mono_worklet.wasm` size by ~26.7%).
- `mono-ext`: remove unused `web-sys` features, avoid string allocations in `log` and `envelope_to_js`, share `extract_tab_id`/`query_active_tab_id` in `chrome`, parallelize `storage_local`/`storage_sync`, badge updates, and offscreen `add_module` + `fetch`, compile `ArrayBuffer` directly, and cache popup DOM elements in `PopupDom`.
- `xtask`: hoist `wasm-opt` detection and run `-O3` on `mono_worklet.wasm` and `-Os` on `mono_ext_bg.wasm`.
- `.github/workflows/release.yml`: automatically pass `--prerelease` to `gh release create` for hyphenated pre-release tags.

## [0.2.0] - 2026-12-07
### Added
- 11-language localization (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`), dynamic `lang`/`dir` RTL layout support for Arabic, and Chrome Web Store SEO-optimized extension names, short names, and descriptions.
- Popup theme selector (`Auto`, `Light`, `Dark`) defaulting to browser `prefers-color-scheme` and persisted in `chrome.storage.sync`.
- `mono-dsp`: stereo downmix (`Average`, `EqualPower`, `LeftOnly`, `RightOnly`), balance & gain controls, `no_std` Padé `[3/3]` soft clipper, `process_mono`, and ITU-R BS.775 5.1/7.1 multichannel downmix with unit tests.
- `mono-worklet` & `processor.js`: allocation-free real-time `mono_process`, channel `Float32Array` view caching, and live `params` port message handling.
- `mono-ext`: `offscreen` per-tab Web Audio graph lifecycle, `background` service worker (`tabCapture`, offscreen document coordination, `"M"` badge, `Alt+Shift+M` command, `tabs.onRemoved` cleanup), `chrome.storage.{session,sync}` persistence, and localized popup UI with mode/balance/volume/soft-limiter controls and error reporting.
- Extension icons (`16`/`32`/`48`/`128` PNGs) wired into `manifest.json`, and `xtask dist` manifest version reading.
- Project skeleton: Cargo workspace (`mono-dsp`, `mono-worklet`, `mono-ext`, `xtask`), MV3 extension shell, CI and release workflows.

### Fixed
- Preserve volume (gain) and balance values when toggling mono on/off by persisting slider drags to `chrome.storage.local`, committing to `chrome.storage.sync` on release/discrete changes to avoid `storage.sync` write-rate quota exhaustion, and caching active settings in the service worker.
