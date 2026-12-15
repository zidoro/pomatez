import React from "react";
import ReactDOM from "react-dom";
import { Provider } from "react-redux";
import store from "store";
import { startStateSync } from "store/stateSync";
import { hasEngine } from "timer/engineClient";
import App from "./App";
import PopoverApp from "./popover/PopoverApp";

import "index.css";
import "./extensions";
import "./i18n";

/** Which app window this page is running in ("main" or "popover"). */
function windowLabel(): string {
  try {
    // Set by Tauri before the page's scripts run.
    return (
      (window as any).__TAURI_INTERNALS__?.metadata?.currentWindow
        ?.label ?? "main"
    );
  } catch {
    return "main";
  }
}

const label = windowLabel();
const isPopover = label === "popover";

if (hasEngine()) {
  startStateSync(store, label, !isPopover);
}

ReactDOM.render(
  <Provider store={store}>
    {isPopover ? <PopoverApp /> : <App />}
  </Provider>,
  document.getElementById("app")
);
