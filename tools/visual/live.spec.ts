// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// Home, Your IP Info, IP Calculator and Whois at 1440, 1024 and 390 px in dark and light: the design against our
// build. Our build gets test-only API answers (the design's own sample values, so the
// text lines up) and is driven to the design's sample inputs; none of this is shipped. Canvases animate and are hidden on both sides;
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

/// The design's sample batch and the rows it shows for it.
const BATCH = ['203.0.113.142', '8.8.8.8', '1.1.1.1', '142.250.190.46', '185.228.168.10'];
const KNOWN: Record<string, [string, string, string, string]> = {
  '203.0.113.142': ['US', 'San Francisco, CA, USA', 'AS13335', 'Cloudflare'],
  '8.8.8.8': ['US', 'Mountain View, CA, USA', 'AS15169', 'Google LLC'],
  '1.1.1.1': ['AU', 'Sydney, NSW, Australia', 'AS13335', 'Cloudflare'],
  '142.250.190.46': ['US', 'Ashburn, VA, USA', 'AS15169', 'Google LLC'],
  '185.228.168.10': ['PT', 'Lisbon, Portugal', 'AS212238', 'CleanBrowsing'],
};
const BULK = BATCH.map(ip => {
  const [country, location, asn, org] = KNOWN[ip];
  const network = ip.split('.').slice(0, 3).join('.') + '.0/24';
  return { ip, country, asn: `${asn} (${org})`, location, error: null, org, network };
});
const WHOIS = {
  domain: 'riteshrana.engineer', registrar: 'Cloudflare, Inc. (IANA 1910)',
  created: '2023-11-14T08:22:11Z', updated: null, expires: '2027-11-14T08:22:11Z (Renewal active)',
  status: ['active', 'clientTransferProhibited'], nameservers: ['ns1.cloudflare.com', 'ns2.cloudflare.com'],
  dnssec: false, registrant: 'Ritesh Rana (Privacy Protected / RDAP Redacted)',
};
const ASN = { asn: 'AS13335', name: 'Cloudflare, Inc.', prefixes_v4: 1842, prefixes_v6: 1124, ipv4_addresses: 14_800_000 };
const MAC = { mac: '3C:D9:2B:1A:4F:02', prefix: '3C:D9:2B', vendor: 'Apple Inc.', address: '1 Infinite Loop, Cupertino, CA 95014, United States' };

interface Screen {
  name: string; hash: string; nav: string | null; tool?: string; ready: string;
  /// Drives our build to the design's sample state.
  prepare?: (page: Page) => Promise<void>;
  /// Same-state step on the design side.
  prepareDesign?: (page: Page) => Promise<void>;
  /// Selectors to cover; a leading `all:` covers every match.
  cover: string[];
  /// Use the design's fit zoom on ours: honest text ("not available") makes our content a few
  /// px taller, which would shift the zoom and every pixel below it.
  matchZoom?: boolean;
}

async function lookUp(page: Page, part: string, value: string, button: string) {
  await page.locator(`[data-part=${part}] input`).fill(value, STEP);
  await page.locator(`[data-part=${part}] ${button}`).click(STEP);
}

/// Elements whose value is measured live or reads "not available" until a tool runs.
const SCREENS: Screen[] = [
  {
    name: 'home', hash: '#/', nav: null, ready: '.home-identity',
    cover: ['.home-identity .home-sub >> nth=0', '[data-control=arcs] .home-switch-hint',
      '.home-arcs-label', '.home-speed', '.home-check >> nth=0', '.home-check >> nth=1', '.home-check >> nth=2'],
  },
  {
    name: 'ip-info', hash: '#/tool/Your%20IP%20Info', nav: 'ALL TOOLS', ready: '.ii',
    cover: ['.ii-summary', '.ii-stats', '.ii-leak', '.ii-edges', '.ii-sec'],
  },
  {
    name: 'calc', hash: '#/tool/IP%20Calculator', nav: 'ALL TOOLS', tool: 'IP Calculator', ready: '.cb',
    prepare: async page => {
      await page.locator('.cb-batch').fill(BATCH.join('\n'), STEP);
      await page.locator('.cb-analyze').click(STEP);
    },
    // Latency: a browser cannot time an arbitrary address, so ours reads "not available".
    cover: ['all:.cb-tr > span:nth-child(5)'],
  },
  {
    name: 'research', hash: '#/tool/Whois%20Search', nav: 'ALL TOOLS', tool: 'Whois Search', ready: '.rs',
    prepare: async page => {
      await lookUp(page, 'whois', WHOIS.domain, '[data-action=query]');
      await lookUp(page, 'mac', MAC.mac, '[data-action=lookup]');
      // The excerpt's length follows the record (ours lists every real field); compare closed.
      await page.locator('.rs-excerpt-toggle').click(STEP);
    },
    prepareDesign: async page => {
      await page.getByText('WHOIS excerpt', { exact: true }).first().dispatchEvent('click', undefined, STEP);
    },
    // ASN rows, tag and peer counts we cannot
    // know; the assignment date and CLI path differ; quick-link values are this build's own.
    cover: ['[data-part=asn] .rs-badge', 'all:[data-part=asn] .rs-v',
      '.rs-peers > span:first-child', '.rs-peer-list', 'all:[data-part=mac] .rs-mac-grid > span:nth-child(5)',
      '.rs-cli-text', 'all:.rs-link-v', '.rs-latency-k'],
    matchZoom: true,
  },
];

const settle = (page: Page, ms = 400) => page.waitForTimeout(ms);

async function stubApi(page: Page) {
  await page.route('**/api/ip', r => r.fulfill({ json: FIXTURE }));
  await page.route('**/api/health', r => r.fulfill({ json: { status: 'ok' } }));
  await page.route('**/api/bulk', r => r.fulfill({ json: BULK }));
  await page.route('**/api/whois/*', r => r.fulfill({ json: WHOIS }));
  await page.route('**/api/asn/*', r => r.fulfill({ json: ASN }));
  await page.route('**/api/mac/*', r => r.fulfill({ json: MAC }));
}

async function hideCanvases(page: Page) {
  await page.addStyleTag({ content: 'canvas{visibility:hidden !important}' });
}

/// Removes what the build drops by decision (sponsor strip, floating buttons) and lets
/// the design re-fit without them.
async function hideRemoved(page: Page) {
  await page.evaluate(() => {
    // Removed, not hidden: the design's fit() reserves the strip's height plus 20 px
    // whenever the element exists, even with display:none.
    document.querySelectorAll('[data-screen-label="Sponsors"]').forEach(e => e.remove());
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
    if (s.tool) {
      await page.getByText(s.tool, { exact: true }).first().dispatchEvent('click', undefined, STEP);
      await settle(page, 800);
    }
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

/// The fit zoom on the page's main tool area, or null when unscaled.
const zoomOf = (page: Page) => page.evaluate(() =>
  [...document.querySelectorAll<HTMLElement>('main *')].find(e => e.style.zoom)?.style.zoom ?? null);

async function useZoom(page: Page, zoom: string | null) {
  await page.evaluate(z => {
    const el = [...document.querySelectorAll<HTMLElement>('main *')].find(e => e.style.zoom);
    if (el) el.style.zoom = z ?? '';
  }, zoom);
  await settle(page);
}

interface Rect { x: number; y: number; width: number; height: number }

async function coverRects(page: Page, s: Screen): Promise<Rect[]> {
  const sels = ['.hdr-brand', '.hdr-search', ...s.cover];
  const boxes = await Promise.all(sels.map(async sel => {
    const all = sel.startsWith('all:');
    const loc = page.locator(all ? sel.slice(4) : sel);
    const items = all ? await loc.all() : [loc.first()];
    return Promise.all(items.map(async l => (await l.boundingBox(STEP).catch(() => null)) ?? undefined));
  }));
  return boxes.flat().filter((r): r is Rect => !!r && r.width > 0);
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
    test(`home, Your IP Info and utilities at ${width}px, ${theme}`, async ({ browser }) => {
      mkdirSync(BASELINES, { recursive: true });
      const ours = await (await browser.newContext({ colorScheme: theme })).newPage();
      await stubApi(ours);
      const design = await (await browser.newContext({ colorScheme: theme })).newPage();
      for (const s of SCREENS) {
        const name = `${width}-${theme}-live-${s.name}`;
        await ours.setViewportSize({ width, height: HEIGHT });
        await ours.goto('about:blank');
        await ours.goto(OURS + s.hash);
        await ours.waitForSelector(s.ready);
        await ours.locator(`button[title="${title}"]`).first().click(PICK);
        if (s.prepare) {
          await s.prepare(ours);
          // Clicking scrolls the control into view; screenshots start at the top.
          await ours.evaluate(() => window.scrollTo(0, 0));
        }
        await hideCanvases(ours);
        await ours.evaluate(() => document.fonts.ready);
        await settle(ours, 1600);

        await openDesign(design, s, width, title);
        await hideRemoved(design);
        if (s.prepareDesign) await s.prepareDesign(design);
        await hideCanvases(design);
        await design.evaluate(() => document.fonts.ready);
        await settle(design, 1600);
        if (s.matchZoom) await useZoom(ours, await zoomOf(design));

        const rects = await coverRects(ours, s);
        await cover(ours, rects);
        const mine = await ours.screenshot({ animations: 'disabled' });
        await cover(design, rects);
        writeFileSync(join(BASELINES, `${name}.png`), await design.screenshot({ animations: 'disabled' }));

        expect.soft(mine, s.name).toMatchSnapshot(`${name}.png`, { maxDiffPixelRatio: MAX_DIFF });
      }
    });
  }
}
