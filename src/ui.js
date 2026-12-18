/* DOColor · interfaz: estado, campo OKLCH, valores, paleta, cuentagotas */
const $ = id => document.getElementById(id);
const el = (tag, attrs = {}, kids = []) => {
  const e = document.createElement(tag);
  for (const k in attrs) {
    if (k === 'style') e.style.cssText = attrs[k];
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), attrs[k]);
    else if (k === 'text') e.textContent = attrs[k];
    else e.setAttribute(k, attrs[k]);
  }
  (Array.isArray(kids) ? kids : [kids]).forEach(c => c != null && e.append(c));
  return e;
};
const S = {
  col: { L: 0.62, C: 0.17, H: 255, a: 1 }, pal: [], hist: [], locks: [],
  surround: 'oscuro', view: 'editor', m: 'color', tab: 'Armonías', hmode: 'oklch', fmode: 'tri',
  bg: { L: 1, C: 0, H: 0, a: 1 }, grad: { type: 'linear', angle: 90, space: 'oklch', hue: 'shorter' }, gstops: null
};
const KEY = 'docolor.v1';
function save() {
  try { localStorage.setItem(KEY, JSON.stringify({ col: S.col, pal: S.pal, hist: S.hist, locks: S.locks, surround: S.surround, view: S.view, m: S.m, tab: S.tab, hmode: S.hmode, fmode: S.fmode, bg: S.bg, grad: S.grad })); } catch (e) { /* sin almacenamiento */ }
}
function load() {
  try { Object.assign(S, JSON.parse(localStorage.getItem(KEY) || '{}')); } catch (e) { /* ignorar */ }
}
let toastT;
function toast(msg) {
  const t = $('toast'); t.textContent = msg; t.classList.add('on');
  clearTimeout(toastT); toastT = setTimeout(() => t.classList.remove('on'), 1600);
}
async function copy(text, label) {
  const T = window.__TAURI__;
  try {
    if (T && T.clipboardManager) await T.clipboardManager.writeText(text);
    else await navigator.clipboard.writeText(text);
  }
  catch (e) { const t = el('textarea', { style: 'position:fixed;opacity:0' }); t.value = text; document.body.append(t); t.select(); document.execCommand('copy'); t.remove(); }
  toast(label ? `${label} copiado` : 'Copiado');
}
function pushHist(c) {
  const h = hexOf(c);
  S.hist = [{ ...c }].concat(S.hist.filter(x => hexOf(x) !== h)).slice(0, 24);
}

/* ---------- Campo L×C ---------- */
const CMAX = 0.37;
let fieldH = -1, base = null;
function buildField() {
  const cv = $('field'), dpr = window.devicePixelRatio || 1;
  const w = Math.max(60, Math.round(cv.clientWidth * dpr)), h = Math.max(60, Math.round(cv.clientHeight * dpr));
  cv.width = w; cv.height = h;
  const sw = Math.ceil(w / 1.6), sh = Math.ceil(h / 1.6), H = S.col.H, sq = S.fmode === 'sq';
  const small = document.createElement('canvas'); small.width = sw; small.height = sh;
  const sctx = small.getContext('2d'), img = sctx.createImageData(sw, sh);
  for (let y = 0; y < sh; y++) {
    const L = 1 - y / (sh - 1), mc = maxChroma(L, H), dC = sq ? mc / (sw - 1) : CMAX / (sw - 1);
    if (mc <= 0) continue;
    for (let x = 0; x < sw; x++) {
      const C = x * dC, al = clamp((mc - C) / dC + 1, 0, 1);
      if (al <= 0) break;
      const v = oklchToLin(L, Math.min(C, mc), H), i = (y * sw + x) * 4;
      img.data[i] = to255(l2s(clamp(v[0], 0, 1))); img.data[i + 1] = to255(l2s(clamp(v[1], 0, 1))); img.data[i + 2] = to255(l2s(clamp(v[2], 0, 1))); img.data[i + 3] = Math.round(al * 255);
    }
  }
  sctx.putImageData(img, 0, 0);
  base = document.createElement('canvas'); base.width = w; base.height = h;
  const b = base.getContext('2d');
  b.imageSmoothingQuality = 'high'; b.drawImage(small, 0, 0, w, h);
  const cs = getComputedStyle(document.body), mu = cs.getPropertyValue('--mu').trim() || '#999';
  /* frontera P3 (discontinua), solo en la vista de triángulo */
  if (!sq) {
    const pc = document.createElement('canvas'), ps = Math.max(5, Math.round(5 * dpr)); pc.width = pc.height = ps;
    const pt = pc.getContext('2d'); pt.strokeStyle = mu; pt.globalAlpha = 0.7; pt.lineWidth = Math.max(1, dpr * 0.8);
    pt.beginPath(); pt.moveTo(-1, ps + 1); pt.lineTo(ps + 1, -1); pt.moveTo(-1, 1); pt.lineTo(1, -1); pt.moveTo(ps - 1, ps + 1); pt.lineTo(ps + 1, ps - 1); pt.stroke();
    const ys = [], xp = [], xs = [];
    for (let y = 1; y < h - 1; y += 2) { const L = 1 - y / (h - 1); ys.push(y); xp.push(maxChroma(L, H, 'p3') / CMAX * (w - 1)); xs.push(maxChroma(L, H) / CMAX * (w - 1)); }
    b.save(); b.beginPath();
    ys.forEach((y, i) => i ? b.lineTo(xp[i], y) : b.moveTo(xp[i], y));
    for (let i = ys.length - 1; i >= 0; i--) b.lineTo(xs[i], ys[i]);
    b.closePath(); b.fillStyle = b.createPattern(pc, 'repeat'); b.fill(); b.restore();
    b.strokeStyle = mu; b.lineWidth = Math.max(1, dpr); b.setLineDash([4 * dpr, 4 * dpr]); b.beginPath();
    for (let y = 1; y < h - 1; y += 2) {
      const L = 1 - y / (h - 1), x = maxChroma(L, H, 'p3') / CMAX * (w - 1);
      y === 1 ? b.moveTo(x, y) : b.lineTo(x, y);
    }
    b.stroke(); b.setLineDash([]);
  }
  fieldH = H;
}
function drawField() {
  const cv = $('field');
  if (!base || fieldH !== S.col.H || base.width !== Math.round(cv.clientWidth * (window.devicePixelRatio || 1))) buildField();
  const ctx = cv.getContext('2d'), w = cv.width, h = cv.height, dpr = window.devicePixelRatio || 1;
  ctx.clearRect(0, 0, w, h); ctx.drawImage(base, 0, 0);
  const mcs = maxChroma(S.col.L, S.col.H), x = clamp(S.fmode === 'sq' ? (mcs > 0 ? S.col.C / mcs : 0) : S.col.C / CMAX, 0, 1) * (w - 1), y = (1 - S.col.L) * (h - 1);
  ctx.lineWidth = 2 * dpr; ctx.strokeStyle = '#000'; ctx.beginPath(); ctx.arc(x, y, 8 * dpr, 0, 7); ctx.stroke();
  ctx.lineWidth = 2 * dpr; ctx.strokeStyle = '#fff'; ctx.beginPath(); ctx.arc(x, y, 6.5 * dpr, 0, 7); ctx.stroke();
}
function drag(target, fn) {
  target.addEventListener('pointerdown', e => {
    target.setPointerCapture(e.pointerId); fn(e);
    const mv = ev => fn(ev), up = () => { target.removeEventListener('pointermove', mv); target.removeEventListener('pointerup', up); pushHist(S.col); save(); renderHist(); };
    target.addEventListener('pointermove', mv); target.addEventListener('pointerup', up);
  });
}
function initControls() {
  const f = $('field');
  drag(f, e => {
    const r = f.getBoundingClientRect();
    const L = clamp(1 - (e.clientY - r.top) / r.height, 0, 1), fx = clamp((e.clientX - r.left) / r.width, 0, 1);
    const C = S.fmode === 'sq' ? fx * maxChroma(L, S.col.H) : Math.min(fx * CMAX, maxChroma(L, S.col.H, 'p3'));
    setColor({ ...S.col, L, C });
  });
  const setF = m => {
    S.fmode = m; base = null; drawField(); save();
    document.querySelectorAll('.fseg button').forEach(b => b.setAttribute('aria-pressed', b.dataset.f === m));
    $('fKey').style.visibility = m === 'sq' ? 'hidden' : 'visible';
  };
  document.querySelectorAll('.fseg button').forEach(b => b.addEventListener('click', () => setF(b.dataset.f)));
  setF(S.fmode === 'sq' ? 'sq' : 'tri');
  const hu = $('hue');
  drag(hu, e => { const r = hu.getBoundingClientRect(); setColor({ ...S.col, H: clamp((e.clientX - r.left) / r.width, 0, 0.9999) * 360 }); });
  const al = $('alpha');
  drag(al, e => { const r = al.getBoundingClientRect(); setColor({ ...S.col, a: Math.round(clamp((e.clientX - r.left) / r.width, 0, 1) * 100) / 100 }); });
  $('nL').addEventListener('input', e => e.target.value !== '' && setColor({ ...S.col, L: clamp(+e.target.value / 100, 0, 1) }, { keep: 1 }));
  $('nC').addEventListener('input', e => e.target.value !== '' && setColor({ ...S.col, C: clamp(+e.target.value, 0, 0.4) }, { keep: 1 }));
  $('nH').addEventListener('input', e => e.target.value !== '' && setColor({ ...S.col, H: mod(+e.target.value, 360) }, { keep: 1 }));
  const apply = () => { const c = parseColor($('entry').value); if (c) { setColor(c); pushHist(c); renderHist(); $('entry').value = ''; } else toast('No reconozco ese color'); };
  $('entryOk').addEventListener('click', apply);
  $('entry').addEventListener('keydown', e => e.key === 'Enter' && apply());
  $('entry').addEventListener('paste', () => setTimeout(() => { if (parseColor($('entry').value)) apply(); }, 0));
  $('bigHex').addEventListener('click', () => copy(hexOf(S.col), 'HEX'));
  $('qHex').addEventListener('click', () => copy(hexOf(S.col), 'HEX'));
  $('vEditor').addEventListener('click', () => setView('editor'));
  $('vQuick').addEventListener('click', () => setView('quick'));
  $('qEditor').addEventListener('click', () => setView('editor'));
  $('pickTop').addEventListener('click', pickScreen);
  $('qPick').addEventListener('click', pickScreen);
  document.querySelectorAll('.surr button').forEach(b => b.addEventListener('click', () => setSurround(b.dataset.s)));
  $('pAdd').addEventListener('click', () => { addToPalette(S.col); });
  $('pGen').addEventListener('click', generate);
  $('pClear').addEventListener('click', () => { S.pal = []; S.locks = []; renderPalette(); schedulePanel(); save(); });
  $('pCopy').addEventListener('click', () => S.pal.length ? copy(S.pal.map(hexOf).join(', '), 'Paleta') : toast('La paleta está vacía'));
  document.addEventListener('keydown', e => {
    const t = document.activeElement, typing = t && /^(INPUT|TEXTAREA|SELECT|BUTTON)$/.test(t.tagName);
    if (e.code === 'Space' && !typing && S.view === 'editor') { e.preventDefault(); generate(); }
  });
  new ResizeObserver(() => { base = null; drawField(); }).observe(f);
  window.addEventListener('resize', applyMobile);
  document.querySelectorAll('#mnav button').forEach(b => b.addEventListener('click', () => setM(b.dataset.m)));
  $('mImg').addEventListener('click', () => { S.tab = 'Imagen'; setM('herr'); });
  $('mHex').addEventListener('click', () => copy(hexOf(S.col), 'HEX'));
}

/* ---------- Valores ---------- */
function rowsInto(box, list) {
  box.replaceChildren(...list.map(([k, v]) => {
    const b = el('button', { class: 'row' }, [el('span', { class: 'k', text: k }), el('span', { class: 'v', text: v })]);
    b.addEventListener('click', () => { copy(v, k); b.classList.add('ok'); setTimeout(() => b.classList.remove('ok'), 900); });
    return b;
  }));
}
function renderValues() {
  const c = S.col, list = formats(c);
  rowsInto($('rows'), list); rowsInto($('qRows'), list);
  const sub = `${cssOf(c)}${outOfSrgb(c) ? ' · fuera de sRGB, mostrado reducido' : ''}`;
  $('bigHex').textContent = hexOf(c); $('qHex').textContent = hexOf(c); $('mHex').textContent = hexOf(c);
  $('bigSub').textContent = sub; $('qSub').textContent = sub;
  $('gamut').textContent = outOfSrgb(c) ? 'Fuera de sRGB (línea discontinua: límite P3)' : 'Dentro de sRGB';
}
function renderHist() {
  $('hist').replaceChildren(...S.hist.slice(0, 16).map(c => {
    const b = el('button', { style: `background:${hexOf(c)}`, 'aria-label': hexOf(c), title: hexOf(c) });
    b.addEventListener('click', () => setColor(c)); return b;
  }));
}

/* ---------- Paleta ---------- */
function addToPalette(c) {
  if (S.pal.some(p => hexOf(p) === hexOf(c))) return toast('Ya está en la paleta');
  S.pal.push({ ...c }); S.locks.push(false); pushHist(c); renderPalette(); renderHist(); schedulePanel(); save();
}
function renderPalette() {
  const box = $('bands');
  if (!S.pal.length) { box.replaceChildren(el('p', { class: 'empty', text: 'Añade el color actual o genera una paleta con Espacio.' })); return; }
  const cur = hexOf(S.col);
  box.replaceChildren(...S.pal.map((c, i) => {
    const hx = hexOf(c), on = onColor(c);
    const lock = el('button', { 'aria-pressed': !!S.locks[i], text: S.locks[i] ? 'Fijado' : 'Fijar', onclick: e => { e.stopPropagation(); S.locks[i] = !S.locks[i]; renderPalette(); save(); } });
    const del = el('button', { text: 'Quitar', onclick: e => { e.stopPropagation(); S.pal.splice(i, 1); S.locks.splice(i, 1); renderPalette(); schedulePanel(); save(); } });
    const b = el('div', { class: 'band' + (hx === cur ? ' cur' : '') + (S.locks[i] ? ' lock' : ''), tabindex: 0, role: 'button', title: 'Seleccionar ' + hx, style: `background:${hx};color:${on}` },
      [el('button', { class: 'hx', title: 'Copiar ' + hx, text: hx, onclick: e => { e.stopPropagation(); copy(hx, hx); } }), el('span', { class: 'acts' }, [lock, del])]);
    b.addEventListener('click', () => setColor(c));
    b.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target === b) setColor(c); });
    return b;
  }));
}
function generate() {
  const n = Math.max(S.pal.length, 5), fresh = randomPalette(S.col, n);
  const out = [];
  for (let i = 0; i < n; i++) { out.push(S.locks[i] && S.pal[i] ? S.pal[i] : fresh[i]); if (S.locks[i] === undefined) S.locks[i] = false; }
  S.pal = out; renderPalette(); schedulePanel(); save();
}

/* ---------- Render general ---------- */
let panelRaf = 0;
function schedulePanel() { cancelAnimationFrame(panelRaf); panelRaf = requestAnimationFrame(() => typeof renderPanel === 'function' && renderPanel()); }
function setColor(c, o = {}) {
  S.col = { L: clamp(c.L, 0, 1), C: Math.max(0, c.C), H: mod(c.H, 360), a: clamp(c.a == null ? 1 : c.a, 0, 1) };
  render(o); save();
}
function render(o = {}) {
  const c = S.col, hex = toHex(c), r = document.documentElement.style;
  r.setProperty('--ac', hex); r.setProperty('--on', onColor(c));
  if (!o.keep) { $('nL').value = fx(c.L * 100, 1); $('nC').value = fx(c.C, 3); $('nH').value = fx(c.H, 1); }
  drawField(); drawHue(); updateThumbs(); renderValues(); renderPalette();
  schedulePanel();
}
function drawHue() {
  const cv = $('hue').querySelector('canvas'), w = cv.clientWidth || 400;
  cv.width = w; cv.height = 1;
  const ctx = cv.getContext('2d');
  for (let x = 0; x < w; x++) {
    const H = x / w * 360, C = Math.min(Math.max(S.col.C, 0.06), maxChroma(S.col.L, H));
    const [r, g, b] = toSrgb(S.col.L, C, H).map(to255);
    ctx.fillStyle = `rgb(${r} ${g} ${b})`; ctx.fillRect(x, 0, 1, 1);
  }
}
function updateThumbs() {
  $('hue').querySelector('.thumb').style.left = (S.col.H / 360 * 100) + '%';
  $('alpha').querySelector('.thumb').style.left = (S.col.a * 100) + '%';
  $('alpha').querySelector('.tint').style.background = `linear-gradient(to right, transparent, ${toHex({ ...S.col, a: 1 })})`;
}

/* ---------- Vistas y cuentagotas ---------- */
function setView(v) {
  S.view = v; document.body.dataset.view = v;
  $('vEditor').setAttribute('aria-pressed', v === 'editor'); $('vQuick').setAttribute('aria-pressed', v === 'quick');
  base = null; requestAnimationFrame(() => { if (v === 'editor') { drawField(); drawHue(); } }); save();
}
function setSurround(s) {
  S.surround = s; document.body.dataset.surround = s;
  document.querySelectorAll('.surr button').forEach(b => b.setAttribute('aria-pressed', b.dataset.s === s));
  base = null; requestAnimationFrame(drawField); save();
}
function applyMobile() {
  const was = document.body.classList.contains('mobile'), now = window.innerWidth <= 760;
  document.body.classList.toggle('mobile', now);
  if (was !== now) { base = null; requestAnimationFrame(() => { drawField(); drawHue(); }); }
}
function setM(m) {
  S.m = m; document.body.dataset.m = m;
  document.querySelectorAll('#mnav button').forEach(b => b.setAttribute('aria-pressed', b.dataset.m === m));
  base = null; requestAnimationFrame(() => { drawField(); drawHue(); schedulePanel(); }); save();
}
async function pickScreen() {
  const T = window.__TAURI__;
  try {
    let hex;
    if (T) hex = await T.core.invoke('pick_screen');          /* app de escritorio: captura propia + lupa */
    else if (navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia && !document.body.classList.contains('mobile')) {
      hex = await runLoupe(await captureWeb(), $('lpHost'));   /* navegador: pide compartir la pantalla */
      if (!hex) return;
    } else if (document.body.classList.contains('mobile')) { S.tab = 'Imagen'; return setM('herr'); }
    else return toast('Este navegador no permite capturar la pantalla. Usa la pestaña Imagen.');
    applyPicked(hex, true);
  } catch (e) {
    const msg = String((e && e.message) || e);
    if (!/cancel|abort|denied|NotAllowed/i.test(msg)) toast('No se pudo tomar el color: ' + msg);
  }
}
function applyPicked(hex, copyIt) {
  const c = parseColor(hex); if (!c) return;
  setColor(c); pushHist(c); renderHist(); save();
  if (copyIt && document.body.classList.contains('forced')) copy(hexOf(c), 'HEX');
}
