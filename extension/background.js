// Service worker bootstrap. Keep this file tiny: all logic lives in Rust
// (crates/mono-ext/src/background.rs).
//
// MV3 rule: listeners MUST be registered synchronously on the first tick,
// otherwise events that wake the worker are lost. So we register them here
// and forward to Rust once wasm is initialized.

import init, {
  background_start,
  background_on_message,
  background_on_command,
  background_on_tab_removed,
  background_on_storage_changed,
} from "./pkg/mono_ext.js";

const ready = init().then(() => background_start());

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender?.id !== chrome.runtime.id) return false;
  if (message?.target !== "background") return false;
  ready
    .then(() => background_on_message(message, sender))
    .then(sendResponse)
    .catch((err) => sendResponse({ type: "error", message: String(err) }));
  return true; // async response
});

chrome.commands.onCommand.addListener((command, tab) => {
  ready.then(() => background_on_command(command, tab)).catch(console.error);
});

chrome.tabs.onRemoved.addListener((tabId) => {
  ready.then(() => background_on_tab_removed(tabId)).catch(console.error);
});

chrome.storage.onChanged.addListener((changes, areaName) => {
  if (areaName !== "sync" || !changes?.settings) return;
  ready
    .then(() => background_on_storage_changed(changes.settings.newValue))
    .catch(console.error);
});
