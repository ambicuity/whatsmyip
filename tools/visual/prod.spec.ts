// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// End-to-end test of the LIVE production site: home, every sidebar tool once, theme switch,
// keyboard shortcuts and the offline page. Gentle with the API: one browser at a time,
// a pause between tools, and a wait for Retry-After on any 429.
import { expect, test, type ConsoleMessage, type Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

const SITE = 'https://whatsmyip.riteshrana.engineer/';
const API_IP = 'https://whatsmyip.riteshrana.engineer/api/ip';
/// Longest a tool may stay busy (MTR can take about 60 s).
const TOOL_BUDGET_MS = 75_000;
/// Pause between tools so a full pass stays well under 60 requests per minute.
const PACE_MS = 2_500;
/// Retry-After ceiling when the API answers 429.
const MAX_RETRY_AFTER_S = 65;
/// Documentation-range addresses that must never be shown as a result.
const FAKE = ['203.0.113.142', '198.51.100.', '192.0.2.'];
/// Text that means a tool is still working.
const BUSY = /Checking…|Looking up…|Looking up test names…|Looking up the AS number…|Querying the registry…|Tracing…|Measuring…|Testing…|Testing \d+\/\d+…|Running… \d+s|QUERYING…|TESTING… \d+%|Loading the report…|PINGING…|Pinging from our server…|CHECKING…|Connecting from our server…/;
const PANIC = /panicked at|unreachable|RuntimeError/i;
const NETWORK_FAIL = /Failed to load resource|net::ERR_|NetworkError|Cross-Origin Request Blocked|CORS|blocked by|ERR_BLOCKED/i;
/// Pages that run the DNS leak probe: it asks for random names on its own zone that never
/// resolve (by design, see crates/web/src/probe/leak.rs), so the browser logs each failure.
const LEAK_TOOLS = ['WebRTC Leak Test', 'DNS Leak Test', 'Invisibility Test', 'In-depth DNS Leak Test', 'IP Blocklist Check', 'In-depth Persona Check', 'Security Checklist', 'Cyber Archetype Atlas'];
// The leak tests look up random names that never resolve, by design; each browser words it differently.
const LEAK_NOISE = /ERR_NAME_NOT_RESOLVED|NS_ERROR_UNKNOWN_HOST|NetworkError when attempting to fetch|Error resolving .*\.leak\.whatsmyip\.riteshrana\.engineer/;
const WEBRTC_NOISE = /STUN|TURN|ICE|WebRTC|RTCPeerConnection|stun:|candidate/i;

/// Email headers in the shape Gmail writes (documentation names, a MaxMind test address).
const MAIL_HEADERS = `Delivered-To: alice@example.com
Received: by 2002:a05:6a10:1234:b0:5c1:aaaa:bbbb with SMTP id x12csp123456pxb;
        Tue, 8 Dec 2026 10:00:05 -0800 (PST)
Received: from mail-sor-f41.google.com (mail-sor-f41.google.com. [209.85.220.41])
        by mx.google.com with SMTPS id a1sor123456pfb;
        Tue, 08 Dec 2026 10:00:04 -0800 (PST)
Authentication-Results: mx.google.com;
       dkim=pass header.i=@sender.example;
       spf=pass smtp.mailfrom=bob@sender.example;
       dmarc=fail (p=NONE) header.from=sender.example
Received: from [192.168.1.20] (host.example.net. [81.2.69.142])
        by smtp.sender.example with ESMTPSA id abc123;
        Tue, 08 Dec 2026 17:59:58 +0000
From: Bob <bob@sender.example>
Subject: Lunch on Friday?
`;

type Action = (page: Page) => Promise<void>;

interface Log {
  tool: string;
  kind: 'console' | 'pageerror';
  type: string;
  text: string;
}

interface ToolResult {
  tool: string;
  pass: boolean;
  reason: string;
  ms: number;
  errors: string[];
  noise: string[];
  rateLimited: string[];
  snippet: string;
  screenshot: string;
}

const main = (page: Page) => page.locator('main.dash-main');

async function clickIfLabel(page: Page, selector: string, label: RegExp): Promise<void> {
  const btn = main(page).locator(selector).first();
  await btn.waitFor({ state: 'visible', timeout: 15_000 });
  const text = (await btn.textContent()) ?? '';
  if (label.test(text) && (await btn.isEnabled())) await btn.click();
}

async function fillAndRun(page: Page, part: string, input: string, value: string, button: string): Promise<void> {
  const card = main(page).locator(`[data-part="${part}"]`);
  await card.locator(input).fill(value);
  await card.locator(button).click();
}

/// What to do once a tool is open. Tools that run on open are left alone, so no check runs twice.
const ACTIONS: Record<string, Action> = {
  'Speed Test': p => clickIfLabel(p, '.sp-run', /RUN TEST/),
  'Global Latency Test': p => clickIfLabel(p, '.sp-run', /RUN TEST/),
  'MTR Test (Traceroute)': async p => {
    await main(p).locator('.mt-target').fill('1.1.1.1');
    await main(p).locator('.mt-run').click();
  },
  'Ad & Tracker Blocking': p => clickIfLabel(p, '.tr-run', /Run blocking test/),
  'Whois Search': p => fillAndRun(p, 'whois', '.rs-input', 'example.com', '[data-action="query"]'),
  'ASN Profile Lookup': p => fillAndRun(p, 'asn', '.rs-input', 'AS13335', '[data-action="lookup"]'),
  'MAC Lookup': p => fillAndRun(p, 'mac', '.rs-input', '00:1A:2B:00:00:00', '[data-action="lookup"]'),
  'IP Calculator': async p => {
    const card = main(p).locator('[data-part="calc"]');
    await card.locator('.cb-input').fill('192.168.1.0');
    await card.locator('.cb-range').fill('24');
  },
  'Bulk IP Lookup': p => fillAndRun(p, 'bulk', '.cb-batch', '1.1.1.1\n8.8.8.8', '.cb-analyze'),
  'Ping Test': p => fillAndRun(p, 'ping', '.rs-input', '1.1.1.1', '[data-action="ping"]'),
  'SSL / TLS Checker': p => fillAndRun(p, 'tls', '.rs-input', 'example.com', '[data-action="tls"]'),
  'Port Check': async p => {
    const card = main(p).locator('[data-part="ports"]');
    await card.locator('[data-preset="Web"]').click();
    await card.locator('[data-action="ports"]').click();
  },
  'Email Header Analyzer': p => fillAndRun(p, 'mail', '.cb-batch', MAIL_HEADERS, '[data-action="analyze"]'),
};

/// Extra proof per tool, checked after the tool settles.
const CHECKS: Record<string, (page: Page) => Promise<string | null>> = {
  'IP Calculator': async p => {
    const t = await main(p).locator('[data-part="calc"] .cb-tiles').innerText();
    return /255\.255\.255\.0/.test(t) && /192\.168\.1\.255/.test(t) ? null : 'calc tiles do not show /24 mask and broadcast';
  },
  'Bulk IP Lookup': async p => {
    const t = await main(p).locator('[data-part="bulk"]').innerText();
    return /1\.1\.1\.1/.test(t) && /8\.8\.8\.8/.test(t) && /AS13335|AS15169/.test(t) ? null : 'bulk rows missing ASN for 1.1.1.1 / 8.8.8.8';
  },
  'ASN Profile Lookup': async p => {
    const t = await main(p).locator('[data-part="asn"]').innerText();
    return /cloudflare/i.test(t) ? null : 'AS13335 profile does not name Cloudflare';
  },
  'Whois Search': async p => {
    const t = await main(p).locator('[data-part="whois"]').innerText();
    return /example\.com/i.test(t) && /(IANA|Registrar|registrar)/.test(t) ? null : 'whois card has no registrar for example.com';
  },
  'MAC Lookup': async p => {
    const t = await main(p).locator('[data-part="mac"]').innerText();
    return /00:1A:2B/i.test(t) ? null : 'MAC card does not echo the looked-up prefix';
  },
  'Ping Test': async p => {
    const t = await main(p).locator('[data-part="ping"]').innerText();
    return /1\.1\.1\.1/.test(t) && /(REACHED|NO REPLY)/.test(t) && /Sent \/ Received/i.test(t) ? null : 'ping card has no result for 1.1.1.1';
  },
  'SSL / TLS Checker': async p => {
    const t = await main(p).locator('[data-part="tls"] [data-part="verdict"]').innerText().catch(() => '');
    const chain = await main(p).locator('[data-part="tls"] [data-part="chain"]').innerText().catch(() => '');
    return /^VALID · \d+ days? left$/.test(t.trim()) && chain.trim().length > 0 ? null : `example.com verdict is "${t}"`;
  },
  'Port Check': async p => {
    const t = await main(p).locator('[data-part="ports"] [data-part="port-rows"]').innerText().catch(() => '');
    return /443/.test(t) && /8443/.test(t) && /(open|closed|filtered|not available)/i.test(t) ? null : 'port rows missing for the Web preset';
  },
  'Email Header Analyzer': async p => {
    const t = await main(p).locator('[data-part="mail"] [data-part="mail-result"]').innerText().catch(() => '');
    return /81\.2\.69\.142/.test(t) && /Lunch on Friday\?/.test(t) ? null : 'mail result does not show the originating IP and subject';
  },
};

function slug(s: string): string {
  return s.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '').toLowerCase();
}

function track(page: Page, current: { tool: string }, logs: Log[], limited: { at: number; retryAfter: number; url: string }[]): void {
  page.on('console', (m: ConsoleMessage) => {
    const text = m.text();
    if (m.type() === 'error' || PANIC.test(text)) logs.push({ tool: current.tool, kind: 'console', type: m.type(), text });
  });
  page.on('pageerror', e => logs.push({ tool: current.tool, kind: 'pageerror', type: 'pageerror', text: `${e.name}: ${e.message}` }));
  page.on('response', r => {
    if (r.status() !== 429) return;
    const ra = Number(r.headers()['retry-after'] ?? '10');
    limited.push({ at: Date.now(), retryAfter: Number.isFinite(ra) ? ra : 10, url: r.url() });
  });
}

function classify(tool: string, browser: string, log: Log): 'error' | 'noise' {
  if (log.kind === 'pageerror' || PANIC.test(log.text)) return 'error';
  if (tool === 'Ad & Tracker Blocking' && NETWORK_FAIL.test(log.text)) return 'noise';
  if (LEAK_TOOLS.includes(tool) && LEAK_NOISE.test(log.text)) return 'noise';
  if (browser === 'firefox' && WEBRTC_NOISE.test(log.text)) return 'noise';
  return 'error';
}

async function waitSettled(page: Page): Promise<string | null> {
  const deadline = Date.now() + TOOL_BUDGET_MS;
  let last = '';
  while (Date.now() < deadline) {
    const loading = await page.locator('main.dash-main .tool-loading').count();
    last = await main(page).innerText().catch(() => '');
    const busy = BUSY.exec(last);
    if (!loading && !busy && last.trim().length > 0) return null;
    await page.waitForTimeout(1_000);
  }
  const busy = BUSY.exec(last);
  return `still busy after ${TOOL_BUDGET_MS / 1000}s: ${busy ? `"${busy[0]}"` : '.tool-loading visible'}`;
}

async function honourRateLimit(page: Page, limited: { at: number; retryAfter: number }[], since: number): Promise<void> {
  const recent = limited.filter(l => l.at >= since);
  if (!recent.length) return;
  const wait = Math.min(MAX_RETRY_AFTER_S, Math.max(...recent.map(l => l.retryAfter)));
  await page.waitForTimeout(wait * 1000);
}

async function fetchIp(request: import('@playwright/test').APIRequestContext): Promise<string> {
  const res = await request.get(API_IP, { headers: { Accept: 'application/json' } });
  expect(res.status(), 'GET /api/ip status').toBe(200);
  const body = (await res.json()) as { ip?: string };
  expect(typeof body.ip, 'field "ip"').toBe('string');
  return body.ip as string;
}

test('home shows the same IP as /api/ip and no sample values', async ({ page, request }) => {
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(`${e.name}: ${e.message}`));
  page.on('console', m => { if (m.type() === 'error' || PANIC.test(m.text())) errors.push(m.text()); });
  const ip = await fetchIp(request);
  await page.goto(SITE);
  await expect(page.locator('.home-ip')).toHaveText(ip, { timeout: 30_000 });
  const body = await page.locator('body').innerText();
  for (const f of FAKE) expect(body, `home shows sample value ${f}`).not.toContain(f);
  await page.screenshot({ path: join(test.info().project.outputDir, `${test.info().project.name}-home.png`) });
  expect(errors.filter(e => PANIC.test(e)), 'panics on home').toEqual([]);
  test.info().annotations.push({ type: 'home-ip', description: ip });
  test.info().annotations.push({ type: 'home-console-errors', description: JSON.stringify(errors) });
});

test('every sidebar tool runs once and settles', async ({ page }) => {
  test.setTimeout(45 * 60_000);
  const browser = test.info().project.name;
  const outDir = test.info().project.outputDir;
  const current = { tool: '(load)' };
  const logs: Log[] = [];
  const limited: { at: number; retryAfter: number; url: string }[] = [];
  track(page, current, logs, limited);

  await page.goto(`${SITE}#/dashboard`);
  await expect(page.locator('.side-item').first()).toBeVisible({ timeout: 30_000 });

  // Groups collapse and expand.
  const group = page.locator('.side-group').first();
  const groupId = await group.getAttribute('data-group');
  await expect(group).toHaveAttribute('aria-expanded', 'true');
  const before = await page.locator('.side-item').count();
  await group.click();
  await expect(group).toHaveAttribute('aria-expanded', 'false');
  expect(await page.locator('.side-item').count(), `group ${groupId} hides its items`).toBeLessThan(before);
  await group.click();
  await expect(group).toHaveAttribute('aria-expanded', 'true');

  const tools = await page.locator('.side-item').evaluateAll(els => els.map(e => e.getAttribute('data-tool') ?? ''));
  const groups = await page.locator('.side-group').evaluateAll(els => els.map(e => e.getAttribute('data-group') ?? ''));
  test.info().annotations.push({ type: 'groups', description: groups.join(', ') });
  const results: ToolResult[] = [];

  for (const tool of tools) {
    current.tool = tool;
    const started = Date.now();
    const logStart = logs.length;
    let reason = '';
    try {
      await page.locator(`.side-item[data-tool="${tool}"]`).click();
      await expect(page.locator(`.side-item[data-tool="${tool}"]`)).toHaveAttribute('aria-current', 'page', { timeout: 10_000 });
      await page.waitForTimeout(800);
      const act = ACTIONS[tool];
      if (act) await act(page);
      await page.waitForTimeout(1_500);
      reason = (await waitSettled(page)) ?? '';
      if (!reason && CHECKS[tool]) reason = (await CHECKS[tool](page)) ?? '';
    } catch (e) {
      reason = `step failed: ${(e as Error).message.split('\n')[0]}`;
    }
    const text = await main(page).innerText().catch(() => '');
    const fake = FAKE.find(f => text.includes(f));
    if (!reason && fake) reason = `shows sample value ${fake}`;
    const mine = logs.slice(logStart);
    const errors = mine.filter(l => classify(tool, browser, l) === 'error').map(l => `[${l.type}] ${l.text}`);
    const noise = mine.filter(l => classify(tool, browser, l) === 'noise').map(l => `[${l.type}] ${l.text}`);
    const rl = limited.filter(l => l.at >= started).map(l => `429 ${l.url} retry-after=${l.retryAfter}`);
    const hardErrors = errors.filter(e => !/status of 429/.test(e));
    if (!reason && hardErrors.length) reason = `console: ${hardErrors[0].slice(0, 300)}`;
    const shot = join(outDir, `${browser}-${slug(tool)}.png`);
    await page.screenshot({ path: shot }).catch(() => undefined);
    results.push({
      tool, pass: !reason, reason, ms: Date.now() - started, errors, noise, rateLimited: rl,
      snippet: text.replace(/\s+/g, ' ').slice(0, 400), screenshot: shot,
    });
    await honourRateLimit(page, limited, started);
    await page.waitForTimeout(PACE_MS);
  }

  writeFileSync(join(outDir, `results-${browser}.json`), JSON.stringify({ browser, tools: results }, null, 2));
  const failed = results.filter(r => !r.pass);
  expect(failed.map(r => `${r.tool}: ${r.reason}`), 'tools that failed').toEqual([]);
});

test('theme switches between dark and light', async ({ page }) => {
  await page.goto(SITE);
  await expect(page.locator('.home-ip')).toBeVisible({ timeout: 30_000 });
  const theme = () => page.evaluate(() => document.documentElement.dataset.theme ?? '');
  await page.locator('header button[title="Night"]').click();
  await expect.poll(theme).toBe('dark');
  await page.locator('header button[title="Light"]').click();
  await expect.poll(theme).toBe('light');
  await page.locator('header button[title="Night"]').click();
  await expect.poll(theme).toBe('dark');
  // `t` cycles light -> night -> system.
  await page.locator('header button[title="Light"]').click();
  await page.locator('body').press('t');
  await expect.poll(theme).toBe('dark');
});

test('keyboard shortcuts navigate and focus search', async ({ page }) => {
  await page.goto(`${SITE}#/dashboard`);
  await expect(page.locator('.side-item').first()).toBeVisible({ timeout: 30_000 });
  const hash = () => page.evaluate(() => location.hash);
  const blur = () => page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());

  await blur();
  await page.keyboard.press('g');
  await page.keyboard.press('h');
  await expect.poll(hash).toMatch(/^#\/?$/);

  await blur();
  await page.keyboard.press('g');
  await page.keyboard.press('d');
  await expect.poll(hash).toBe('#/dashboard');

  await blur();
  await page.keyboard.press('Shift+?');
  await expect.poll(hash).toBe('#/docs/Keyboard%20Shortcuts');

  await blur();
  await page.keyboard.press('g');
  await page.keyboard.press('s');
  await expect.poll(hash).toBe('#/settings/General');

  await blur();
  await page.keyboard.press('/');
  await expect.poll(() => page.evaluate(() => {
    const a = document.activeElement as HTMLInputElement | null;
    return !!a && a.tagName === 'INPUT' && a.type === 'search' && !!a.closest('header');
  })).toBe(true);
  // Shortcuts are ignored while typing.
  await page.keyboard.type('gh');
  await expect.poll(hash).toBe('#/settings/General');
});

test('offline page shows when the browser goes offline and leaves when back online', async ({ page, context }) => {
  await page.goto(`${SITE}#/dashboard`);
  await expect(page.locator('.side-item').first()).toBeVisible({ timeout: 30_000 });
  const title = page.getByText('CONNECTION LOST / NETWORK UNREACHABLE');
  await context.setOffline(true);
  await page.evaluate(() => window.dispatchEvent(new Event('offline')));
  await expect(title).toBeVisible({ timeout: 10_000 });
  await page.screenshot({ path: join(test.info().project.outputDir, `${test.info().project.name}-offline.png`) });
  await context.setOffline(false);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(title).toBeHidden({ timeout: 10_000 });
  await expect(page.locator('.side-item').first()).toBeVisible();
});
