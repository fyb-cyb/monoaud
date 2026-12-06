//! # mono-ext
//!
//! All extension logic, compiled with wasm-bindgen (`--target web`) to
//! `dist/pkg/mono_ext.js` + `mono_ext_bg.wasm`.
//!
//! Each extension context has its own entry point, called by a tiny JS
//! bootstrap file in `extension/`:
//!
//! | Context          | JS bootstrap               | Rust module     |
//! |------------------|----------------------------|-----------------|
//! | Service worker   | `background.js`            | [`background`]  |
//! | Offscreen doc    | `offscreen.js`             | [`offscreen`]   |
//! | Popup            | `popup/popup.js`           | [`popup`]       |

use wasm_bindgen::prelude::*;

pub mod background;
pub mod chrome;
pub mod messages;
pub mod offscreen;
pub mod popup;
pub mod state;

/// Shared init for every context (panic hook, logging).
pub(crate) fn init_common() {
    console_error_panic_hook::set_once();
}

/// Log helper usable from any context.
pub(crate) fn log(msg: &str) {
    web_sys::console::log_1(&JsValue::from_str(&format!("[monoaud] {msg}")));
}
