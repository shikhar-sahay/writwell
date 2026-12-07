import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./workstation",
  testMatch: "*.spec.mjs",
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 180_000,
  expect: { timeout: 12_000 },
  outputDir: "./test-results/workstation",
  reporter: "list",
  use: {
    ...devices["Desktop Chrome"],
    viewport: { width: 1440, height: 900 },
    screenshot: "only-on-failure",
    actionTimeout: 12_000,
    navigationTimeout: 15_000,
  },
});
