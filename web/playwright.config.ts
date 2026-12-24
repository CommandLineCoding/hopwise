import { defineConfig } from '@playwright/test';

// The tests open the built site, so run `pnpm build` first. Set HOPWISE_CHROMIUM to use a browser that is
// already installed instead of the one that Playwright downloads.
export default defineConfig({
  testDir: 'e2e',
  testMatch: '*.spec.ts',
  timeout: 60_000,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? 'github' : 'list',
  use: {
    baseURL: 'http://localhost:4175',
    viewport: { width: 1440, height: 900 },
    screenshot: 'only-on-failure',
    launchOptions: {
      executablePath: process.env.HOPWISE_CHROMIUM || undefined,
      // The canvas needs WebGL, which a machine without a graphics card gets from the software renderer.
      args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
    },
  },
  webServer: { command: 'node e2e/serve.mjs', url: 'http://localhost:4175', reuseExistingServer: !process.env.CI },
});
