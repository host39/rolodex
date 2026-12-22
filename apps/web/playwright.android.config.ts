import { defineConfig } from "@playwright/test";
import config from "#root/playwright.config.ts";

/** The installed Android app next to a browser, both against a real server. */
export default defineConfig(config, {
  timeout: 300_000,
  projects: [
    { name: "setup", testMatch: "setup.ts" },
    { name: "android", testDir: "android", testMatch: "*.spec.ts", dependencies: ["setup"] },
  ],
});
