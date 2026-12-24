import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: "./e2e",
  testMatch: '**/*.e2e.js',
  projects: [{ name: "chromium", use: { browserName: "chromium" } }],
  webServer: {
    command: 'npm run dev -- --port 4178 --strictPort',
    url: 'http://127.0.0.1:4178',
  },
  use: {
    baseURL: 'http://127.0.0.1:4178',
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
})
