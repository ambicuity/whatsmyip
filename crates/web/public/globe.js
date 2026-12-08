/* Made by: Ritesh Rana · Email: contact@riteshrana.engineer
   Version: 0.1.0 · Updated: 2026-12-08
   Copyright © 2026 Ritesh Rana. All rights reserved.
   SPDX-License-Identifier: AGPL-3.0-or-later
   3D globe and sparkline custom elements from the approved design; map libraries load from ./vendor. */
(function () {
if (window.__ipGlobeLoaded) return; window.__ipGlobeLoaded = true;
const D = Math.PI / 180;
const isDark = () => document.documentElement.getAttribute('data-theme') !== 'light';
const loadScript = src => new Promise((res, rej) => { const s = document.createElement('script'); s.src = src; s.onload = res; s.onerror = rej; document.head.appendChild(s); });
let landP = null;
function loadLand() {
  if (landP) return landP;
  landP = (async () => {
    if (!window.d3 || !window.d3.geoPath) { await loadScript('./vendor/d3-array.min.js'); await loadScript('./vendor/d3-geo.min.js'); }
    if (!window.topojson) await loadScript('./vendor/topojson-client.min.js');
    const topo = await (await fetch('./vendor/land-110m.json')).json();
    const land = topojson.feature(topo, topo.objects.land);
    const W = 1440, H = 720, c = document.createElement('canvas'); c.width = W; c.height = H;
    const x = c.getContext('2d');
    const proj = d3.geoEquirectangular().scale(W / (2 * Math.PI)).translate([W / 2, H / 2]);
    x.fillStyle = '#000'; x.beginPath(); d3.geoPath(proj, x)(land); x.fill();
    const data = x.getImageData(0, 0, W, H).data;
    return (lat, lon) => {
      const px = ((Math.floor((lon + 180) / 360 * W) % W) + W) % W, py = Math.max(0, Math.min(H - 1, Math.floor((90 - lat) / 180 * H)));
      return data[(py * W + px) * 4 + 3] > 128;
    };
  })();
  return landP;
}

class Base extends HTMLElement {
  connectedCallback() {
    this.style.display = 'block'; if (!this.style.position) this.style.position = 'relative';
    if (!this.style.width) this.style.width = '100%'; if (!this.style.height) this.style.height = '100%';
    if (!this.cv) {
      this.cv = document.createElement('canvas');
      Object.assign(this.cv.style, { position: 'absolute', left: '0', top: '0', width: '100%', height: '100%', display: 'block' });
      this.appendChild(this.cv); this.ctx = this.cv.getContext('2d'); this.init && this.init();
    }
    this.ro = new ResizeObserver(() => this.resize()); this.ro.observe(this); this.resize();
    const loop = t => {
      this.raf = requestAnimationFrame(loop);
      const cw = this.clientWidth, ch = this.clientHeight;
      if (Math.abs(cw - (this.w || 0)) > 0.5 || Math.abs(ch - (this.h || 0)) > 0.5) this.resize();
      if (this.w > 0 && this.h > 0) this.draw(t / 1000);
    };
    cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(loop);
  }
  disconnectedCallback() { cancelAnimationFrame(this.raf); this.ro && this.ro.disconnect(); }
  resize() {
    const dpr = Math.min(2, window.devicePixelRatio || 1), W = this.clientWidth, H = this.clientHeight;
    this.w = W; this.h = H;
    this.cv.width = Math.max(1, Math.round(W * dpr)); this.cv.height = Math.max(1, Math.round(H * dpr));
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0); this.onResize && this.onResize();
  }
  attr(n, d) { const v = this.getAttribute('data-' + n); return v == null || v === '' ? d : v; }
}

const ORIGIN = [37.77, -122.42];
const TARGETS = [[40.71, -74.0], [51.5, -0.12], [50.11, 8.68], [35.68, 139.7], [-23.55, -46.63], [19.43, -99.13], [64.1, -21.9]];
const vec = (lat, lon) => [Math.cos(lat * D) * Math.sin(lon * D), Math.sin(lat * D), Math.cos(lat * D) * Math.cos(lon * D)];

class IpGlobe extends Base {
  init() {
    this.lon0 = -96; this.tilt = 0.4; this.last = 0; this.drag = null;
    loadLand().then(f => this.build(f)).catch(e => console.warn('globe: land data unavailable', e));
    this.cv.style.cursor = 'grab'; this.cv.style.touchAction = 'none';
    this.cv.addEventListener('pointerdown', e => { this.drag = { x: e.clientX, y: e.clientY, l: this.lon0, t: this.tilt }; this.cv.setPointerCapture(e.pointerId); this.cv.style.cursor = 'grabbing'; });
    this.cv.addEventListener('pointermove', e => { if (!this.drag) return; this.lon0 = this.drag.l - (e.clientX - this.drag.x) * 0.35; this.tilt = Math.max(-0.3, Math.min(1.0, this.drag.t + (e.clientY - this.drag.y) * 0.004)); });
    const up = () => { this.drag = null; this.cv.style.cursor = 'grab'; };
    this.cv.addEventListener('pointerup', up); this.cv.addEventListener('pointercancel', up);
    let sd = 7; const rnd = () => (sd = (sd * 16807) % 2147483647) / 2147483647;
    this.mesh = Array.from({ length: 18 }, () => vec(-50 + rnd() * 120, -180 + rnd() * 360));
    this.edges = []; this.mesh.forEach((a, i) => { this.mesh.map((b, j) => [j, (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2]).filter(x => x[0] !== i).sort((p, q) => p[1] - q[1]).slice(0, 2).forEach(([j]) => this.edges.push([i, j])); });
    this.parts = Array.from({ length: 46 }, () => { const v = vec(-70 + rnd() * 140, -180 + rnd() * 360), r = 1.2 + rnd() * 0.55; return [v[0] * r, v[1] * r, v[2] * r]; });
    this.arcs = TARGETS.map(b => {
      const A = vec(...ORIGIN), B = vec(...b), dot = A[0] * B[0] + A[1] * B[1] + A[2] * B[2], w = Math.acos(Math.max(-1, Math.min(1, dot))), sw = Math.sin(w);
      const lift = 0.06 + 0.22 * (w / Math.PI), pts = [];
      for (let i = 0; i <= 60; i++) {
        const t = i / 60, a = Math.sin((1 - t) * w) / sw, c = Math.sin(t * w) / sw, r = 1 + lift * Math.sin(Math.PI * t);
        pts.push([(a * A[0] + c * B[0]) * r, (a * A[1] + c * B[1]) * r, (a * A[2] + c * B[2]) * r]);
      }
      return pts;
    });
  }
  build(isLand) {
    const sl = [], cl = [], ln = [], city = [], step = 1.15;
    for (let la = -58; la <= 82; la += step) {
      const n = Math.round(360 * Math.cos(la * D) / step);
      for (let i = 0; i < n; i++) {
        const lo = -180 + i * 360 / n; if (!isLand(la, lo)) continue;
        sl.push(Math.sin(la * D)); cl.push(Math.cos(la * D)); ln.push(lo * D);
        let p = 0.03;
        if (la > 25 && la < 49 && lo > -124 && lo < -68) p = 0.2;
        else if (la > 36 && la < 60 && lo > -10 && lo < 30) p = 0.14;
        else if (la > 20 && la < 40 && lo > 100 && lo < 142) p = 0.1;
        else if (la > -35 && la < -5 && lo > -60 && lo < -35) p = 0.1;
        city.push(Math.random() < p ? 1 : 0);
      }
    }
    this.dots = { sl: Float32Array.from(sl), cl: Float32Array.from(cl), ln: Float32Array.from(ln), city: Uint8Array.from(city), n: sl.length };
  }
  rot(p) {
    const c0 = Math.cos(this.lon0 * D), s0 = Math.sin(this.lon0 * D), ct = Math.cos(this.tilt), st = Math.sin(this.tilt);
    const x = p[0] * c0 - p[2] * s0, z = p[2] * c0 + p[0] * s0, y = p[1];
    return [this.cx + this.R * x, this.cy - this.R * (y * ct - z * st), y * st + z * ct, x, y * ct - z * st];
  }
  rings(variant) {
    if (variant === 'atlas') return [{ rx: 1.38, ry: 0.36, rot: -0.22, c: 'cyan', a: 0.42, sat: 0.2 }, { rx: 1.6, ry: 0.46, rot: 0.14, c: 'cyan', a: 0.3 }, { rx: 1.22, ry: 0.3, rot: 0.95, c: 'cyan', a: 0.35, sat: -0.15 }];
    if (variant === 'panel') return [{ rx: 1.32, ry: 0.4, rot: 0, c: 'cyan', a: 0.45 }, { rx: 1.62, ry: 0.5, rot: 0, c: 'cyan', a: 0.32, sat: 0.22 }, { rx: 1.92, ry: 0.6, rot: 0, c: 'cyan', a: 0.22 }];
    return [
      { rx: 1.52, ry: 0.4, rot: -0.02, c: 'gray', a: 0.5, sat: 0.12 },
      { rx: 1.17, ry: 0.56, rot: 0.06, c: 'cyan', a: 0.55 },
      { rx: 1.24, ry: 0.32, rot: -0.95, c: 'cyan', a: 0.6, sat: -0.2 },
      { rx: 1.12, ry: 0.27, rot: 0.82, c: 'cyan', a: 0.45, sat: 0.16 },
    ];
  }
  drawRings(rings, pass, dark, cyan, t) {
    const ctx = this.ctx, R = this.R;
    for (const r of rings) {
      ctx.save(); ctx.translate(this.cx, this.cy); ctx.rotate(r.rot);
      ctx.beginPath(); ctx.ellipse(0, 0, r.rx * R, r.ry * R, 0, pass === 'back' ? Math.PI : 0, pass === 'back' ? 2 * Math.PI : Math.PI);
      ctx.strokeStyle = r.c === 'gray' ? (dark ? `rgba(150,180,200,${r.a * 0.8})` : `rgba(80,110,135,${r.a})`) : `rgba(${cyan},${r.a})`;
      ctx.lineWidth = 1.2; ctx.stroke();
      if (r.sat) {
        const th = t * r.sat * 2, s = Math.sin(th);
        if ((pass === 'front') === (s > 0)) {
          const x = Math.cos(th) * r.rx * R, y = s * r.ry * R;
          const g = ctx.createRadialGradient(x, y, 0, x, y, 9); g.addColorStop(0, `rgba(${cyan},.6)`); g.addColorStop(1, `rgba(${cyan},0)`);
          ctx.fillStyle = g; ctx.beginPath(); ctx.arc(x, y, 9, 0, 7); ctx.fill();
          ctx.fillStyle = dark ? '#E0FAFF' : '#4F8FB8'; ctx.beginPath(); ctx.arc(x, y, 2.6, 0, 7); ctx.fill();
        }
      }
      ctx.restore();
    }
  }
  draw(t) {
    const ctx = this.ctx, w = this.w, h = this.h, dark = isDark(), variant = this.attr('variant', 'hero');
    const dt = this.last ? Math.min(0.05, t - this.last) : 0; this.last = t;
    if (this.attr('rotate', 'on') === 'on' && !this.drag) { const r = document.documentElement, sp = { Slow: 2, Normal: 5, Fast: 10 }[r.getAttribute('data-globe-speed')] || 5; this.lon0 -= dt * (r.hasAttribute('data-reduce-motion') ? 1.5 : sp); }
    const G = { status: [0.5, w * 0.4, h * 0.42], hero: [0.44, w * 0.21, h * 0.315], stage: [0.5, w * 0.2, h * 0.37], atlas: [0.5, w * 0.2, h * 0.38], panel: [0.52, w * 0.17, h * 0.4] }[variant] || [0.52, w * 0.17, h * 0.4];
    const cx = this.cx = w / 2, cy = this.cy = h * G[0];
    const R = this.R = Math.min(G[1], G[2]);
    const glass = this.attr('skin', '') === 'glass';
    const cyan = dark ? '0,210,255' : '0,180,216', ping = this.attr('ping', 'off') === 'on', showArcs = this.attr('arcs', 'on') === 'on', sat = this.attr('layer', 'dots') === 'satellite';
    ctx.clearRect(0, 0, w, h);
    let g = ctx.createRadialGradient(cx, cy, R * 0.8, cx, cy, R * 1.5);
    g.addColorStop(0, `rgba(${cyan},${dark ? 0.42 : 0.5})`); g.addColorStop(0.3, `rgba(${cyan},${dark ? 0.12 : 0.16})`); g.addColorStop(1, `rgba(${cyan},0)`);
    ctx.fillStyle = g; ctx.beginPath(); ctx.arc(cx, cy, R * 1.5, 0, 7); ctx.fill();
    const rings = this.rings(variant);
    this.drawRings(rings, 'back', dark, cyan, t);
    g = ctx.createRadialGradient(cx - R * 0.3, cy - R * 0.38, R * 0.05, cx, cy, R * 1.02);
    if (glass) { g.addColorStop(0, 'rgba(255,255,255,.97)'); g.addColorStop(0.6, 'rgba(236,246,250,.93)'); g.addColorStop(1, 'rgba(200,228,238,.9)'); }
    else if (dark) { g.addColorStop(0, '#1d5068'); g.addColorStop(0.5, '#0d2b3d'); g.addColorStop(1, '#05131d'); }
    else { g.addColorStop(0, '#2f6a82'); g.addColorStop(0.55, '#173f53'); g.addColorStop(1, '#0b2232'); }
    ctx.fillStyle = g; ctx.beginPath(); ctx.arc(cx, cy, R, 0, 7); ctx.fill();
    g = ctx.createRadialGradient(cx, cy, R * 0.72, cx, cy, R);
    g.addColorStop(0, `rgba(${cyan},0)`); g.addColorStop(1, `rgba(${cyan},${dark ? 0.38 : 0.45})`);
    ctx.fillStyle = g; ctx.beginPath(); ctx.arc(cx, cy, R, 0, 7); ctx.fill();
    ctx.strokeStyle = `rgba(${cyan},.7)`; ctx.lineWidth = 1.2; ctx.beginPath(); ctx.arc(cx, cy, R, 0, 7); ctx.stroke();
    // graticule
    ctx.strokeStyle = glass ? 'rgba(90,140,165,.13)' : `rgba(${cyan},.14)`; ctx.lineWidth = 0.8; ctx.beginPath();
    const seg = (pts) => { let on = false; for (const p of pts) { const q = this.rot(p); if (q[2] > 0) { on ? ctx.lineTo(q[0], q[1]) : ctx.moveTo(q[0], q[1]); on = true; } else on = false; } };
    for (let lo = -180; lo < 180; lo += 20) { const pts = []; for (let la = -80; la <= 80; la += 4) pts.push(vec(la, lo)); seg(pts); }
    for (let la = -60; la <= 60; la += 20) { const pts = []; for (let lo = -180; lo <= 180; lo += 4) pts.push(vec(la, lo)); seg(pts); }
    ctx.stroke();
    // land dots
    if (this.dots) {
      const d = this.dots, ct = Math.cos(this.tilt), st = Math.sin(this.tilt), l0 = this.lon0 * D;
      const B = [new Path2D(), new Path2D(), new Path2D(), new Path2D(), new Path2D()], halo = new Path2D(), core = new Path2D();
      const sz = R / (sat ? 120 : 200);
      for (let i = 0; i < d.n; i++) {
        const l = d.ln[i] - l0, c = d.cl[i], x = c * Math.sin(l), y = d.sl[i], z = c * Math.cos(l), z2 = y * st + z * ct;
        if (z2 < 0.04) continue;
        const px = cx + R * x, py = cy - R * (y * ct - z * st), s = sz * (0.5 + 0.5 * z2);
        B[Math.min(4, (z2 * 5) | 0)].rect(px - s / 2, py - s / 2, s, s);
        if (d.city[i] && !sat && !glass) { halo.moveTo(px + 2.4, py); halo.arc(px, py, 2.4, 0, 7); core.moveTo(px + 0.9, py); core.arc(px, py, 0.9, 0, 7); }
      }
      const col = glass ? '100,116,139' : sat ? '80,190,215' : (dark ? '110,222,248' : '160,230,245');
      B.forEach((p, b) => { ctx.fillStyle = `rgba(${col},${glass ? 0.14 + b * 0.11 : sat ? 0.25 + b * 0.12 : 0.2 + b * 0.17})`; ctx.fill(p); });
      ctx.fillStyle = 'rgba(200,245,255,.16)'; ctx.fill(halo);
      ctx.fillStyle = 'rgba(240,253,255,.85)'; ctx.fill(core);
    }
    if (variant === 'atlas') {
      const M = this.mesh.map(p => this.rot(p));
      ctx.strokeStyle = `rgba(${cyan},.55)`; ctx.lineWidth = 1; ctx.beginPath();
      this.edges.forEach(([i, j]) => { if (M[i][2] > -0.1 && M[j][2] > -0.1) { ctx.moveTo(M[i][0], M[i][1]); ctx.lineTo(M[j][0], M[j][1]); } }); ctx.stroke();
      M.forEach(q => { if (q[2] <= 0) return; const gg = ctx.createRadialGradient(q[0], q[1], 0, q[0], q[1], 9); gg.addColorStop(0, `rgba(${cyan},.7)`); gg.addColorStop(1, `rgba(${cyan},0)`); ctx.fillStyle = gg; ctx.beginPath(); ctx.arc(q[0], q[1], 9, 0, 7); ctx.fill(); ctx.fillStyle = '#E6FBFF'; ctx.beginPath(); ctx.arc(q[0], q[1], 2.6, 0, 7); ctx.fill(); });
      this.parts.forEach(p => { const q = this.rot(p); if (q[2] < 0 && q[3] * q[3] + q[4] * q[4] < 1) return; ctx.fillStyle = `rgba(${cyan},${0.35 + 0.4 * Math.max(0, q[2])})`; ctx.beginPath(); ctx.arc(q[0], q[1], 1.6, 0, 7); ctx.fill(); });
    }
    // arcs
    if (showArcs) {
      this.arcs.forEach((pts, k) => {
        const P = pts.map(p => this.rot(p)), vis = q => q[2] > 0 || (q[3] * q[3] + q[4] * q[4]) > 1;
        const ac = glass ? (k % 2 ? '20,184,166' : '37,99,235') : cyan;
        for (const [lw, a] of [[4, 0.12], [1.3, 0.85]]) {
          ctx.strokeStyle = `rgba(${ac},${a})`; ctx.lineWidth = lw; ctx.beginPath(); let on = false;
          for (const q of P) { if (vis(q)) { on ? ctx.lineTo(q[0], q[1]) : ctx.moveTo(q[0], q[1]); on = true; } else on = false; }
          ctx.stroke();
        }
        const e = P[P.length - 1];
        if (e[2] > 0) { ctx.fillStyle = `rgba(${cyan},.3)`; ctx.beginPath(); ctx.arc(e[0], e[1], 5, 0, 7); ctx.fill(); ctx.fillStyle = dark ? '#C9F6FF' : '#E6FBFF'; ctx.beginPath(); ctx.arc(e[0], e[1], 2.2, 0, 7); ctx.fill(); }
        if (ping) {
          const q = P[Math.floor(((t * 0.35 + k * 0.23) % 1) * (P.length - 1))];
          if (vis(q)) { const gg = ctx.createRadialGradient(q[0], q[1], 0, q[0], q[1], 8); gg.addColorStop(0, 'rgba(255,255,255,.95)'); gg.addColorStop(0.3, `rgba(${cyan},.6)`); gg.addColorStop(1, `rgba(${cyan},0)`); ctx.fillStyle = gg; ctx.beginPath(); ctx.arc(q[0], q[1], 8, 0, 7); ctx.fill(); }
        }
      });
    }
    // beacon
    const b = this.rot(vec(...ORIGIN));
    if (b[2] > 0) {
      g = ctx.createRadialGradient(b[0], b[1], 0, b[0], b[1], R * 0.14); g.addColorStop(0, `rgba(${cyan},.55)`); g.addColorStop(1, `rgba(${cyan},0)`);
      ctx.fillStyle = g; ctx.beginPath(); ctx.arc(b[0], b[1], R * 0.14, 0, 7); ctx.fill();
      ctx.lineWidth = 1.2;
      if (ping) for (let k = 0; k < 3; k++) { const ph = (t / 1.8 + k / 3) % 1; ctx.strokeStyle = `rgba(${cyan},${(1 - ph) * 0.9})`; ctx.beginPath(); ctx.arc(b[0], b[1], 5 + ph * R * 0.13, 0, 7); ctx.stroke(); }
      else [[9, 0.7], [15, 0.4], [22, 0.2]].forEach(([r, a]) => { ctx.strokeStyle = `rgba(${cyan},${a})`; ctx.beginPath(); ctx.arc(b[0], b[1], r, 0, 7); ctx.stroke(); });
      ctx.fillStyle = '#fff'; ctx.beginPath(); ctx.arc(b[0], b[1], 3.8, 0, 7); ctx.fill();
    }
    this.drawRings(rings, 'front', dark, cyan, t);
    if (this.attr('labels', 'off') === 'on') {
      const L = [['SFO: 2ms', this.rot(vec(...ORIGIN))]].concat(['NYC: 38ms', 'LHR: 76ms', 'FRA: 84ms', 'NRT: 112ms'].map((s, i) => [s, this.rot(this.arcs[i][this.arcs[i].length - 1])]));
      ctx.font = '500 11.5px Inter, system-ui, sans-serif'; ctx.textBaseline = 'middle';
      L.forEach(([s, q], i) => {
        if (q[2] <= 0) return;
        const tw = ctx.measureText(s).width + 14, x = i === 0 ? q[0] - tw - 10 : q[0] + 10, y = q[1] + (i === 2 ? -16 : 4);
        ctx.fillStyle = dark ? 'rgba(12,17,25,.92)' : 'rgba(255,255,255,.95)'; ctx.strokeStyle = dark ? 'rgba(255,255,255,.14)' : 'rgba(15,23,42,.12)'; ctx.lineWidth = 1;
        ctx.beginPath(); ctx.roundRect ? ctx.roundRect(x, y - 11, tw, 22, 4) : ctx.rect(x, y - 11, tw, 22); ctx.fill(); ctx.stroke();
        ctx.fillStyle = dark ? '#fff' : '#0F172A'; ctx.fillText(s, x + 7, y);
        ctx.fillStyle = i === 0 ? '#2563EB' : '#14B8A6'; ctx.beginPath(); ctx.arc(q[0], q[1], 4, 0, 7); ctx.fill(); ctx.strokeStyle = '#fff'; ctx.lineWidth = 1.5; ctx.stroke();
      });
    }
    if (variant === 'hero' || variant === 'stage') {
      ctx.setLineDash([5, 6]); ctx.strokeStyle = dark ? 'rgba(148,180,200,.4)' : 'rgba(100,130,155,.45)'; ctx.lineWidth = 1.1;
      ctx.beginPath(); ctx.arc(cx, cy, R * 1.15, 0, 7); ctx.stroke(); ctx.setLineDash([]);
    }
  }
}

class IpFlatmap extends Base {
  init() { loadLand().then(f => { this.isLand = f; this.cache = null; }).catch(() => {}); }
  onResize() { this.cache = null; }
  draw(t) {
    const ctx = this.ctx, w = this.w, h = this.h, dark = isDark();
    ctx.clearRect(0, 0, w, h); if (!this.isLand) return;
    const LAT0 = 78, LAT1 = -56, ar = 360 / (LAT0 - LAT1), mw = Math.min(w, h * ar), mh = mw / ar, ox = (w - mw) / 2, oy = (h - mh) / 2;
    const P = (la, lo) => [ox + (lo + 180) / 360 * mw, oy + (LAT0 - la) / (LAT0 - LAT1) * mh];
    if (!this.cache) {
      const p = new Path2D(), s = 2.6;
      for (let y = 0; y < mh; y += s) for (let x = 0; x < mw; x += s) { const lo = x / mw * 360 - 180, la = LAT0 - y / mh * (LAT0 - LAT1); if (this.isLand(la, lo)) p.rect(ox + x, oy + y, 1.6, 1.6); }
      this.cache = p;
    }
    ctx.fillStyle = dark ? 'rgba(148,163,184,.32)' : 'rgba(100,116,139,.36)'; ctx.fill(this.cache);
    const cyan = dark ? '0,210,255' : '0,180,216';
    const route = [[37.6, -122.4], [40.7, -74.0], [51.5, -0.45], [50.1, 8.7], [35.8, 140.4]].map(([a, b]) => P(a, b));
    const curves = [];
    for (let i = 0; i < route.length - 1; i++) {
      const [a, b] = [route[i], route[i + 1]], dx = b[0] - a[0], c = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - Math.max(6, Math.abs(dx) * 0.22)];
      curves.push([a, c, b]);
      const gr = ctx.createLinearGradient(a[0], 0, b[0], 0); gr.addColorStop(0, `rgba(${cyan},.95)`); gr.addColorStop(1, 'rgba(59,130,246,.95)');
      ctx.strokeStyle = gr; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(...a); ctx.quadraticCurveTo(...c, ...b); ctx.stroke();
    }
    const u = (t * 0.25) % 1, ci = Math.min(curves.length - 1, Math.floor(u * curves.length)), lt = u * curves.length - ci, [a, c, b] = curves[ci];
    const qx = (1 - lt) ** 2 * a[0] + 2 * (1 - lt) * lt * c[0] + lt * lt * b[0], qy = (1 - lt) ** 2 * a[1] + 2 * (1 - lt) * lt * c[1] + lt * lt * b[1];
    const gg = ctx.createRadialGradient(qx, qy, 0, qx, qy, 6); gg.addColorStop(0, 'rgba(255,255,255,.95)'); gg.addColorStop(1, `rgba(${cyan},0)`); ctx.fillStyle = gg; ctx.beginPath(); ctx.arc(qx, qy, 6, 0, 7); ctx.fill();
    route.forEach((p, i) => { ctx.fillStyle = i === 0 ? '#14C8B8' : (i === route.length - 1 ? '#2563EB' : '#3B82F6'); ctx.strokeStyle = dark ? '#0A0A0A' : '#fff'; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.arc(p[0], p[1], i === 0 ? 4 : 3.2, 0, 7); ctx.fill(); ctx.stroke(); });
  }
}

class IpArcviz extends Base {
  draw(t) {
    const ctx = this.ctx, w = this.w, h = this.h, dark = isDark();
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = dark ? 'rgba(148,163,184,.16)' : 'rgba(100,116,139,.18)';
    for (let x = 8; x < w; x += 12) for (let y = 26; y < h; y += 12) ctx.fillRect(x, y, 1, 1);
    const top = 34, bot = h - 12, ox = 40, oy = (top + bot) / 2 + 4, dx = w - 70;
    const E = [['NYC', 38, '20,184,166'], ['LHR', 76, '56,189,248'], ['FRA', 84, '59,130,246'], ['NRT', 112, '245,158,11']];
    const txt = dark ? '226,232,240' : '15,23,42', sub = dark ? '148,163,184' : '100,116,139';
    E.forEach(([code, ms, col], i) => {
      const ty = E.length > 1 ? top + (bot - top) * i / (E.length - 1) : oy;
      const cx = (ox + dx) / 2, cy = Math.max(top - 6, Math.min(oy, ty) - 18 - Math.abs(ty - oy) * 0.15);
      const P = u => [(1 - u) * (1 - u) * ox + 2 * (1 - u) * u * cx + u * u * dx, (1 - u) * (1 - u) * oy + 2 * (1 - u) * u * cy + u * u * ty];
      const grd = ctx.createLinearGradient(ox, 0, dx, 0); grd.addColorStop(0, 'rgba(' + col + ',.15)'); grd.addColorStop(1, 'rgba(' + col + ',.85)');
      ctx.strokeStyle = grd; ctx.lineWidth = 1.4; ctx.beginPath(); ctx.moveTo(ox, oy); ctx.quadraticCurveTo(cx, cy, dx, ty); ctx.stroke();
      const speed = 0.55 * 38 / ms;
      for (let k = 0; k < 2; k++) {
        const u = ((t * speed + k * 0.5 + i * 0.17) % 1);
        for (let j = 0; j < 6; j++) { const uu = Math.max(0, u - j * 0.018), [px, py] = P(uu); ctx.fillStyle = 'rgba(' + col + ',' + (0.9 - j * 0.15) + ')'; ctx.beginPath(); ctx.arc(px, py, 2.2 - j * 0.25, 0, 7); ctx.fill(); }
      }
      ctx.fillStyle = 'rgba(' + col + ',.18)'; ctx.beginPath(); ctx.arc(dx, ty, 6.5, 0, 7); ctx.fill();
      ctx.fillStyle = 'rgba(' + col + ',1)'; ctx.beginPath(); ctx.arc(dx, ty, 3, 0, 7); ctx.fill();
      ctx.textBaseline = 'middle';
      ctx.font = '600 10.5px Inter, system-ui, sans-serif'; ctx.fillStyle = 'rgba(' + txt + ',.95)'; ctx.fillText(code, dx + 11, ty);
      const cw = ctx.measureText(code).width;
      ctx.font = '500 10px "JetBrains Mono", monospace'; ctx.fillStyle = 'rgba(' + col + ',1)'; ctx.fillText(ms + 'ms', dx + 15 + cw, ty);
    });
    const pr = 9 + 3 * Math.sin(t * 3);
    ctx.strokeStyle = 'rgba(0,210,255,' + (0.5 - 0.15 * Math.sin(t * 3)) + ')'; ctx.lineWidth = 1; ctx.beginPath(); ctx.arc(ox, oy, pr, 0, 7); ctx.stroke();
    ctx.fillStyle = dark ? '#0A0A0A' : '#fff'; ctx.strokeStyle = 'rgba(0,210,255,1)'; ctx.lineWidth = 2; ctx.beginPath(); ctx.arc(ox, oy, 5, 0, 7); ctx.fill(); ctx.stroke();
    ctx.font = '600 10px Inter, system-ui, sans-serif'; ctx.fillStyle = 'rgba(' + sub + ',1)'; ctx.textAlign = 'center'; ctx.fillText('YOU · SFO', ox + 2, oy + 17); ctx.textAlign = 'left';
  }
}

class IpSpark extends Base {
  init() {
    const gen = (base, spike) => Array.from({ length: 512 }, () => { const r = Math.random(); return r < spike ? 0.55 + Math.random() * 0.4 : base + Math.random() * 0.12; });
    this.A = gen(0.14, 0.08); this.B = gen(0.2, 0.06);
  }
  draw(t) {
    const ctx = this.ctx, w = this.w, h = this.h, dark = isDark(), cyan = dark ? '0,210,255' : '0,180,216', v = this.attr('variant', 'line');
    ctx.clearRect(0, 0, w, h);
    const Y = x => h - 3 - x * (h - 8);
    if (v === 'line') {
      ctx.strokeStyle = dark ? 'rgba(148,163,184,.12)' : 'rgba(100,116,139,.14)'; ctx.lineWidth = 1; ctx.beginPath();
      for (let x = 0.5; x < w; x += 9) { ctx.moveTo(x, 0); ctx.lineTo(x, h); } ctx.stroke();
      const series = (arr, col, lw, off) => {
        const S = x => { const f = x / 5 + t * 6 + off, i = Math.floor(f), fr = f - i, a = arr[i % 512], b = arr[(i + 1) % 512]; return a + (b - a) * (0.5 - Math.cos(fr * Math.PI) / 2); };
        ctx.beginPath(); for (let x = 0; x <= w; x += 2) { const y = Y(S(x)); x ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }
        ctx.strokeStyle = col; ctx.lineWidth = lw; ctx.stroke();
      };
      series(this.B, 'rgba(59,130,246,.85)', 1.2, 90); series(this.A, `rgba(${cyan},1)`, 1.5, 0);
    } else if (v === 'dl' || v === 'ul') {
      ctx.strokeStyle = dark ? 'rgba(148,163,184,.12)' : 'rgba(100,116,139,.13)'; ctx.lineWidth = 1; ctx.beginPath();
      for (let i = 0; i <= 14; i++) { const x = Math.round(i * w / 14) + 0.5; ctx.moveTo(x, 0); ctx.lineTo(x, h); }
      for (let j = 0; j <= 4; j++) { const y = Math.round(j * h / 4) + 0.5; ctx.moveTo(0, y); ctx.lineTo(w, y); } ctx.stroke();
      const prog = +this.attr('progress', '1');
      const S = (sh, k, top, wob) => x => top / (1 + Math.exp(-(x - sh) * k)) + wob * Math.sin(x * 18 + t * 1.4) * Math.min(1, x * 3);
      const ser = v === 'dl' ? [[S(0.27, 13, 0.86, 0.02), '37,99,235', 0.22], [S(0.2, 16, 0.86, 0.035), '56,189,248', 0]] : [[S(0.3, 13, 0.66, 0.018), '20,184,166', 0.2]];
      ser.forEach(([fn, col, fa]) => {
        const end = Math.max(0.02, Math.min(1, prog)) * w, path = new Path2D(); ctx.beginPath();
        for (let x = 0; x <= end; x += 2) { const y = Y(fn(x / w)); x ? ctx.lineTo(x, y) : ctx.moveTo(x, y); path.lineTo(x, y); }
        ctx.strokeStyle = `rgba(${col},1)`; ctx.lineWidth = 2; ctx.stroke();
        if (fa) { const area = new Path2D(); area.moveTo(0, h); for (let x = 0; x <= end; x += 2) area.lineTo(x, Y(fn(x / w))); area.lineTo(end, h); area.closePath(); const g = ctx.createLinearGradient(0, 0, 0, h); g.addColorStop(0, `rgba(${col},${fa})`); g.addColorStop(1, `rgba(${col},0)`); ctx.fillStyle = g; ctx.fill(area); }
        const ey = Y(fn(end / w)); ctx.fillStyle = `rgba(${col},1)`; ctx.beginPath(); ctx.arc(end - 3, ey, 4, 0, 7); ctx.fill();
      });
    } else if (v === 'mini') {
      const col = this.attr('color', 'teal') === 'blue' ? '37,99,235' : '20,184,166', seed = +this.attr('seed', '1');
      const f = x => 0.3 + 0.12 * Math.sin(x * 14 + seed + t * 1.2) + 0.08 * Math.sin(x * 31 + seed * 2) + 0.4 * Math.exp(-((x - 0.55 - 0.1 * Math.sin(seed)) ** 2) * 160) + 0.35 * x * x;
      ctx.beginPath(); for (let x = 0; x <= w; x += 1.5) { const y = Y(f(x / w)); x ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }
      ctx.strokeStyle = `rgba(${col},.95)`; ctx.lineWidth = 1.6; ctx.stroke();
    } else {
      const f1 = x => 0.32 + 0.36 * x + 0.08 * Math.sin(x * 9 + t * 0.8) + 0.04 * Math.sin(x * 21 - t * 1.3);
      const f2 = x => 0.1 + 0.08 * x + 0.035 * Math.sin(x * 12 + t * 0.6);
      const draw = (f, col, fillA, lw) => {
        ctx.beginPath(); for (let x = 0; x <= w; x += 2) { const y = Y(f(x / w)); x ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }
        const path = new Path2D(); path.moveTo(0, h); for (let x = 0; x <= w; x += 2) path.lineTo(x, Y(f(x / w))); path.lineTo(w, h); path.closePath();
        const g = ctx.createLinearGradient(0, 0, 0, h); g.addColorStop(0, `rgba(${col},${fillA})`); g.addColorStop(1, `rgba(${col},0)`);
        ctx.strokeStyle = `rgba(${col},1)`; ctx.lineWidth = lw; ctx.stroke(); ctx.fillStyle = g; ctx.fill(path);
        const ex = w - 4, ey = Y(f(ex / w)); ctx.fillStyle = `rgba(${col},1)`; ctx.strokeStyle = dark ? '#0A0A0A' : '#fff'; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.arc(ex, ey, 3.6, 0, 7); ctx.fill(); ctx.stroke();
      };
      draw(f1, cyan === '0,210,255' ? '20,200,210' : '20,184,196', 0.28, 1.8); draw(f2, '59,130,246', 0.12, 1.6);
    }
  }
}

customElements.get('ip-globe') || customElements.define('ip-globe', IpGlobe);
customElements.get('ip-flatmap') || customElements.define('ip-flatmap', IpFlatmap);
customElements.get('ip-arcviz') || customElements.define('ip-arcviz', IpArcviz);
customElements.get('ip-spark') || customElements.define('ip-spark', IpSpark);
})();
