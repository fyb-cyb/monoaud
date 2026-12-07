# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]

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
