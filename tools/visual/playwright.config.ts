// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// Local-only visual check: the private design (never uploaded) against our build.
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  // prod.spec.ts runs against the live site, only through prod.config.ts.
  testIgnore: 'prod.spec.ts',
  timeout: 20 * 60_000,
  workers: 3,
  reporter: [['list']],
  snapshotPathTemplate: '{testDir}/baselines/{arg}{ext}',
  updateSnapshots: 'none',
  use: { channel: 'chrome', headless: true, reducedMotion: 'reduce' },
  webServer: [
    {
      command: 'trunk serve --config ../../crates/web/Trunk.toml --port 8080',
      url: 'http://127.0.0.1:8080/',
      reuseExistingServer: true,
      timeout: 300_000,
    },
    {
      command: 'python3 -m http.server 8766 --bind 127.0.0.1 --directory "../../Network toolkit UI design"',
      url: 'http://127.0.0.1:8766/WhatsMyIP.dc.html',
      reuseExistingServer: true,
    },
  ],
});
