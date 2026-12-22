import path from "node:path";
import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";

export default defineConfig({
  plugins: [pluginReact()],
  html: {
    title: "Rolodex",
    template: "./src/index.html",
    meta: {
      viewport: "width=device-width, initial-scale=1, viewport-fit=cover",
      referrer: "no-referrer",
    },
  },
  // The server only allows files from its own origin, so nothing may become a data URL.
  output: { dataUriLimit: 0 },
  server: { port: 4000, proxy: { "/api": "http://127.0.0.1:3000" } },
  resolve: {
    alias: { "@web": path.join(import.meta.dirname, "src") },
  },
});
