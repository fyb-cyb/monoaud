// Popup bootstrap. Logic lives in crates/mono-ext/src/popup.rs.
import init, { popup_start, popup_on_meter } from "../pkg/mono_ext.js";

const ready = init()
  .then(() => popup_start())
  .catch((err) => {
    const textEl = document.getElementById("error-text") || document.getElementById("error");
    textEl.textContent = String(err);
    document.getElementById("error").hidden = false;
  });

chrome.runtime.onMessage.addListener((message, sender) => {
  if (sender?.id !== chrome.runtime.id) return false;
  if (message?.target !== "popup") return false;
  ready.then(() => popup_on_meter(message)).catch(() => {});
  return false;
});
