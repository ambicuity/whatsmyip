// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// For every page (shell, each docs page, each settings section) at 1440, 1024 and 390 px in
// dark and light: screenshot the design and our build, cover agreed differences identically
// on both, and require at most 2% of pixels to differ.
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

type Kind = 'shell' | 'docs' | 'settings';
interface Target { kind: Kind; name: string; group: string; collapsible: boolean }

/// Pages whose main column was changed on purpose (removed claims, rows or fake data);
/// only header and sidebar are compared there. Each one is listed in the private UI notes.
const CHANGED_MAIN = new Set([
  'shell:',
  'docs:About', 'docs:Acknowledgements', 'docs:Changelog', 'docs:Privacy Policy',
  'docs:Overview', 'docs:API Reference', 'docs:MTR Test (Traceroute)',
  // Rewritten to describe what the build measures (Phases 4a-4d).
  'docs:Rule / Routing Test', 'docs:DNS Resolution', 'docs:Censorship Check', 'docs:IP Blocklist Check',
  'docs:DNS Leak Test', 'docs:In-depth DNS Leak Test', 'docs:Global Latency Test', 'docs:Service Status',
  // Phase 6 explains the DB-IP city and the network type.
  'docs:IP Infos & Network',
  'settings:General', 'settings:Privacy', 'settings:Network Tests', 'settings:Data & Reset',
]);

const settle = (page: Page, ms = 400) => page.waitForTimeout(ms);

/// Tools added after the design (Phase 6). The design has no sidebar entry or docs page for
/// them, so their docs pages are not compared and their sidebar entries are hidden on ours.
const NEW_TOOLS = ['Ping Test', 'SSL / TLS Checker', 'Port Check', 'Email Header Analyzer'];

async function hideNewTools(page: Page) {
  await page.evaluate(names => {
    for (const n of names) {
      document.querySelectorAll<HTMLElement>(`.side-item[data-tool="${n}"], .doc-aside [data-page="${n}"]`)
        .forEach(el => { el.style.display = 'none'; });
    }
  }, NEW_TOOLS);
}

async function ourTargets(page: Page): Promise<Target[]> {
  const read = async (hash: string, kind: Kind) => {
    await page.goto(OURS + hash);
    await page.waitForSelector('.doc-aside [data-page]');
    return page.$$eval('.doc-aside > div', (groups, k) => groups.flatMap(g => {
      const head = g.querySelector('.doc-group');
      const collapsible = !!head?.querySelector('svg');
      const group = head?.textContent?.trim() ?? '';
      return [...g.querySelectorAll('[data-page]')].map(b => ({
        kind: k, name: b.getAttribute('data-page') ?? '', group, collapsible,
      }));
    }), kind);
  };
  // Expand every docs group so all pages are listed.
  await page.goto(OURS + '#/docs/About');
  await page.waitForSelector('.doc-aside');
  for (const g of await page.$$('.doc-group[aria-expanded="false"]')) await g.click(STEP);
  const docs = await page.$$eval('.doc-aside > div', groups => groups.flatMap(g => {
    const head = g.querySelector('.doc-group');
    return [...g.querySelectorAll('[data-page]')].map(b => ({
      kind: 'docs' as const, name: b.getAttribute('data-page') ?? '',
      group: head?.textContent?.trim() ?? '', collapsible: !!head?.querySelector('svg'),
    }));
  }));
  const settings = await read('#/settings/General', 'settings');
  const known = docs.filter(d => !NEW_TOOLS.includes(d.name));
  return [{ kind: 'shell', name: '', group: '', collapsible: false }, ...known, ...settings];
}

function ourHash(t: Target): string {
  if (t.kind === 'shell') return '#/dashboard';
  return `#/${t.kind}/${encodeURIComponent(t.name)}`;
}

/// Opens a page in the design by clicking, as a visitor would (it ignores the URL hash).
async function openDesign(page: Page, t: Target, themeTitle: string) {
  await page.setViewportSize({ width: 1440, height: HEIGHT });
  await page.goto('about:blank');
  await page.goto(DESIGN);
  await page.waitForSelector('button[title="Night"]');
  await settle(page, 800);
  const nav = { shell: 'ALL TOOLS', docs: 'DOCS', settings: 'SETTINGS' }[t.kind];
  await page.getByText(nav, { exact: true }).first().click(STEP);
  await settle(page);
  if (t.kind !== 'shell') {
    const aside = page.locator('aside').first();
    const item = aside.getByText(t.name, { exact: true }).first();
    if (t.collapsible && !(await item.isVisible())) {
      await aside.getByText(t.group, { exact: true }).first().click(STEP);
      await settle(page, 200);
    }
    await item.click(STEP);
    await settle(page);
  }
  await page.locator(`button[title="${themeTitle}"]`).first().click(PICK);
}

/// Removes what the build drops by decision: the floating buttons on docs and settings
/// (ours show them on Home and the dashboard only). The sponsor strip is kept on both sides
/// (restored 2026-12-10); only its cards are covered, as the partners differ on purpose.
async function hideRemoved(page: Page, keepFabs: boolean) {
  await page.evaluate(keep => {
    for (const title of keep ? [] : ['Hide IP addresses', 'Copy share link', 'Snapshot history', 'Search tools']) {
      document.querySelectorAll(`button[title="${title}"]`).forEach(b => {
        let el: HTMLElement | null = b as HTMLElement;
        while (el && getComputedStyle(el).position !== 'fixed') el = el.parentElement;
        if (el) el.style.display = 'none';
      });
    }
  }, keepFabs);
}

interface Rect { x: number; y: number; width: number; height: number }

/// Areas covered on both screenshots: brand (design adds a status line), search text
/// (different placeholder), and the main column on pages listed in CHANGED_MAIN.
async function coverRects(page: Page, t: Target): Promise<Rect[]> {
  const box = async (sel: string) => (await page.locator(sel).first().boundingBox()) ?? undefined;
  const rects = [await box('.hdr-brand'), await box('.hdr-search'), await box('[data-sponsors] .spons-window')];
  if (CHANGED_MAIN.has(`${t.kind}:${t.name}`)) rects.push(await box(t.kind === 'shell' ? '.dash-main' : '.doc-main'));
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
    test(`design vs build at ${width}px, ${theme}`, async ({ browser }) => {
      mkdirSync(BASELINES, { recursive: true });
      const ours = await (await browser.newContext({ colorScheme: theme })).newPage();
      const design = await (await browser.newContext({ colorScheme: theme })).newPage();
      for (const t of await ourTargets(ours)) {
        const name = `${width}-${theme}-${t.kind}-${t.name || 'dashboard'}`.replace(/[^a-zA-Z0-9]+/g, '-');
        await ours.setViewportSize({ width, height: HEIGHT });
        // A full load per page: hash changes alone would keep earlier covers and open groups.
        await ours.goto('about:blank');
        await ours.goto(OURS + ourHash(t));
        await ours.waitForSelector('main');
        await ours.locator(`button[title="${title}"]`).first().click(PICK);
        await hideNewTools(ours);
        await ours.evaluate(() => document.fonts.ready);
        await settle(ours);
        const rects = await coverRects(ours, t);
        await cover(ours, rects);
        const mine = await ours.screenshot({ animations: 'disabled' });

        await openDesign(design, t, title);
        await design.setViewportSize({ width, height: HEIGHT });
        await hideRemoved(design, t.kind === 'shell');
        await design.evaluate(() => document.fonts.ready);
        await settle(design, 600);
        await cover(design, rects);
        writeFileSync(join(BASELINES, `${name}.png`), await design.screenshot({ animations: 'disabled' }));

        expect.soft(mine, t.kind + ' ' + t.name).toMatchSnapshot(`${name}.png`, { maxDiffPixelRatio: MAX_DIFF });
      }
    });
  }
}
