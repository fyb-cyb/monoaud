//! Typed message protocol between popup ⇄ service worker ⇄ offscreen.
//!
//! Messages are plain JSON objects tagged with `type` (and `target` so each
//! context can ignore messages that are not for it). Keep this file the
//! single source of truth; the JS bootstraps only forward raw values.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use wasm_bindgen::JsValue;

pub type TabId = i32;

/// Mirrors `mono_dsp::Mode` ABI values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonoMode {
    #[default]
    Average,
    EqualPower,
    LeftOnly,
    RightOnly,
}

impl MonoMode {
    #[inline]
    pub const fn abi(self) -> u32 {
        match self {
            MonoMode::Average => 0,
            MonoMode::EqualPower => 1,
            MonoMode::LeftOnly => 2,
            MonoMode::RightOnly => 3,
        }
    }

    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            MonoMode::Average => "average",
            MonoMode::EqualPower => "equal_power",
            MonoMode::LeftOnly => "left_only",
            MonoMode::RightOnly => "right_only",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "equal_power" => MonoMode::EqualPower,
            "left_only" => MonoMode::LeftOnly,
            "right_only" => MonoMode::RightOnly,
            _ => MonoMode::Average,
        }
    }
}

/// Popup UI theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Auto => "auto",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub mode: MonoMode,
    pub balance: f32,
    pub gain: f32,
    pub soft_clip: bool,
    #[serde(default)]
    pub theme: ThemeMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: MonoMode::Average,
            balance: 0.5,
            gain: 1.0,
            soft_clip: false,
            theme: ThemeMode::Auto,
        }
    }
}

impl Settings {
    /// Clamp numeric parameters to safe finite ranges.
    #[inline]
    pub fn sanitized(self) -> Self {
        Self {
            mode: self.mode,
            balance: if self.balance.is_finite() { self.balance.clamp(0.0, 1.0) } else { 0.5 },
            gain: if self.gain.is_finite() { self.gain.clamp(0.0, 2.0) } else { 1.0 },
            soft_clip: self.soft_clip,
            theme: self.theme,
        }
    }
}

fn default_true() -> bool {
    true
}

/// Popup -> service worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PopupRequest {
    GetStatus {
        tab_id: TabId,
    },
    Toggle {
        tab_id: TabId,
    },
    UpdateSettings {
        settings: Settings,
        #[serde(default = "default_true")]
        persist_sync: bool,
    },
}

/// Service worker -> popup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PopupResponse {
    Status { tab_id: TabId, active: bool, settings: Settings },
    Error { message: String },
}

/// Service worker -> offscreen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OffscreenCommand {
    Start { tab_id: TabId, stream_id: String, settings: Settings },
    Stop { tab_id: TabId },
    UpdateSettings { settings: Settings },
}

/// Offscreen -> service worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OffscreenEvent {
    Ready,
    InitFailed { message: String },
    Started { tab_id: TabId },
    Stopped { tab_id: TabId },
    Failed { tab_id: TabId, message: String },
}

/// Any message directed at the background service worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BackgroundMessage {
    Popup(PopupRequest),
    Offscreen(OffscreenEvent),
}

/// Wire envelope: `{ target: "...", ...payload }`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub target: String,
    #[serde(flatten)]
    pub payload: T,
}

/// Envelope targets used on the wire.
pub mod target {
    pub const BACKGROUND: &str = "background";
    pub const OFFSCREEN: &str = "offscreen";
}

#[derive(Serialize)]
struct EnvelopeRef<'a, T: Serialize + ?Sized> {
    target: &'a str,
    #[serde(flatten)]
    payload: &'a T,
}

/// Serialize a value into a plain JS object/value (never `Map` for flattened structs).
pub fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    value.serialize(&serializer).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Wrap `payload` in `{ target, ...payload }` as a plain JS object.
pub fn envelope_to_js<T: Serialize>(target: &str, payload: T) -> Result<JsValue, JsValue> {
    to_js(&EnvelopeRef { target, payload: &payload })
}

/// Deserialize a JS value produced by `chrome.runtime` messaging or storage.
pub fn from_js<T: DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Extract a readable error string from a `JsValue`.
pub fn js_err_to_string(err: JsValue) -> String {
    if let Some(s) = err.as_string() {
        return s;
    }
    if err.is_object() {
        if let Ok(msg) = js_sys::Reflect::get(&err, &JsValue::from_str("message")) {
            if let Some(s) = msg.as_string() {
                return s;
            }
        }
    }
    format!("{err:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_mode_abi_matches_dsp() {
        assert_eq!(MonoMode::Average.abi(), mono_dsp::Mode::Average as u32);
        assert_eq!(MonoMode::EqualPower.abi(), mono_dsp::Mode::EqualPower as u32);
        assert_eq!(MonoMode::LeftOnly.abi(), mono_dsp::Mode::LeftOnly as u32);
        assert_eq!(MonoMode::RightOnly.abi(), mono_dsp::Mode::RightOnly as u32);
    }

    #[test]
    fn mono_mode_string_round_trip() {
        for mode in
            [MonoMode::Average, MonoMode::EqualPower, MonoMode::LeftOnly, MonoMode::RightOnly]
        {
            assert_eq!(MonoMode::from_str_lossy(mode.as_str()), mode);
        }
        assert_eq!(MonoMode::from_str_lossy("unknown"), MonoMode::Average);
    }

    #[test]
    fn envelope_and_background_message_json_round_trip() {
        let env = Envelope {
            target: target::BACKGROUND.to_string(),
            payload: PopupRequest::Toggle { tab_id: 42 },
        };
        let json = serde_json::to_string(&env).unwrap();
        assert!(json.contains(r#""target":"background""#));
        assert!(json.contains(r#""type":"toggle""#));

        let decoded: BackgroundMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, BackgroundMessage::Popup(PopupRequest::Toggle { tab_id: 42 }));

        let ready_env =
            Envelope { target: target::BACKGROUND.to_string(), payload: OffscreenEvent::Ready };
        let ready_json = serde_json::to_string(&ready_env).unwrap();
        let ready_decoded: BackgroundMessage = serde_json::from_str(&ready_json).unwrap();
        assert_eq!(ready_decoded, BackgroundMessage::Offscreen(OffscreenEvent::Ready));
    }

    #[test]
    fn offscreen_command_and_popup_response_round_trip() {
        let cmd = OffscreenCommand::Start {
            tab_id: 7,
            stream_id: "stream-abc".to_string(),
            settings: Settings {
                mode: MonoMode::EqualPower,
                balance: 0.25,
                gain: 1.4,
                soft_clip: true,
                theme: ThemeMode::Dark,
            },
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: OffscreenCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, cmd);

        let resp = PopupResponse::Status { tab_id: 7, active: true, settings: Settings::default() };
        let rjson = serde_json::to_string(&resp).unwrap();
        let rparsed: PopupResponse = serde_json::from_str(&rjson).unwrap();
        assert_eq!(rparsed, resp);
    }

    #[test]
    fn settings_sanitized_clamps_out_of_range_and_non_finite() {
        let dirty = Settings {
            mode: MonoMode::EqualPower,
            balance: f32::NAN,
            gain: f32::INFINITY,
            soft_clip: true,
            theme: ThemeMode::Light,
        }
        .sanitized();
        assert_eq!(dirty.balance, 0.5);
        assert_eq!(dirty.gain, 1.0);
        assert_eq!(dirty.mode, MonoMode::EqualPower);
        assert!(dirty.soft_clip);
        assert_eq!(dirty.theme, ThemeMode::Light);

        let clamped = Settings {
            mode: MonoMode::LeftOnly,
            balance: -1.5,
            gain: 99.0,
            soft_clip: false,
            theme: ThemeMode::Auto,
        }
        .sanitized();
        assert_eq!(clamped.balance, 0.0);
        assert_eq!(clamped.gain, 2.0);
    }

    #[test]
    fn theme_mode_string_round_trip() {
        for theme in [ThemeMode::Auto, ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(ThemeMode::from_str_lossy(theme.as_str()), theme);
        }
        assert_eq!(ThemeMode::from_str_lossy("unknown"), ThemeMode::Auto);
    }

    #[test]
    fn settings_deserializes_legacy_json_without_theme_as_auto() {
        let legacy_json = r#"{"mode":"average","balance":0.5,"gain":1.0,"soft_clip":false}"#;
        let decoded: Settings = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(decoded.theme, ThemeMode::Auto);
        assert_eq!(decoded, Settings::default());
    }

    #[test]
    fn update_settings_round_trip_and_persist_sync_default() {
        let msg =
            PopupRequest::UpdateSettings { settings: Settings::default(), persist_sync: false };
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: PopupRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, msg);

        let legacy_json = r#"{"type":"update_settings","settings":{"mode":"average","balance":0.25,"gain":1.5,"soft_clip":true,"theme":"dark"}}"#;
        let legacy_decoded: PopupRequest = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(
            legacy_decoded,
            PopupRequest::UpdateSettings {
                settings: Settings {
                    mode: MonoMode::Average,
                    balance: 0.25,
                    gain: 1.5,
                    soft_clip: true,
                    theme: ThemeMode::Dark,
                },
                persist_sync: true,
            }
        );
    }

    #[test]
    fn offscreen_init_failed_and_failed_round_trip() {
        let init_failed_env = Envelope {
            target: target::BACKGROUND.to_string(),
            payload: OffscreenEvent::InitFailed { message: "boom".into() },
        };
        let init_json = serde_json::to_string(&init_failed_env).unwrap();
        assert!(init_json.contains(r#""type":"init_failed""#));
        let decoded: BackgroundMessage = serde_json::from_str(&init_json).unwrap();
        assert_eq!(
            decoded,
            BackgroundMessage::Offscreen(OffscreenEvent::InitFailed { message: "boom".into() })
        );

        let failed = OffscreenEvent::Failed { tab_id: -1, message: "boom".into() };
        let failed_json = serde_json::to_string(&failed).unwrap();
        let failed_decoded: OffscreenEvent = serde_json::from_str(&failed_json).unwrap();
        assert_eq!(failed_decoded, failed);
    }
}
