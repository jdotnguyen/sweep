import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  test: {
    include: ['src/**/*.test.ts', 'scripts/**/*.test.ts'],
    environment: 'jsdom',
    setupFiles: ['src/test-setup.ts'],
  },
  // Keep Rust errors on screen when `tauri dev` runs Vite beside cargo.
  clearScreen: false,
  server: {
    // tauri.conf.json's devUrl points here.
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    // The only browser is the system WebView (WebView2 on Windows).
    target: 'chrome120',
  },
});
