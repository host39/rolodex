import { defineConfig } from "@playwright/test";

const port = Number(process.env.ROLODEX_TEST_PORT || 4173);
const url = `http://127.0.0.1:${port}`;

export default defineConfig({
  testDir: "tests",
  workers: 1,
  use: {
    baseURL: url,
    launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
  },
  webServer: {
    command: `npm run preview -- --host 127.0.0.1 --port ${port} --strictPort`,
    url,
  },
});
