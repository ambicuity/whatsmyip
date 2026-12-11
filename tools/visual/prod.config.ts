// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// Local-only end-to-end run against the LIVE production site. No local servers.
// Run: npx playwright test -c prod.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  testMatch: 'prod.spec.ts',
  outputDir: 'test-results/prod',
  timeout: 5 * 60_000,
  workers: 1,
  fullyParallel: false,
  retries: 0,
  reporter: [['list']],
  use: {
    headless: true,
    viewport: { width: 1440, height: 900 },
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'chromium', use: { browserName: 'chromium', channel: 'chrome' } },
    { name: 'firefox', use: { browserName: 'firefox' } },
  ],
});
