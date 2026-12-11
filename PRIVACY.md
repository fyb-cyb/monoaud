# Privacy Policy

MonoAud does **not** collect, store externally, transmit, or sell any personal data, browsing history, or audio.

## Local Processing & No Remote Code
- Tab audio is processed entirely locally inside your browser in real time using bundled Rust/WebAssembly inside an `AudioWorklet`, and is never recorded or sent anywhere.
- Live output level metering (RMS/peak/clipping) is computed locally in memory only while the extension popup is open.
- The extension makes **no** network requests, uses **no** analytics or telemetry, executes **no** remote code, and shares **no** data with third parties.

## Storage
- **User preferences** (mono mode, output ear routing, phase invert, balance, volume, soft limiter, and theme) are saved locally with `chrome.storage.local` and synced across your devices via `chrome.storage.sync` only if you have Chrome Sync enabled.
- **Active tab state & per-tab session overrides** (which tabs currently have mono enabled and any temporary per-tab settings) are kept in `chrome.storage.session` and cleared automatically when the browser closes.

## Permissions
- `tabCapture` — capture the current tab's audio stream to downmix it to mono locally in real time.
- `offscreen` — host an `AudioContext` and `AudioWorklet` in an offscreen document to process tab audio in Manifest V3.
- `storage` — persist your audio settings and active mono tab state across service worker restarts.

## Contact & Support
If you have questions or privacy concerns:
- Open an issue on [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues)
- Email the publisher at [fyb2099@gmail.com](mailto:fyb2099@gmail.com)
