//! Typed message protocol between popup ⇄ service worker ⇄ offscreen.
//!
//! Messages are plain JSON objects tagged with `type` (and `target` so each
//! context can ignore messages that are not for it). Keep this file the
//! single source of truth; the JS bootstraps only forward raw values.

use serde::{Deserialize, Serialize};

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
    pub fn abi(self) -> u32 {
        match self {
            MonoMode::Average => 0,
            MonoMode::EqualPower => 1,
            MonoMode::LeftOnly => 2,
            MonoMode::RightOnly => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub mode: MonoMode,
    pub balance: f32,
    pub gain: f32,
    pub soft_clip: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { mode: MonoMode::Average, balance: 0.5, gain: 1.0, soft_clip: false }
    }
}

/// Popup -> service worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PopupRequest {
    GetStatus { tab_id: TabId },
    Toggle { tab_id: TabId },
    UpdateSettings { settings: Settings },
}

/// Service worker -> popup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PopupResponse {
    Status { tab_id: TabId, active: bool, settings: Settings },
    Error { message: String },
}

/// Service worker -> offscreen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OffscreenCommand {
    Start { tab_id: TabId, stream_id: String, settings: Settings },
    Stop { tab_id: TabId },
    UpdateSettings { settings: Settings },
}

/// Offscreen -> service worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OffscreenEvent {
    Ready,
    Started { tab_id: TabId },
    Stopped { tab_id: TabId },
    Failed { tab_id: TabId, message: String },
}

/// Envelope used on the wire: `{ target: "...", ...payload }`.
pub mod target {
    pub const BACKGROUND: &str = "background";
    pub const OFFSCREEN: &str = "offscreen";
}
