// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// Home and Your IP Info at 1440, 1024 and 390 px in dark and light: the design against our
// build. Our build gets a test-only /api/ip answer (the design's own sample values, so the
// text lines up); it is never shipped. Canvases animate and are hidden on both sides;
// values that differ on purpose (measured here, "not available" until a tool runs) are
// covered identically on both screenshots.
import { expect, test, type Page } from '@playwright/test';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const OURS = 'http://127.0.0.1:8080/';
const DESIGN = 'http://127.0.0.1:8766/WhatsMyIP.dc.html';
const WIDTHS = [1440, 1024, 390];
const THEMES = [['dark', 'Night'], ['light', 'Light']] as const;
const HEIGHT = 900;
const MAX_DIFF = 0.02;
const BASELINES = join(__dirname, 'baselines');
/// Fail fast with the step's name instead of hanging until the test times out.
const STEP = { timeout: 5_000 };
/// Theme buttons only pick a theme; skip the stability wait, which can stall while canvases animate.
const PICK = { ...STEP, force: true };

const FIXTURE = {
  ip: '203.0.113.142', ipv6: '2606:4700:4700::1111', asn: 'AS13335 (Cloudflare)', asn_number: 13335,
  org: 'Cloudflare Network', location: 'San Francisco, CA, US', city: 'San Francisco', region: 'CA',
  country: 'United States', country_code: 'US', lat: 37.7749, lng: -122.4194,
  timezone: 'America/Los_Angeles', privacy: null, latency_ms: null,
};

interface Screen { name: string; hash: string; nav: string | null; cover: string[] }

/// Elements whose value is measured live or reads "not available" until a tool runs.
const SCREENS: Screen[] = [
  {
    name: 'home', hash: '#/', nav: null,
    cover: ['.home-identity .home-sub >> nth=0', '[data-control=arcs] .home-switch-hint',
      '.home-arcs-label', '.home-speed', '.home-check >> nth=0', '.home-check >> nth=1', '.home-check >> nth=2'],
  },
  {
    name: 'ip-info', hash: '#/tool/Your%20IP%20Info', nav: 'ALL TOOLS',
    cover: ['.ii-summary', '.ii-stats', '.ii-leak', '.ii-edges', '.ii-sec'],
  },
];

const settle = (page: Page, ms = 400) => page.waitForTimeout(ms);

async function stubApi(page: Page) {
  await page.route('**/api/ip', r => r.fulfill({ json: FIXTURE }));
  await page.route('**/api/health', r => r.fulfill({ json: { status: 'ok' } }));
}

async function hideCanvases(page: Page) {
  await page.addStyleTag({ content: 'canvas{visibility:hidden !important}' });
}

/// Removes what the build drops by decision (sponsor strip, floating buttons) and lets
/// the design re-fit without them.
async function hideRemoved(page: Page) {
  await page.evaluate(() => {
    document.querySelectorAll('[data-screen-label="Sponsors"]').forEach(e => ((e as HTMLElement).style.display = 'none'));
    for (const title of ['Hide IP addresses', 'Copy share link', 'Snapshot history', 'Search tools']) {
      document.querySelectorAll(`button[title="${title}"]`).forEach(b => {
        let el: HTMLElement | null = b as HTMLElement;
        while (el && getComputedStyle(el).position !== 'fixed') el = el.parentElement;
        if (el) el.style.display = 'none';
      });
    }
    window.dispatchEvent(new Event('resize'));
  });
}

async function openDesign(page: Page, s: Screen, width: number, themeTitle: string) {
  await page.setViewportSize({ width, height: HEIGHT });
  await page.goto('about:blank');
  await page.goto(DESIGN);
  await page.waitForSelector('button[title="Night"]');
  await settle(page, 800);
  // The design starts with PING TRACE off; our saved default (the design's Settings
  // defaults) has it on.
  await page.getByText('PING TRACE', { exact: true }).first().dispatchEvent('click', undefined, STEP);
  if (s.nav) {
    // Nav items carry their label as a title; the label text is hidden on narrow headers.
    await page.locator(`[title="${s.nav}"]`).first().dispatchEvent('click', undefined, STEP);
    await settle(page, 800);
    // On narrow screens the design opens the tool drawer with the dashboard and it does
    // not close from a script; our build starts with it closed. Hide the drawer and its
    // scrim so the tool itself is compared.
    if (width < 900) {
      await page.evaluate(() => {
        for (const el of document.querySelectorAll<HTMLElement>('aside, div')) {
          const cs = getComputedStyle(el);
          const r = el.getBoundingClientRect();
          const scrim = cs.position === 'fixed' && r.width >= innerWidth - 1 && r.height >= innerHeight - 70 && el.tagName === 'DIV';
          if ((el.tagName === 'ASIDE' && cs.position === 'fixed') || scrim) el.style.display = 'none';
        }
      });
      await settle(page);
    }
  }
  await page.locator(`button[title="${themeTitle}"]`).first().click(PICK);
}

interface Rect { x: number; y: number; width: number; height: number }

async function coverRects(page: Page, s: Screen): Promise<Rect[]> {
  const sels = ['.hdr-brand', '.hdr-search', ...s.cover];
  const rects = await Promise.all(sels.map(async sel => (await page.locator(sel).first().boundingBox(STEP).catch(() => null)) ?? undefined));
  return rects.filter((r): r is Rect => !!r && r.width > 0);
}

async function cover(page: Page, rects: Rect[]) {
  await page.evaluate(rs => {
    for (const r of rs) {
      const d = document.createElement('div');
      Object.assign(d.style, {
        position: 'fixed', left: `${r.x}px`, top: `${r.y}px`, width: `${r.width}px`,
        height: `${r.height}px`, background: '#ff00ff', zIndex: '2147483647',
      });
      document.body.appendChild(d);
    }
  }, rects);
}

for (const width of WIDTHS) {
  for (const [theme, title] of THEMES) {
    test(`home and Your IP Info at ${width}px, ${theme}`, async ({ browser }) => {
      mkdirSync(BASELINES, { recursive: true });
      const ours = await (await browser.newContext({ colorScheme: theme })).newPage();
      await stubApi(ours);
      const design = await (await browser.newContext({ colorScheme: theme })).newPage();
      for (const s of SCREENS) {
        const name = `${width}-${theme}-live-${s.name}`;
        await ours.setViewportSize({ width, height: HEIGHT });
        await ours.goto('about:blank');
        await ours.goto(OURS + s.hash);
        await ours.waitForSelector(s.name === 'home' ? '.home-identity' : '.ii');
        await ours.locator(`button[title="${title}"]`).first().click(PICK);
        await hideCanvases(ours);
        await ours.evaluate(() => document.fonts.ready);
        await settle(ours, 1600);
        const rects = await coverRects(ours, s);
        await cover(ours, rects);
        const mine = await ours.screenshot({ animations: 'disabled' });

        await openDesign(design, s, width, title);
        await hideRemoved(design);
        await hideCanvases(design);
        await design.evaluate(() => document.fonts.ready);
        await settle(design, 1600);
        await cover(design, rects);
        writeFileSync(join(BASELINES, `${name}.png`), await design.screenshot({ animations: 'disabled' }));

        expect.soft(mine, s.name).toMatchSnapshot(`${name}.png`, { maxDiffPixelRatio: MAX_DIFF });
      }
    });
  }
}
