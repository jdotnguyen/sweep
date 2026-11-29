import { defineConfig, devices } from '@playwright/test';

// Not the app's own dev port, so tests can run beside `tauri dev`.
const PORT = 1431;

export default defineConfig({
  testDir: 'e2e',
  testMatch: '*.spec.ts',
  outputDir: 'test-results',
  workers: 1,
  reporter: 'list',
  use: {
    // The page runs outside Tauri here, so src/lib/api.ts serves the fixture backend.
    baseURL: `http://localhost:${PORT}`,
    // Edge runs the same engine as the app's WebView2.
    ...devices['Desktop Edge'],
    channel: 'msedge',
    headless: true,
    viewport: { width: 1280, height: 820 },
  },
  webServer: {
    command: `npx vite --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}/`,
    reuseExistingServer: false,
  },
});
