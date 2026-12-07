// Offscreen document bootstrap. Logic lives in
// crates/mono-ext/src/offscreen.rs.

import init, { offscreen_start, offscreen_on_message } from "./pkg/mono_ext.js";

const ready = init()
  .then(() => offscreen_start())
  .catch((err) => {
    chrome.runtime
      .sendMessage({
        target: "background",
        type: "init_failed",
        message: String(err),
      })
      .catch(() => {});
    throw err;
  });

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender?.id !== chrome.runtime.id) return false;
  if (message?.target !== "offscreen") return false;
  ready
    .then(() => offscreen_on_message(message))
    .then(sendResponse)
    .catch((err) =>
      sendResponse({
        type: "failed",
        tab_id: typeof message?.tab_id === "number" ? message.tab_id : -1,
        message: String(err),
      }),
    );
  return true;
});
