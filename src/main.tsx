import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/sofia-sans-extra-condensed/700.css";
import "@fontsource/sofia-sans-extra-condensed/800.css";
import App from "./App";
import { windowsPC } from "./platform";

if (windowsPC) document.documentElement.classList.add("windows-pc");

// In dev, a plain browser (no Tauri) gets fixture-backed commands for headless screenshots. The website's
// demo (`npm run build:demo`) gets a made-up Mac in memory. The desktop build includes neither.
const ready = import.meta.env.DEV
  ? import("./devHarness")
  : import.meta.env.MODE === "demo"
    ? import("./demoBackend")
    : Promise.resolve();

ready.then(() =>
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  ),
);
