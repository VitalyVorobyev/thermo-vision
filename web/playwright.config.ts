import { defineConfig } from "@playwright/test";

// The built page in a browser. The tests compare it with the program, which `PROGRAM` names.
export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  timeout: 60_000,
  reporter: "list",
  use: {
    baseURL: "http://localhost:5181",
    viewport: { width: 1500, height: 950 },
    locale: "en-US",
    acceptDownloads: true,
  },
  webServer: { command: "bun run preview", url: "http://localhost:5181", reuseExistingServer: false },
});
