import { readFile } from "node:fs/promises";
import path from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

const host = process.env.TAURI_DEV_HOST;

/**
 * Dev server only: serves real-scan fixtures from ./dev-fixtures (written by the
 * `dev_fixtures` example) for the browser screenshot harness. Kept out of `public/`
 * so they can never be copied into a build.
 */
const devFixtures: Plugin = {
  name: "dev-fixtures",
  apply: "serve",
  configureServer(server) {
    server.middlewares.use("/dev-fixtures", async (request, response) => {
      const file = path.join(server.config.root, "dev-fixtures", path.basename(request.url ?? ""));
      try {
        response.setHeader("Content-Type", "application/json");
        response.end(await readFile(file));
      } catch {
        response.statusCode = 404;
        response.end();
      }
    });
  },
};

/** The website's demo page: its own title, and kept out of search results (the pages around it explain it). */
const demoPage: Plugin = {
  name: "demo-page",
  apply: "build",
  transformIndexHtml(html, context) {
    if (context.server || process.env.npm_lifecycle_event !== "build:demo") return html;
    return html
      .replace(/<title>.*<\/title>/, "<title>StorageJanitor demo</title>")
      .replace("</head>", '  <meta name="robots" content="noindex" />\n  </head>');
  },
};

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [react(), devFixtures, demoPage],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
