import { defineConfig } from "@playwright/test";

const port = Number(process.env.ROLODEX_TEST_PORT || 4173);
/** The first account of the server needs it. */
const setupToken = "browser-tests-setup-token";
// Security keys need a name, so this is no address in numbers.
const url = `http://localhost:${port}`;

export default defineConfig({
  testDir: "tests",
  // Each test has accounts of its own.
  fullyParallel: true,
  use: {
    baseURL: url,
    launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
  },
  projects: [
    { name: "setup", testMatch: "setup.ts" },
    { name: "browser", testMatch: "*.spec.ts", dependencies: ["setup"] },
  ],
  metadata: { setupToken },
  webServer: {
    command: "bash ../../scripts/test-server.sh",
    env: { PORT: String(port), AUTH_PUBLIC_URL: url, AUTH_SETUP_TOKEN: setupToken },
    url: `${url}/ready`,
    timeout: 600_000,
    stdout: "pipe",
  },
});
