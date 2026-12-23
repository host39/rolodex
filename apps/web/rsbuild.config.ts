import path from "node:path";
import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";
import { pluginPwa } from "#pwa";

export default defineConfig({
  plugins: [
    pluginReact(),
    pluginPwa({ serverPaths: ["/api", "/health", "/.well-known", "/ready"] }),
  ],
  html: {
    title: "Rolodex",
    template: "./src/index.html",
    tags: [{ tag: "link", attrs: { rel: "manifest", href: "/manifest.webmanifest" } }],
    meta: {
      "theme-color-light": {
        name: "theme-color",
        content: "#f4f1ea",
        media: "(prefers-color-scheme: light)",
      },
      "theme-color-dark": {
        name: "theme-color",
        content: "#12181d",
        media: "(prefers-color-scheme: dark)",
      },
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
