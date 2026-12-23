import { defineConfig, devices } from "@playwright/test";

// Runs against an already running, freshly seeded stack (see docs/HOW-TO.md):
// API on :8080 and the web app on E2E_BASE_URL (default: `npm run preview` on :4173).
const chromePath = process.env.PW_CHROME_PATH;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["github"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: process.env.E2E_BASE_URL ?? "http://localhost:4173",
    timezoneId: "Asia/Kuala_Lumpur",
    trace: "retain-on-failure",
    launchOptions: chromePath ? { executablePath: chromePath } : {},
  },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] }, grepInvert: /@mobile/ },
    { name: "mobile", use: { ...devices["Pixel 7"] }, grep: /@mobile/ },
  ],
});
