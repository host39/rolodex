import { defineConfig } from "@playwright/test";
import config from "#root/playwright.config.ts";

/** The installed Linux app next to a browser, both against a real server. */
export default defineConfig(config, {
  timeout: 120_000,
  projects: [
    { name: "setup", testMatch: "setup.ts" },
    { name: "linux", testDir: "linux", testMatch: "*.spec.ts", dependencies: ["setup"] },
  ],
});
