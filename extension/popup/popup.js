// Popup bootstrap. Logic lives in crates/mono-ext/src/popup.rs.
import init, { popup_start } from "../pkg/mono_ext.js";

init()
  .then(() => popup_start())
  .catch((err) => {
    const el = document.getElementById("error");
    el.textContent = String(err);
    el.hidden = false;
  });
