import { defineConfig } from "@playwright/test";

const PORT = process.env.PORT ?? "5181";
// A page that is already served, with a slash at its end. Without it, the built one is.
const served = process.env.PAGE;

// The tests compare the page with the program, which `PROGRAM` names.
export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  timeout: 60_000,
  reporter: "list",
  use: {
    baseURL: served ?? `http://localhost:${PORT}/`,
    viewport: { width: 1500, height: 950 },
    locale: "en-US",
    acceptDownloads: true,
  },
  ...(served
    ? {}
    : {
        webServer: {
          command: `bun run preview --port ${PORT}`,
          url: `http://localhost:${PORT}`,
          reuseExistingServer: false,
        },
      }),
});
