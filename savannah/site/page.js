{
const $ = (q, on = document) => on.querySelector(q), $$ = (q, on = document) => [...on.querySelectorAll(q)];
const root = document.documentElement;
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const mix = (a, b, k) => a + (b - a) * k;
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const blend = (a, b, k) => a.map((v, i) => mix(v, b[i], k));
const css = (c) => `rgb(${c.map(Math.round).join(' ')})`;

/* The day. Each hour: the sky, the dunes from far to near, their lit edge, how
   high the dunes stand, and where the sun and moon are, in shares of the window. */
const hours = [
  { t: 0, sky: '#FFEC8E', low: '#FBB04A', far: '#F3A846', near: '#B94A18', rim: '#FFD267', up: 1, sun: [.8, .34], moon: [.84, 1.4] },
  { t: 1, sky: '#FFE3A0', low: '#FFC27A', far: '#F3A846', near: '#B94A18', rim: '#FFD267', up: 0, sun: [.9, -.35], moon: [.84, 1.4] },
  { t: 1.5, sky: '#FFC163', low: '#FA7F45', far: '#E8743A', near: '#8E2E1A', rim: '#FFC15E', up: .8, sun: [.88, .36], moon: [.84, 1.4] },
  { t: 2, sky: '#F0693F', low: '#FFA24D', far: '#C2432E', near: '#5C1A1A', rim: '#FF9A4F', up: .85, sun: [.87, .72], moon: [.84, 1.3] },
  { t: 2.4, sky: '#5B1F1F', low: '#C2432E', far: '#742420', near: '#2B0D10', rim: '#D2603A', up: .8, sun: [.86, 1.25], moon: [.12, 1] },
  { t: 3, sky: '#1D0C0E', low: '#48201A', far: '#4A1D18', near: '#170809', rim: '#7C3C28', up: 0, sun: [.86, 1.5], moon: [.9, .2] },
  { t: 3.5, sky: '#A8402F', low: '#F58A52', far: '#A83D2A', near: '#47130F', rim: '#FFB46A', up: 1, sun: [.5, .8], moon: [.94, -.3] },
  { t: 4, sky: '#FFA27A', low: '#FFDD8C', far: '#F0913F', near: '#6E2410', rim: '#FFE08A', up: 0, sun: [.5, .34], moon: [.94, -.4] },
].map((h) => ({ ...h, ...Object.fromEntries(['sky', 'low', 'far', 'near', 'rim'].map((k) => [k, rgb(h[k])])) }));
const at = (t) => {
  const i = clamp(hours.findIndex((h) => h.t >= t), 1, hours.length - 1), a = hours[i - 1], b = hours[i];
  const k = clamp((t - a.t) / (b.t - a.t)), out = { up: mix(a.up, b.up, k), sun: blend(a.sun, b.sun, k), moon: blend(a.moon, b.moon, k) };
  for (const c of ['sky', 'low', 'far', 'near', 'rim']) out[c] = blend(a[c], b[c], k);
  return out;
};

/* The sun and the moon, in steps as on the icon. */
const disc = (canvas, paint) => {
  const c = canvas.getContext('2d'), n = canvas.width;
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const fill = paint((x + .5) / n * 2 - 1, (y + .5) / n * 2 - 1);
    if (fill) { c.fillStyle = fill; c.fillRect(x, y, 1, 1); }
  }
};
const sun = (x, y) => x * x + y * y < 1 && css(blend(rgb('#F7B94C'), rgb('#E0643A'), clamp((y + .7) / 1.6)));
const moon = (x, y) => x * x + y * y < 1 && (x - .42) ** 2 + (y + .26) ** 2 > .72 && css(blend(rgb('#FFF3CF'), rgb('#F2B872'), (y + 1) / 2));
disc($('#sun'), sun); disc($('#moon'), moon);

const tree = ['....#######.....', '..############..', '################', '.####..##..####.', '....#..##..#....', '.....#.##.#.....', '......####......', '.......##.......', '.......##.......', '.......##.......', '.......##.......'];
const ridge = (x, i) => { const s = i * 2.7 + .6; return Math.sin(x * .0031 + s) * .52 + Math.sin(x * .0069 + s * 2.1) * .31 + Math.sin(x * .0163 + s * 3.7) * .13; };
const dunes = $$('.dune').map((canvas, i) => ({ canvas, i, c: canvas.getContext('2d'), cell: 8 + i * 2 }));
let W = 0, H = 0, parts = [];

const measure = () => {
  W = root.clientWidth; H = innerHeight;
  for (const d of dunes) {
    d.high = Math.max(H * (.37 - d.i * .062), W < 700 && d.i === 3 ? 230 : 0);
    d.canvas.width = Math.ceil(W / d.cell) + 1; d.canvas.height = Math.ceil(d.high / d.cell);
    d.canvas.style.width = d.canvas.width * d.cell + 'px'; d.canvas.style.height = d.canvas.height * d.cell + 'px';
    d.drawn = '';
  }
  const stars = $('#stars'), c = stars.getContext('2d');
  stars.width = Math.ceil(W / 3); stars.height = Math.ceil(H / 3);
  for (let i = 0; i < W * H / 42000; i++) {
    c.fillStyle = `rgb(255 236 200 / ${.25 + (i * 37 % 60) / 80})`;
    c.fillRect(i * 7919 % stars.width, i * 6101 % 997 / 997 * stars.height, 1, 1);
  }
  parts = $$('section').map((el) => ({ t: el.dataset.t, top: el.offsetTop, high: el.offsetHeight }));
};
const drawDune = (d, now) => {
  const color = blend(now.far, now.near, d.i / 3), key = css(color) + css(now.rim);
  if (d.drawn === key) return;
  d.drawn = key;
  const { c, canvas: { width: w, height: h }, i, cell } = d;
  c.clearRect(0, 0, w, h);
  const top = (x) => Math.round(h * (.34 - ridge((x + .5) * cell + i * 420, i) * .26));
  if (i === 1 || i === 2) {
    c.fillStyle = css(blend(color, now.near, .55));
    const x0 = Math.round(w * (i === 1 ? .1 : .7)), y0 = top(x0 + 8) - tree.length + 2;
    tree.forEach((row, y) => [...row].forEach((v, x) => v === '#' && c.fillRect(x0 + x, y0 + y, 1, 1)));
  }
  for (let x = 0; x < w; x++) {
    const y = top(x);
    c.fillStyle = css(color); c.fillRect(x, y, 1, h - y);
    c.fillStyle = css(blend(color, now.rim, .75 - i * .13)); c.fillRect(x, y, 1, 1);
    c.fillStyle = css(blend(color, now.near, .18)); c.fillRect(x, y + Math.round((h - y) * .45), 1, h);
  }
};

/* The hour for a place on the page: a section's own, changing across its edges. */
const hour = (y) => {
  const eye = y + H * .55;
  let i = parts.findIndex((p) => eye < p.top + p.high); if (i < 0) i = parts.length - 1;
  const p = parts[i];
  if (p.t === 'sunset') return mix(1, 3, clamp((y - p.top + H * .3) / (p.high - H * 1.1)));
  const next = parts[i + 1], own = +p.t, end = p.top + p.high;
  if (next && next.t === 'sunset') return own;
  if (own === 4) return mix(3, 4, clamp((eye - p.top) / (H * .7)));
  if (next && +next.t !== own && own < 3) return mix(own, +next.t, clamp((eye - end) / (H * .5) + 1));
  return own;
};

/* Colours picked on the wheel. By day the page wears them. */
const hsl = (h, s, l) => { const f = (n) => { const k = (n + h / 30) % 12; return 255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))); }; return [f(0), f(8), f(4)]; };
const dots = $$('.wheel button').map((el, i) => ({ el, h: [40, 9][i], s: [.92, .97][i] }));
let picks = [rgb('#F7B733'), rgb('#FC5A3C')];

const night = $('#night'), front = dunes[3];
let queued = false;
const draw = () => {
  queued = false;
  const y = scrollY, t = hour(y), now = at(t), day = clamp(1 - Math.abs(t - 1) * 2);
  now.sky = blend(now.sky, blend(picks[0], [255, 255, 255], .62), day);
  now.low = blend(now.low, blend(picks[1], [255, 255, 255], .62), day);
  const style = root.style;
  style.setProperty('--sky', css(now.sky)); style.setProperty('--low', css(now.low));
  $('.bar').classList.toggle('on', y > 20);
  const middle = blend(now.sky, now.low, .3), light = (middle[0] * .3 + middle[1] * .59 + middle[2] * .11) / 255;
  root.classList.toggle('dark', light < .43);
  $('#sun').style.transform = `translate(${now.sun[0] * W}px, ${now.sun[1] * H}px)`;
  const scene = parts.find((p) => p.t === 'sunset'), left = Math.max(0, y - scene.top - scene.high + H);
  $('#moon').style.transform = `translate(${now.moon[0] * W}px, ${now.moon[1] * H - left}px)`;
  $('#stars').style.opacity = clamp((t - 2.2) * 2) * clamp((3.4 - t) * 4);
  const hero = parts[0].high, end = clamp(1 - (root.scrollHeight - H - y) / (H * .45)), gone = t < 1 ? clamp(y / (hero * .62)) : t > 2.9 ? 0 : 1;
  now.up = Math.max(now.up, end);
  for (const d of dunes) {
    const up = now.up * (d === front ? 1 - gone : 1);
    d.canvas.style.transform = `translateY(${(1 - up) * 104}%)`;
    if (up > 0) drawDune(d, now);
  }
  const p = clamp((y - scene.top) / (scene.high - H));
  const fall = clamp((p - .3) / .45) * 1.25 - .14, stairs = ['0% 0%'];
  for (let i = 0; i < 40; i++) { const e = (Math.round((fall + ridge(i * 27, 1) * .11) * 34) / 34 * 100).toFixed(2); stairs.push(`${i * 2.5}% ${e}%`, `${(i + 1) * 2.5}% ${e}%`); }
  night.style.clipPath = `polygon(${stairs.join(',')},100% 0%)`;
};
const ask = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };

const paintDots = () => {
  dots.forEach(({ el, h, s }, i) => {
    const a = h * Math.PI / 180;
    el.style.left = 50 + Math.cos(a) * s * 50 + '%'; el.style.top = 50 + Math.sin(a) * s * 50 + '%';
    el.style.setProperty('--c', css(picks[i]));
    el.setAttribute('aria-valuenow', Math.round(h) % 360);
  });
  root.style.setProperty('--a', css(picks[0])); root.style.setProperty('--b', css(picks[1]));
};
const pick = () => { picks = dots.map((d) => hsl(d.h, d.s, .6)); root.classList.add('picked'); paintDots(); ask(); };
const wheel = $('#wheel');
wheel.addEventListener('pointerdown', (e) => {
  const place = (ev) => {
    const r = wheel.getBoundingClientRect(), x = (ev.clientX - r.left) / r.width * 2 - 1, y = (ev.clientY - r.top) / r.height * 2 - 1;
    return { x, y, h: (Math.atan2(y, x) * 180 / Math.PI + 360) % 360, s: Math.min(1, Math.hypot(x, y)) };
  };
  const p = place(e), near = (d) => Math.hypot(p.x - Math.cos(d.h * Math.PI / 180) * d.s, p.y - Math.sin(d.h * Math.PI / 180) * d.s);
  const dot = near(dots[0]) <= near(dots[1]) ? dots[0] : dots[1];
  const move = (ev) => { const { h, s } = place(ev); Object.assign(dot, { h, s }); pick(); };
  e.preventDefault(); dot.el.focus({ preventScroll: true }); wheel.setPointerCapture(e.pointerId); move(e);
  wheel.addEventListener('pointermove', move);
  const done = () => wheel.removeEventListener('pointermove', move);
  wheel.addEventListener('pointerup', done, { once: true }); wheel.addEventListener('pointercancel', done, { once: true });
});
dots.forEach((d) => d.el.addEventListener('keydown', (e) => {
  const step = { ArrowRight: 5, ArrowUp: 5, ArrowLeft: -5, ArrowDown: -5 }[e.key];
  if (!step) return;
  e.preventDefault(); d.h = (d.h + step + 360) % 360; pick();
}));
paintDots();

/* A link to the build steps unfolds them. */
for (const a of $$('[href="#build"]')) a.addEventListener('click', () => { $('#build').open = true; });

/* Spoof Mode's demo: what the browser really tells this page, and what it would. */
const ua = navigator.userAgent, find = (list) => (list.find(([re]) => re.test(ua)) || [, 'Something else'])[1];
const truth = () => ({
  os: find([[/iPhone|iPad/, 'iOS'], [/Android/, 'Android'], [/Mac/, 'macOS'], [/Win/, 'Windows'], [/Linux/, 'Linux']]),
  browser: find([[/Edg/, 'Edge'], [/Firefox/, 'Firefox'], [/Chrome|CriOS/, 'Chrome'], [/Safari/, 'Safari']]),
  view: document.hidden ? 'No' : 'For now',
});
/* Always something you aren't on. */
const disguise = () => { const { os, browser } = truth(); return { os: os === 'Windows' ? 'macOS' : 'Windows', browser: browser === 'Edge' ? 'Firefox' : 'Edge', view: 'Always' }; };
const mask = $('#mask');
const see = () => {
  const told = mask.getAttribute('aria-checked') === 'true' ? disguise() : truth();
  for (const dd of $$('[data-see]')) {
    const text = told[dd.dataset.see];
    if (dd.textContent === text) continue;
    const first = !dd.textContent, span = document.createElement('span');
    span.textContent = text; dd.replaceChildren(span); dd.classList.toggle('new', !first);
  }
};
mask.onclick = () => { mask.setAttribute('aria-checked', mask.getAttribute('aria-checked') !== 'true'); see(); };
document.addEventListener('visibilitychange', see); see();

/* Copying shows the app's own kind of message. */
let hide;
const toast = (text) => { $('.toast span').textContent = text; $('.toast').classList.add('on'); clearTimeout(hide); hide = setTimeout(() => $('.toast').classList.remove('on'), 2200); };
for (const b of $$('[data-from]')) b.onclick = async () => {
  try { await navigator.clipboard.writeText($('#' + b.dataset.from).textContent); toast('Copied Build Commands'); }
  catch { toast('Couldn’t copy. Select the text instead.'); }
};

/* A published release turns the buttons into downloads. Until then the newest test build is used. */
const api = 'https://api.github.com/repos/imbencetsx/savannardia/';
const load = (path) => fetch(api + path).then((r) => (r.ok ? r.json() : Promise.reject(r.status)));
const releases = async () => {
  const files = (await load('releases?per_page=5')).filter((r) => !r.draft).flatMap((r) => r.assets);
  let ready = 0;
  for (const a of $$('[data-file]')) {
    const file = files.find((f) => f.name === a.dataset.file);
    if (!file) continue;
    a.href = file.browser_download_url; a.textContent = a.dataset.ready || a.textContent; a.removeAttribute('data-run');
    if (a.dataset.ready) ready++;
    if (a.dataset.ready && a.closest('#mac')) for (const el of $$('[data-until]')) el.hidden = true;
  }
  if (ready === 3) return $('[data-tests]').hidden = true;
  const found = (await load('actions/artifacts?per_page=100')).artifacts.find((f) => !f.expired && /^savannardia-[0-9a-f]{40}$/.test(f.name));
  if (found) for (const a of $$('[data-run]')) a.href = `https://github.com/imbencetsx/savannardia/actions/runs/${found.workflow_run.id}`;
};
releases().catch(() => {});

const come = new IntersectionObserver((all) => { for (const e of all) if (e.isIntersecting) { e.target.classList.add('in'); come.unobserve(e.target); } }, { rootMargin: '0px 0px -14% 0px' });
for (const el of $$('h1, h2, .pop')) come.observe(el);
new ResizeObserver(() => { measure(); ask(); }).observe(document.body);
addEventListener('resize', () => { measure(); ask(); });
addEventListener('scroll', ask, { passive: true });
measure(); draw();
}
