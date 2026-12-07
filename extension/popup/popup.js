// Popup bootstrap. Logic lives in crates/mono-ext/src/popup.rs.
import init, { popup_start } from "../pkg/mono_ext.js";

init()
  .then(() => popup_start())
  .catch((err) => {
    const textEl = document.getElementById("error-text") || document.getElementById("error");
    textEl.textContent = String(err);
    document.getElementById("error").hidden = false;
  });
