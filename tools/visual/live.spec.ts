// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.11 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

// Home, Your IP Info, IP Calculator, Whois, Browser Information, Security, Trackers,
// Snapshot History, Connectivity, WebRTC Leak, Speed and the Diagnostic Report at 1440, 1024 and 390 px in dark and light: the design against our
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
/// A ten-hop trace (the design's row count) over documentation addresses.
const MTR = {
  target: 'riteshrana.engineer', ip: '198.51.100.20', packets: 10, hops: 10, loss_pct: 0, avg_ms: 12.5, reached: true,
  route: Array.from({ length: 10 }, (_, i) => ({
    n: i + 1, ip: i === 9 ? '198.51.100.20' : `192.0.2.${i + 1}`, host: `hop${i + 1}.example.net`,
    asn: i < 4 ? 'AS64500' : 'AS64501', org: null, loss_pct: 0, sent: 10, recv: 10,
    best_ms: 1 + i, avg_ms: 1.5 + i, worst_ms: 3 + i, stdev_ms: 0.4, city: 'Frankfurt', country_code: 'DE', lat: 50.1, lng: 8.68,
  })),
};
const DNS = {
  domain: 'riteshrana.engineer', resolver: 'cloudflare', A: ['198.51.100.20', '198.51.100.21'], AAAA: ['2001:db8::20'],
  CNAME: [], MX: ['10 mx.example.net.'], TXT: ['v=spf1 -all'], NS: ['ns1.example.net.', 'ns2.example.net.'],
  ttl: { A: 300, AAAA: 300, CNAME: null, MX: 3600, TXT: 300, NS: 86400 }, dnssec: true,
};
const RESOLVERS = [
  ['Cloudflare', '1.1.1.1', ['DoH', 'DoT']], ['Google', '8.8.8.8', ['DoH', 'DoT']], ['Quad9', '9.9.9.9', ['DoH', 'DoT']],
  ['NextDNS', null, ['DoH']], ['OpenDNS', '208.67.222.222', ['UDP', 'DoH']],
].map(([name, ip, protocols], i) => ({
  name, ip, protocols, samples_ms: Array.from({ length: 10 }, (_, j) => 10 + i * 3 + (j % 4)), ms: 11 + i * 3,
  answered: true, validates: true, answers: ['198.51.100.20'],
}));
const CENSORSHIP = {
  domain: 'riteshrana.engineer',
  server: ['Cloudflare DoH', 'Google DoH', 'Quad9 DoH', 'NextDNS DoH', 'OpenDNS DoH', 'Cloudflare UDP'].map((name, i) => ({
    name, place: 'server', outcome: 'answers', answers: ['198.51.100.20'], asns: ['AS64500'], ms: 10 + i,
  })),
  reach: { ok: true, status: 200, detail: 'HTTP 200', ms: 120 },
};
const BLOCKLIST = {
  ip: '81.2.69.142', listed: 0, answered: 6,
  lists: ['Spamhaus ZEN', 'SpamCop', 'Barracuda BRBL', 'CBL', 'PSBL', 'DroneBL'].map(name => ({ name, zone: 'example', state: 'clean' })),
};
const LEAK_START = {
  token: '0123456789abcdef', zone: 'leak.example.net',
  names: Array.from({ length: 12 }, (_, n) => `${n}-0123456789abcdef.leak.example.net`),
};
const LEAK = {
  token: '0123456789abcdef', queries: 12, leaks: 0, score: 0,
  resolvers: [
    { ip: '81.2.69.1', asn: 'AS64512', org: 'Example Net', country_code: 'GB', city: 'London', kind: 'same_network', name: null, queries: 4 },
    { ip: '81.2.69.2', asn: 'AS64512', org: 'Example Net', country_code: 'GB', city: 'London', kind: 'same_network', name: null, queries: 4 },
    { ip: '1.1.1.1', asn: 'AS13335', org: 'Cloudflare, Inc.', country_code: 'US', city: 'Los Angeles', kind: 'public', name: 'Cloudflare', queries: 2 },
    { ip: '1.0.0.1', asn: 'AS13335', org: 'Cloudflare, Inc.', country_code: 'US', city: 'Los Angeles', kind: 'public', name: 'Cloudflare', queries: 2 },
  ],
};
const STATUS = {
  uptime_pct: 99.5, hours_up: 199, hours_since_first: 200, memory_bytes: 23_592_960, requests_per_s: 1.25,
  bars: Array.from({ length: 60 }, (_, i) => ({ start: '2026-12-01 00:00', hours_up: i < 43 ? 0 : 12, hours: i < 43 ? 0 : 12 })),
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
  /// Runs before either page loads (both sides), e.g. to seed localStorage.
  seed?: (page: Page, ours: boolean) => Promise<void>;
  /// Puts the design's sample text into ours where honest values ("not available", real
  /// counts) are a different length and would move the layout; each spot is covered too.
  equalise?: (page: Page, design: Page) => Promise<void>;
  /// Extra covers below 900 px, where ours stacks columns the design squeezes (approved).
  narrow?: string[];
}

/// Sets each match's text (nth match gets texts[n]); used only by `equalise` steps.
async function setTexts(page: Page, sel: string, texts: string[]) {
  await page.evaluate(([sel, texts]) => {
    document.querySelectorAll(sel).forEach((el, i) => { if (i < texts.length) el.textContent = texts[i]; });
  }, [sel, texts] as const);
}

/// The design's own seed snapshots (its `make()`), first two, so both sides list the same.
function designSnapshots(now: number) {
  const h = 3600e3;
  const make = (ts: number, ts2: number, v: Record<string, any>) => ({
    id: 's' + ts, ts, ts2, name: '', pinned: false,
    data: {
      ip: [['whatsmyip IPv4', [['IP', v.ip], ['Country', v.country], ['Region', v.region], ['City', v.city], ['Time zone', v.tz], ['ASN', v.asn], ['ISP', v.isp]]], ['whatsmyip IPv6', [['IP', v.ip6], ['ASN', v.asn]]]],
      conn: ([['Google', 12], ['YouTube', 12], ['GitHub', 51], ['Cloudflare', 26], ['Claude', 25], ['ChatGPT', 21]] as [string, number][]).map(([n, ms], i) => [n, [['Status', 'OK'], ['Latency', (ms + (v.lat || 0) + (i % 2)) + ' ms'], ['Min latency', (ms + (v.lat || 0)) + ' ms']]]),
      webrtc: ['stun.l.google.com:19302', 'stun.cloudflare.com:3478', 'global.stun.twilio.com'].map(x => [x, [['IP', v.ip], ['NAT type', v.nat], ['Country', v.country], ['Organization', v.org]]]),
      dns: [['resolver-1.whatsmyip', v.dns1], ['resolver-2.whatsmyip', v.dns2]].map(([x, r]) => [x, [['IP', r], ['Country', v.country], ['Organization', v.dnsOrg]]]),
      speed: v.speed || null,
    },
  });
  const cf = { ip: '203.0.113.142', ip6: '2606:4700:4700::1111', country: 'United States', region: 'California', city: 'San Francisco', tz: 'America/Los_Angeles', asn: 'AS13335', isp: 'Cloudflare, Inc.', org: 'Cloudflare, Inc.', nat: 'Port Restricted Cone', dns1: '172.68.22.14', dns2: '172.68.22.15', dnsOrg: 'Cloudflare, Inc.', lat: 0 };
  return [
    make(now - 13 * h, now, { ...cf, speed: [['Download', '942.6 Mbps'], ['Upload', '481.2 Mbps'], ['Ping', '4.1 ms']] }),
    make(now - 62 * h, now - 58 * h, { ...cf, ip: '172.56.21.84', ip6: '2607:fb90:1a2b::42', city: 'San Jose', asn: 'AS21928', isp: 'T-Mobile USA, Inc.', org: 'T-Mobile USA, Inc.', nat: 'Symmetric', dns1: '172.58.0.10', dns2: '172.58.0.11', dnsOrg: 'T-Mobile USA, Inc.', lat: 18 }),
  ];
}

async function seedSnapshots(page: Page, ours: boolean) {
  await page.addInitScript(([snaps, ours]) => {
    localStorage.setItem('wmi-snapshots-v1', JSON.stringify(snaps));
    // Our build would record this visit as a third snapshot; the design has no visit.
    if (ours) localStorage.setItem('wmi-settings-v1', JSON.stringify({ history: false }));
  }, [designSnapshots(Date.now()), ours] as const);
}

/// Our build: a WebRTC stand-in that "gathers" fixed candidates, so the pages render a finished run without reaching stun.cloudflare.com.
async function stubStun(page: Page, ours: boolean) {
  if (!ours) return;
  await page.addInitScript(() => {
    class FakePC {
      onicecandidate: ((e: { candidate: unknown }) => void) | null = null;
      iceGatheringState = 'new';
      createDataChannel() { return {}; }
      async createOffer() { return { type: 'offer', sdp: '' }; }
      async setLocalDescription() {
        // One row per type the design lists (host/udp, srflx, relay, host/tcp), so the
        // table is the design's height.
        const lines = [
          'candidate:1 1 udp 2122260223 7f3a-host.local 54321 typ host',
          'candidate:2 1 udp 1686052607 203.0.113.142 61000 typ srflx raddr 0.0.0.0 rport 0',
          'candidate:3 1 udp 41885439 198.51.100.20 443 typ relay raddr 203.0.113.142 rport 61000',
          'candidate:4 1 tcp 1518280447 9b2c-host.local 9 typ host tcptype active',
        ];
        setTimeout(() => {
          for (const c of lines) this.onicecandidate?.({ candidate: { candidate: c } });
          this.iceGatheringState = 'complete';
          this.onicecandidate?.({ candidate: null });
        }, 30);
      }
      close() {}
    }
    (window as any).RTCPeerConnection = FakePC;
  });
}

async function lookUp(page: Page, part: string, value: string, button: string) {
  await page.locator(`[data-part=${part}] input`).fill(value, STEP);
  await page.locator(`[data-part=${part}] ${button}`).click(STEP);
}

/// Elements whose value is measured live or reads "not available" until a tool runs.
/// `SCREENS=mtr,routing` runs only those screens; unset runs all.
const ONLY = process.env.SCREENS?.split(',').map(x => x.trim()).filter(Boolean);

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
  {
    name: 'status', hash: '#/tool/Browser%20Information', nav: 'ALL TOOLS', tool: 'Browser Information', ready: '.br',
    equalise: async page => {
      await setTexts(page, '.br-chip-v', ['99.998%', '100%', 'TLS 1.3', 'Active', 'SFO-Edge']);
      await setTexts(page, '.br-badge', ['OPERATIONAL · 99.998%']);
    },
    // Measured here (/api/status fixture) or "not available"; the design shows samples. The header
    // echo, WebGL values and frame rate are this browser's own.
    cover: ['.br-chips', '.br-ipchip', '.br-badge-row, .br-badge', '.br-metrics', '.br-bars', '.br-db-text', '.br-gws',
      '[data-part=browser] .br-body', '[data-part=viewport] .br-body', '[data-part=webgl] .br-facts',
      '[data-part=tls] .br-body', '.br-headers'],
    matchZoom: true,
  },
  {
    name: 'security', hash: '#/tool/Security%20Checklist', nav: 'ALL TOOLS', tool: 'Security Checklist', ready: '.sc',
    // Real browser checks replace the design's samples (owner's answer 1); the blocklist
    // and DNS leak cards run only on their own tools.
    cover: ['.sc-bar', 'all:.sc-ov', '.sc-persona', '.sc-pfacts', '[data-part=blocklist]', '.sc-bottom'],
    narrow: ['.sc-top'],
    matchZoom: true,
  },
  {
    name: 'trackers', hash: '#/tool/Ad%20%26%20Tracker%20Blocking', nav: 'ALL TOOLS', tool: 'Ad & Tracker Blocking', ready: '.tr',
    prepare: async page => {
      await page.locator('.tr-run').click(STEP);
      await page.waitForSelector('.tr-run:not([disabled])', { timeout: 60_000 });
    },
    equalise: async (page, design) => {
      // The summary banner above the card is covered (its text differs on purpose) but can
      // wrap to a different height. Give ours the height that puts the card where the
      // design's is, as a style rule, since the page re-renders the banner element.
      const title = 'AD, TRACKER & TELEMETRY BLOCKING TEST';
      const cardTop = (p: Page) => p.getByText(title, { exact: true }).first()
        .evaluate(e => e.getBoundingClientRect().top);
      const delta = (await cardTop(design)) - (await cardTop(page));
      const box = await page.evaluate(() => {
        const b = document.querySelector<HTMLElement>('.tr > .ii-summary');
        return b ? { h: b.offsetHeight, scale: (b.getBoundingClientRect().height / b.offsetHeight) || 1 } : null;
      });
      if (box && Math.abs(delta) >= 1) {
        const h = box.h + delta / box.scale;
        await page.addStyleTag({ content: `.tr > .ii-summary{box-sizing:border-box !important;height:${h}px !important;min-height:${h}px !important;max-height:${h}px !important;overflow:hidden !important}` });
        await page.waitForTimeout(200);
      }
      await page.evaluate(() => {
        const t = document.querySelector('.tr-total');
        const ring = t?.querySelector('.tr-ring');
        if (!t || !ring) return;
        t.replaceChildren(ring, '112 / 120 BLOCKED ');
        const pct = document.createElement('span');
        pct.className = 'tr-pct';
        pct.textContent = '(93.3% Protection · SECURE)';
        t.append(pct);
      });
    },
    narrow: ['.tr-body'],
    // Outcomes are this browser's (fingerprint rows differ by browser); totals follow them.
    cover: ['.ii-summary', '.tr-total', 'all:.tr-row > span:nth-child(5)', 'all:.tr-tile-v', '.tr-run'],
    matchZoom: true,
  },
  {
    name: 'snapshots', hash: '#/tool/Snapshot%20History', nav: 'ALL TOOLS', tool: 'Snapshot History', ready: '.sn',
    seed: seedSnapshots,
    // Times are a few seconds apart and use the clock setting; no visit on either side.
    cover: ['.sn-auto', 'all:.sn-range', 'all:.sn-tags', '.sn-sum span'],
    matchZoom: true,
  },
  {
    name: 'connectivity', hash: '#/tool/Connectivity%20Test', nav: 'ALL TOOLS', tool: 'Connectivity Test', ready: '.cn-page',
    seed: stubStun,
    // Addresses, latencies and reachability are measured here; the stack badge follows them.
    cover: ['.cn-head', 'all:.cn-ip', 'all:.cn-asn', 'all:.cn-v', 'all:.cn-tele-row', 'all:.cn-status', 'all:.cn-line', '.cn-cli-cmd'],
    matchZoom: true,
  },
  {
    name: 'webrtc', hash: '#/tool/WebRTC%20Leak%20Test', nav: 'ALL TOOLS', tool: 'WebRTC Leak Test', ready: '.lk-page',
    seed: stubStun,
    // Candidates come from the stubbed STUN gathering; the design lists its own sample rows.
    // The DNS card runs only on DNS Leak Test where the design lists resolvers: give it the design
    // card's height so the atlas beside it lines up, and cover it.
    equalise: async (page, design) => {
      const h = await design.getByText('DNS RESOLVER LIST & LEAK SCORE', { exact: true }).first().evaluate(el => {
        let e: HTMLElement | null = el as HTMLElement;
        const isCard = (x: HTMLElement) => parseFloat(getComputedStyle(x).borderTopWidth) > 0 && parseFloat(getComputedStyle(x).borderTopLeftRadius) > 0;
        while (e && !isCard(e)) e = e.parentElement;
        return e ? e.getBoundingClientRect().height : null;
      });
      await page.evaluate(h => {
        const card = document.querySelector<HTMLElement>('[data-part=dns]');
        if (card && h) card.style.minHeight = `${h / ((card.getBoundingClientRect().height / card.offsetHeight) || 1)}px`;
        document.querySelectorAll<HTMLElement>('.lk-tile-text').forEach(t => { t.style.flex = '1'; });
      }, h);
    },
    cover: ['.lk-head', 'all:.lk-status-v', 'all:.lk-tile-text', '.lk-table', '.lk-legend', '[data-part=dns]'],
    matchZoom: true,
  },
  {
    name: 'speed', hash: '#/tool/Speed%20Test', nav: 'ALL TOOLS', tool: 'Speed Test', ready: '.sp-page',
    prepare: async page => {
      await page.locator('.sp-run').click(STEP);
      await page.waitForSelector('.sp-run:has-text("RETEST NOW")', { timeout: 60_000 });
    },
    // Throughput, latency and the tested host are this run's; the design shows its sample.
    cover: ['.sp-ident', '.sp-proto', '.sp-run', 'all:.sp-big', 'all:.sp-sub', 'all:.sp-stat-v', 'all:.sp-meter', '.sp-edges'],
    matchZoom: true,
  },
  {
    name: 'latency', hash: '#/tool/Global%20Latency%20Test', nav: 'ALL TOOLS', tool: 'Global Latency Test', ready: '.sp-page',
    prepare: async page => {
      await page.waitForSelector('.sp-run:has-text("RETEST NOW")', { timeout: 60_000 });
    },
    // Regions are AWS's, measured here (relabelled card title); values are this run's.
    cover: ['.sp-ident', '.sp-proto', '.sp-run', 'all:.sp-big', 'all:.sp-sub', 'all:.sp-stat-v', 'all:.sp-meter',
      '.sp-edges .sp-card-title', 'all:.sp-edge-code', 'all:.sp-edge-badge', 'all:.sp-edge-city', 'all:.sp-edge-ms',
      'all:.sp-edge-stats', 'all:.sp-edge-spark'],
    matchZoom: true,
  },
  {
    name: 'mtr', hash: '#/tool/MTR%20Test%20(Traceroute)', nav: 'ALL TOOLS', tool: 'MTR Test (Traceroute)', ready: '.mt-page',
    prepare: async page => {
      await page.locator('.mt-run').click(STEP);
      await page.waitForSelector('.mt-row', { timeout: 30_000 });
    },
    // Hops, the overlay and the header status come from the stubbed trace; the routing card
    // shows NOT RUN on this tool (no STUN) where the design shows its sample evaluation.
    cover: ['.mt-line', '.mt-overlay', 'all:.mt-row', '.mt-rule-head .mt-pill', '.mt-mono', 'all:.mt-node-sub', 'all:.mt-link', 'all:.mt-field'],
    matchZoom: true,
  },
  {
    name: 'routing', hash: '#/tool/Rule%20%2F%20Routing%20Test', nav: 'ALL TOOLS', tool: 'Rule / Routing Test', ready: '.mt-page',
    seed: stubStun,
    prepare: async page => {
      await page.waitForSelector('.mt-pill:has-text("EVALUATION")', { timeout: 30_000 });
      await page.locator('.mt-run').click(STEP);
      await page.waitForSelector('.mt-row', { timeout: 30_000 });
      await page.waitForSelector('.mt-pill:has-text("EVALUATION")', { timeout: 30_000 });
    },
    // The evaluation and exit addresses are measured; field labels are relabelled (UI-UX.md).
    cover: ['.mt-line', '.mt-overlay', 'all:.mt-row', '.mt-rule-head .mt-pill', '.mt-mono', 'all:.mt-node-sub', 'all:.mt-link', 'all:.mt-field'],
    matchZoom: true,
  },
  {
    name: 'dns', hash: '#/tool/DNS%20Resolution', nav: 'ALL TOOLS', tool: 'DNS Resolution', ready: '.dn-page',
    prepare: async page => {
      await page.waitForSelector('.dn-pill.ok', { timeout: 30_000 });
    },
    // Records, resolver timings and DNSSEC come from the stubbed API (UI-UX.md relabels);
    // the censorship card runs only on its own tool.
    cover: ['.dn-sec', '.dn-right', 'all:.dn-rec-row', 'all:.dn-res-row', 'all:.dn-node', 'all:.dn-dpi-row', '.dn-lead'],
    matchZoom: true,
  },
  {
    name: 'censorship', hash: '#/tool/Censorship%20Check', nav: 'ALL TOOLS', tool: 'Censorship Check', ready: '.dn-page',
    prepare: async page => {
      await page.waitForSelector('.dn-dpi-row:has-text("vantage points")', { timeout: 30_000 });
    },
    // Tiles are vantage points (server and browser), not the design's eight cities.
    cover: ['.dn-sec', '.dn-right', 'all:.dn-rec-row', 'all:.dn-res-row', 'all:.dn-node', 'all:.dn-dpi-row', '.dn-lead', 'all:.dn-sub-title'],
    matchZoom: true,
  },
  {
    name: 'blocklist', hash: '#/tool/IP%20Blocklist%20Check', nav: 'ALL TOOLS', tool: 'IP Blocklist Check', ready: '.sc',
    prepare: async page => {
      await page.waitForSelector('.sc-bl-verdict', { timeout: 30_000 });
    },
    // Lists that answered replace the design's six sample rows; DNS leak runs on its own tool.
    cover: ['.sc-bar', 'all:.sc-ov', '.sc-persona', '.sc-pfacts', '.sc-gauge-v', '.sc-bl-verdict', 'all:.sc-bl-row', '.sc-bottom'],
    narrow: ['.sc-top'],
    matchZoom: true,
  },
  {
    name: 'leak-dns', hash: '#/tool/DNS%20Leak%20Test', nav: 'ALL TOOLS', tool: 'DNS Leak Test', ready: '.lk-page',
    seed: stubStun,
    prepare: async page => {
      await page.waitForSelector('.lk-score', { timeout: 30_000 });
    },
    // Resolvers come from the stubbed /api/leak report; ENCRYPTION reads not available
    // (UI-UX.md relabels). The WebRTC card is not gathered on this tool, where the design
    // shows sample candidates: give it the design card's height and cover it.
    equalise: async (page, design) => {
      const h = await design.getByText('STUN/TURN CANDIDATE IP TABLE (WebRTC Signaling)', { exact: true }).first().evaluate(el => {
        let e: HTMLElement | null = el as HTMLElement;
        const isCard = (x: HTMLElement) => parseFloat(getComputedStyle(x).borderTopWidth) > 0 && parseFloat(getComputedStyle(x).borderTopLeftRadius) > 0;
        while (e && !isCard(e)) e = e.parentElement;
        return e ? e.getBoundingClientRect().height : null;
      });
      // A style rule, not an inline style, and a fixed height, not a minimum: the card's own
      // content can arrive after this step (later in dark runs) and would grow it again.
      const scale = await page.evaluate(() => {
        const card = document.querySelector<HTMLElement>('[data-part=webrtc]');
        return card ? (card.getBoundingClientRect().height / card.offsetHeight) || 1 : 1;
      });
      if (h) {
        const css = h / scale;
        await page.addStyleTag({ content: `[data-part=webrtc]{box-sizing:border-box !important;height:${css}px !important;min-height:${css}px !important;max-height:${css}px !important;overflow:hidden !important}` });
      }
      await page.evaluate(() => {
        document.querySelectorAll<HTMLElement>('.lk-tile-text').forEach(t => { t.style.flex = '1'; });
      });
      await page.waitForTimeout(200);
    },
    cover: ['[data-part=webrtc]', '.lk-head', 'all:.lk-status-v', 'all:.lk-tile-text', 'all:.lk-table', '.lk-legend', '.lk-score'],
    matchZoom: true,
  },
  {
    name: 'indepth-dns', hash: '#/tool/In-depth%20DNS%20Leak%20Test', nav: 'ALL TOOLS', tool: 'In-depth DNS Leak Test', ready: '.sc',
    prepare: async page => {
      await page.waitForSelector('.sc-dns-count', { timeout: 30_000 });
    },
    // Resolvers and the query count come from the stubbed /api/leak report; the third
    // column is the resolver's network type, not the design's encryption sample.
    cover: ['.sc-bar', 'all:.sc-ov', '.sc-persona', '.sc-pfacts', '[data-part=blocklist]', '.sc-bottom'],
    narrow: ['.sc-top'],
    matchZoom: true,
  },
  {
    name: 'report', hash: '#/', nav: null, ready: '.home-identity',
    prepare: async page => {
      await page.locator('button[title="Share diagnostic report"]').click(STEP);
      await page.waitForSelector('[role=dialog]');
    },
    prepareDesign: async page => {
      await page.locator('button[title="Copy share link"]').first().dispatchEvent('click', undefined, STEP);
    },
    // The design's sample has its first four tests run; here only some ran, and the
    // "(not tested)" suffix changes how the chips wrap.
    equalise: async page => {
      await page.evaluate(() => {
        const run = ['IP Infos', 'Network Connectivity', 'WebRTC Leak Test', 'DNS Leak Test'];
        document.querySelectorAll('.rp-chip').forEach(c => {
          const nt = c.querySelector('.rp-nt');
          if (run.some(n => c.textContent?.startsWith(n))) nt?.remove();
          else if (!nt) {
            const s = document.createElement('span');
            s.className = 'rp-nt';
            s.textContent = '(not tested)';
            c.append(s);
          }
        });
      });
    },
    // Only tests this browser ran are selectable; the link's state is this session's; the expiry
    // starts from Settings (default 30 days) where the design always opens at 15 mins.
    cover: ['.rp-count', '.rp-chips', '.rp-link', '.rp-select'],
  },
];

const settle = (page: Page, ms = 400) => page.waitForTimeout(ms);

async function stubApi(page: Page) {
  await page.route('**/api/ip', r => r.fulfill({ json: FIXTURE }));
  await page.route('**/api/health', r => r.fulfill({ json: { status: 'ok', geoip: { city: '2026-12-06' } } }));
  await page.route('**/api/bulk', r => r.fulfill({ json: BULK }));
  await page.route('**/api/whois/*', r => r.fulfill({ json: WHOIS }));
  await page.route('**/api/asn/*', r => r.fulfill({ json: ASN }));
  await page.route('**/api/mac/*', r => r.fulfill({ json: MAC }));
  await page.route('**/api/headers', r => r.fulfill({ json: { headers: [['user-agent', 'fixture']] } }));
  await page.route('**/api/speed/down*', r => {
    const n = Number(new URL(r.request().url()).searchParams.get('bytes') ?? 0);
    return r.fulfill({ body: Buffer.alloc(Math.min(n, 2_000_000)), contentType: 'application/octet-stream' });
  });
  await page.route('**/api/mtr/*', r => r.fulfill({ json: MTR }));
  await page.route('**/api/dns/*', r => r.fulfill({ json: DNS }));
  await page.route('**/api/resolvers/*', r => r.fulfill({ json: RESOLVERS }));
  await page.route('**/api/censorship/*', r => r.fulfill({ json: CENSORSHIP }));
  await page.route('**/api/blocklist/*', r => r.fulfill({ json: BLOCKLIST }));
  await page.route('**/api/leak', r => r.fulfill({ json: LEAK_START }));
  await page.route('**/api/leak/*', r => r.fulfill({ json: LEAK }));
  await page.route('**/cdn-cgi/trace', r => r.fulfill({ body: 'fl=1\ncolo=AMS\n' }));
  await page.route('**/api/speed/up', r => r.fulfill({ json: { received: r.request().postDataBuffer()?.length ?? 0 } }));
  // Tracker rows and anything else off this host fail, as a blocker would make them.
  await page.route(url => !['127.0.0.1', 'localhost'].includes(url.hostname), r => r.abort());
  // Global Latency's AWS regions answer at once (registered after the abort, so it wins).
  await page.route(url => url.hostname.endsWith('.amazonaws.com'), r => r.fulfill({ status: 200, body: 'healthy: dynamodb' }));
  await page.route('**/api/status', r => r.fulfill({ json: STATUS }));
}

/// Tools added after the design (Phase 6): their sidebar entries are hidden on ours. The
/// summary bar's "Network type" item (also Phase 6) is hidden with its dot, so a longer bar
/// cannot wrap and move what is below it; both are checked by their own screenshots.
const NEW_TOOLS = ['Ping Test', 'SSL / TLS Checker', 'Port Check', 'Email Header Analyzer'];

async function hidePhase6(page: Page) {
  await page.evaluate(names => {
    const hide = (el: Element | null) => { if (el instanceof HTMLElement) el.style.display = 'none'; };
    for (const n of names) document.querySelectorAll(`.side-item[data-tool="${n}"]`).forEach(hide);
    document.querySelectorAll('[data-part=network-type]').forEach(el => {
      hide(el.previousElementSibling?.classList.contains('ii-dot') ? el.previousElementSibling : null);
      hide(el);
    });
  }, NEW_TOOLS);
}

async function hideCanvases(page: Page) {
  await page.addStyleTag({ content: 'canvas{visibility:hidden !important}' });
}

/// Nothing is removed any more: the sponsor strip is back on both sides (2026-12-10) and
/// the floating buttons exist on both; the strip's cards are covered in coverRects. The
/// design only re-fits on its own renders, so a resize makes it fit the content it shows.
async function hideRemoved(page: Page) {
  await page.evaluate(() => window.dispatchEvent(new Event('resize')));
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

async function coverRects(page: Page, s: Screen, width: number): Promise<Rect[]> {
  const sels = ['.hdr-brand', '.hdr-search', '[data-sponsors] .spons-window', ...s.cover, ...(width < 900 ? s.narrow ?? [] : [])];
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
      for (const s of SCREENS.filter(x => !ONLY || ONLY.includes(x.name))) {
        const name = `${width}-${theme}-live-${s.name}`;
        await ours.setViewportSize({ width, height: HEIGHT });
        if (s.seed) await s.seed(ours, true);
        await ours.goto('about:blank');
        await ours.goto(OURS + s.hash);
        await ours.waitForSelector(s.ready);
        await ours.locator(`button[title="${title}"]`).first().click(PICK);
        if (s.prepare) {
          await s.prepare(ours);
          // Clicking scrolls the control into view; screenshots start at the top.
          await ours.evaluate(() => window.scrollTo(0, 0));
        }
        await hidePhase6(ours);
        await hideCanvases(ours);
        await ours.evaluate(() => document.fonts.ready);
        await settle(ours, 1600);

        if (s.seed) await s.seed(design, false);
        await openDesign(design, s, width, title);
        await hideRemoved(design);
        if (s.prepareDesign) await s.prepareDesign(design);
        await hideCanvases(design);
        await design.evaluate(() => document.fonts.ready);
        await settle(design, 1600);
        if (s.matchZoom) await useZoom(ours, await zoomOf(design));

        if (s.equalise) await s.equalise(ours, design);
        const rects = await coverRects(ours, s, width);
        await cover(ours, rects);
        const mine = await ours.screenshot({ animations: 'disabled' });
        await cover(design, rects);
        writeFileSync(join(BASELINES, `${name}.png`), await design.screenshot({ animations: 'disabled' }));

        expect.soft(mine, s.name).toMatchSnapshot(`${name}.png`, { maxDiffPixelRatio: MAX_DIFF });
      }
    });
  }
}
