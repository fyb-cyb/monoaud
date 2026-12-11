#![cfg(target_arch = "wasm32")]

use mono_ext::messages::{
    envelope_to_js, from_js, target, to_js, AudioPreset, BackgroundMessage, Envelope, MeterFrame,
    MonoMode, OffscreenCommand, OffscreenEvent, OutputRoute, PopupRequest, PopupResponse, Settings,
    ThemeMode,
};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn popup_request_and_response_js_round_trip() {
    let settings = AudioPreset::Podcast.apply(ThemeMode::Dark);
    let req = PopupRequest::UpdateSettings { tab_id: Some(42), settings, persist_sync: false };
    let js = envelope_to_js(target::BACKGROUND, req.clone()).expect("serialize envelope");
    let decoded: Envelope<PopupRequest> = from_js(js).expect("deserialize envelope");
    assert_eq!(decoded.target, target::BACKGROUND);
    assert_eq!(decoded.payload, req);

    let resp = PopupResponse::Status {
        tab_id: 42,
        active: true,
        settings,
        active_tab_count: 3,
        tab_has_override: true,
    };
    let resp_js = to_js(&resp).expect("serialize status");
    let decoded_resp: PopupResponse = from_js(resp_js).expect("deserialize status");
    assert_eq!(decoded_resp, resp);
}

#[wasm_bindgen_test]
fn offscreen_and_meter_js_round_trip() {
    let cmd = OffscreenCommand::UpdateSettings {
        tab_id: None,
        exclude_tabs: vec![7, 11],
        settings: Settings {
            mode: MonoMode::EqualPower,
            balance: 0.35,
            gain: 1.5,
            soft_clip: true,
            output_route: OutputRoute::LeftOnly,
            phase_invert_right: true,
            theme: ThemeMode::Light,
        },
    };
    let cmd_js = envelope_to_js(target::OFFSCREEN, cmd.clone()).expect("serialize cmd");
    let decoded_cmd: Envelope<OffscreenCommand> = from_js(cmd_js).expect("deserialize cmd");
    assert_eq!(decoded_cmd.target, target::OFFSCREEN);
    assert_eq!(decoded_cmd.payload, cmd);

    let ev_js = envelope_to_js(target::BACKGROUND, OffscreenEvent::Started { tab_id: 7 })
        .expect("serialize event");
    let bg_msg: BackgroundMessage = from_js(ev_js).expect("deserialize bg msg");
    assert_eq!(bg_msg, BackgroundMessage::Offscreen(OffscreenEvent::Started { tab_id: 7 }));

    let frame = MeterFrame { tab_id: 7, peak: 0.91, rms: 0.45, clipped: true };
    let frame_js = envelope_to_js(target::POPUP, frame).expect("serialize meter frame");
    let decoded_frame: Envelope<MeterFrame> = from_js(frame_js).expect("deserialize meter frame");
    assert_eq!(decoded_frame.target, target::POPUP);
    assert_eq!(decoded_frame.payload, frame);
}

#[wasm_bindgen_test]
fn legacy_settings_js_defaults() {
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&obj, &"mode".into(), &"right_only".into());
    let _ = js_sys::Reflect::set(&obj, &"balance".into(), &0.5.into());
    let _ = js_sys::Reflect::set(&obj, &"gain".into(), &1.0.into());
    let _ = js_sys::Reflect::set(&obj, &"soft_clip".into(), &false.into());

    let decoded: Settings = from_js(obj.into()).expect("deserialize legacy settings");
    assert_eq!(decoded.mode, MonoMode::RightOnly);
    assert_eq!(decoded.output_route, OutputRoute::Both);
    assert!(!decoded.phase_invert_right);
    assert_eq!(decoded.theme, ThemeMode::Auto);
}
