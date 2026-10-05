import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/sofia-sans-extra-condensed/700.css";
import "@fontsource/sofia-sans-extra-condensed/800.css";
import App from "./App";

// In dev, a plain browser (no Tauri) gets fixture-backed commands for headless screenshots.
const ready = import.meta.env.DEV ? import("./devHarness") : Promise.resolve();

ready.then(() =>
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  ),
);
