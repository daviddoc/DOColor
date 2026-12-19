/* DOColor · pestañas de trabajo */
/* Fila de colores: pulsar el color lo selecciona; pulsar el código lo copia. */
function run(colors, tags, onPick) {
  const cur = hexOf(S.col);
  return el('div', { class: 'run' }, colors.map((c, i) => {
    const hx = hexOf(c), on = onColor(c);
    const sw = el('button', { class: 'sw', style: `background:${hx}`, title: 'Seleccionar ' + hx, 'aria-label': 'Seleccionar ' + hx });
    if (onPick === false) sw.style.pointerEvents = 'none';
    else sw.addEventListener('click', () => (onPick ? onPick(c) : setColor(c)));
    const cd = el('button', { class: 'cd', style: `color:${on}`, title: 'Copiar ' + hx, text: hx });
    cd.addEventListener('click', () => copy(hx, hx));
    const kids = [sw, cd];
    if (tags && tags[i]) kids.push(el('span', { class: 'tg', style: `color:${on}`, text: tags[i] }));
    return el('div', { class: 'cell' + (hx === cur ? ' cur' : ''), style: `color:${on}` }, kids);
  }));
}
const sel = (opts, val, fn) => {
  const s = el('select', {}, opts.map(([v, t]) => el('option', { value: v, text: t })));
  s.value = val; s.addEventListener('change', () => fn(s.value)); return s;
};
const lbl = (t, c) => el('label', {}, [t, c]);
const btn = (t, fn, cls = 'btn sm') => el('button', { class: cls, text: t, onclick: fn });
const addAll = cols => { cols.forEach(c => { if (!S.pal.some(p => hexOf(p) === hexOf(c))) { S.pal.push({ ...c }); S.locks.push(false); } }); renderPalette(); save(); schedulePanel(); toast('Añadido a la paleta'); };

const TABS = [];
TABS.push({ id: 'Armonías', render(p) {
  p.append(el('div', { class: 'opts' }, [lbl('Rueda de color ', sel([['oklch', 'Perceptual (OKLCH)'], ['hsl', 'Clásica (HSL)']], S.hmode, v => { S.hmode = v; save(); renderPanel(); }))]));
  const box = el('div', { class: 'strips' });
  HARMONIES.forEach(([name, offs]) => {
    const cols = harmony(S.col, offs, S.hmode);
    box.append(el('div', { class: 'hrow' }, [
      el('div', { class: 'nm' }, [name, el('small', { text: offs.map(o => o + '°').join('  ') }), btn('Añadir a la paleta', () => addAll(cols))]),
      run(cols)]));
  });
  p.append(box);
} });
TABS.push({ id: 'Escalas', render(p) {
  const sc = lightnessScale(S.col, STEPS.length);
  const sections = [
    ['Escala de 50 a 950', 'Para tokens de interfaz, de claro a oscuro con el mismo matiz', sc, STEPS.map(String)],
    ['Tintes', 'Mezcla con blanco', tints(S.col)], ['Tonos', 'Pierde saturación, mantiene la luminosidad', tones(S.col)],
    ['Sombras', 'Mezcla con negro', shades(S.col)], ['Saturación', 'De gris al máximo croma posible', chromaScale(S.col)],
    ['Matiz', 'Giro de ±30° alrededor del color', hueScale(S.col)]];
  const box = el('div', { class: 'strips' });
  sections.forEach(([n, d, cols, labels]) => box.append(el('div', { class: 'hrow' }, [
    el('div', { class: 'nm' }, [n, el('small', { text: d }), btn('Añadir a la paleta', () => addAll(cols))]), run(cols, labels)])));
  p.append(box);
} });
TABS.push({ id: 'Gradientes', render(p) {
  const base = S.pal.length >= 2 ? S.pal : [S.col, rotate(S.col, 180, S.hmode)];
  const css = () => gradientCss(base, S.grad);
  const prev = el('div', { class: 'prev', style: 'min-height:130px' }), code = el('textarea', { class: 'codebox', readonly: '', style: 'min-height:54px' });
  const cmp = el('div', { class: 'grid2' });
  const upd = () => {
    prev.style.background = css(); code.value = 'background: ' + css() + ';';
    cmp.replaceChildren(...['srgb', 'oklch'].map(sp => el('div', {}, [el('div', { class: 'opts', style: 'margin:0 0 4px', text: sp === 'srgb' ? 'Mezcla clásica en sRGB' : 'Mezcla perceptual en OKLCH' }),
      el('div', { class: 'prev', style: `min-height:44px;padding:0;background:${gradientCss(base, { ...S.grad, type: 'linear', angle: 90, space: sp })}` })])));
  };
  const ang = el('input', { type: 'range', min: 0, max: 360, value: S.grad.angle });
  ang.addEventListener('input', () => { S.grad.angle = +ang.value; upd(); save(); });
  p.append(el('div', { class: 'opts' }, [
    lbl('Tipo ', sel([['linear', 'Lineal'], ['radial', 'Radial'], ['conic', 'Cónico']], S.grad.type, v => { S.grad.type = v; save(); renderPanel(); })),
    lbl('Ángulo ', ang),
    lbl('Interpolar en ', sel([['oklch', 'OKLCH'], ['oklab', 'OKLab'], ['srgb', 'sRGB'], ['hsl', 'HSL'], ['lab', 'Lab']], S.grad.space, v => { S.grad.space = v; save(); renderPanel(); })),
    lbl('Matiz ', sel([['shorter', 'Camino corto'], ['longer', 'Camino largo']], S.grad.hue, v => { S.grad.hue = v; save(); renderPanel(); })),
    el('span', { text: S.pal.length >= 2 ? 'Usa los colores de la paleta, en orden.' : 'Usa el color actual y su complementario; con 2 o más colores en la paleta, usa esos.' })]));
  p.append(el('div', { class: 'hrow', style: 'margin-bottom:12px' }, [el('div', { class: 'nm', text: 'Colores del degradado' }), run(base)]), prev, el('div', { style: 'height:10px' }), code, el('div', { class: 'opts', style: 'margin-top:8px' }, [btn('Copiar CSS', () => copy(code.value, 'CSS'))]), cmp);
  upd();
} });
const roleOpts = () => [['white', 'Blanco'], ['black', 'Negro'], ['cur', 'Color actual'], ['comp', 'Complementario']].concat(S.pal.map((c, i) => ['p' + i, 'Paleta ' + (i + 1) + ' · ' + hexOf(c)]));
const roleCol = v => v === 'white' ? { L: 1, C: 0, H: 0, a: 1 } : v === 'black' ? { L: 0.16, C: 0, H: 0, a: 1 } : v === 'cur' ? S.col : v === 'comp' ? rotate(S.col, 180, S.hmode) : S.pal[+v.slice(1)] || S.col;
TABS.push({ id: 'Accesibilidad', render(p) {
  const fg = S.col, bg = S.bg, ratio = contrast(fg, bg), lc = apca(fg, bg);
  const ok = (v, t) => el('span', { class: 'pass ' + (v ? 'y' : 'n'), text: (v ? 'Cumple ' : 'No cumple ') + t });
  const bgIn = el('input', { type: 'text', value: hexOf(bg), size: 9 });
  bgIn.addEventListener('change', () => { const c = parseColor(bgIn.value); if (c) { S.bg = c; save(); renderPanel(); } else toast('No reconozco ese color'); });
  p.append(el('div', { class: 'opts' }, [lbl('Fondo ', bgIn),
    btn('Blanco', () => { S.bg = roleCol('white'); save(); renderPanel(); }), btn('Negro', () => { S.bg = roleCol('black'); save(); renderPanel(); }),
    btn('Intercambiar', () => { const t = S.bg; S.bg = { ...S.col }; setColor(t); }),
    ...S.pal.slice(0, 6).map(c => el('button', { class: 'btn sm', style: `background:${hexOf(c)};color:${onColor(c)}`, text: hexOf(c), onclick: () => { S.bg = c; save(); renderPanel(); } }))]));
  const sample = el('div', { class: 'prev', style: `background:${hexOf(bg)};color:${hexOf(fg)}` }, [
    el('div', { style: 'font-size:28px;font-weight:700;font-stretch:112%', text: 'Texto grande de ejemplo' }),
    el('p', { style: 'margin-top:8px;max-width:46ch', text: 'Así se lee un párrafo con el color actual sobre este fondo. Comprueba si es cómodo a tamaño normal.' })]);
  const nums = el('div', {}, [
    el('div', { style: 'font-stretch:125%;font-weight:760;font-size:34px', text: ratio.toFixed(2) + ' : 1' }),
    el('div', { class: 'chips', style: 'margin:8px 0' }, [ok(ratio >= 4.5, 'AA texto'), ok(ratio >= 7, 'AAA texto'), ok(ratio >= 3, 'AA texto grande'), ok(ratio >= 3, 'componentes')]),
    el('div', { text: `APCA Lc ${lc.toFixed(1)} · ` + (Math.abs(lc) >= 75 ? 'apto para texto de cuerpo' : Math.abs(lc) >= 60 ? 'apto para texto grande' : Math.abs(lc) >= 45 ? 'solo titulares' : 'insuficiente') }),
    ratio < 4.5 ? el('div', { style: 'margin-top:10px' }, [btn('Ajustar el color para AA', () => setColor(fixContrast(S.col, S.bg, 4.5)), 'btn sm main')]) : ''
  ]);
  p.append(el('div', { class: 'grid2' }, [sample, nums]));
  const cols = S.pal.length ? S.pal : [S.col];
  p.append(el('h3', { style: 'margin-top:18px', text: 'Visión del color' }));
  const sim = el('div', { class: 'strips' });
  [['normal', 'Visión normal'], ['protanopia', 'Protanopía'], ['deuteranopia', 'Deuteranopía'], ['tritanopia', 'Tritanopía'], ['achromatopsia', 'Acromatopsia']].forEach(([k, n]) =>
    sim.append(el('div', { class: 'hrow' }, [el('div', { class: 'nm', text: n }), run(cols.map(c => k === 'normal' ? c : simulate(c, k)), null, false)])));
  p.append(sim);
  if (S.pal.length >= 2) {
    const t = el('table', { class: 'tbl' }, [el('tr', {}, [el('th'), ...S.pal.map(c => el('th', { text: hexOf(c) }))])]);
    S.pal.forEach(a => t.append(el('tr', {}, [el('th', { text: hexOf(a) }), ...S.pal.map(b => { const r = contrast(a, b); return el('td', { style: `background:${hexOf(b)};color:${hexOf(a)}`, text: r.toFixed(1) + (r >= 4.5 ? ' ✓' : '') }); })])));
    p.append(el('h3', { style: 'margin-top:18px', text: 'Contraste entre los colores de la paleta (texto sobre fondo)' }), t);
  }
} });
const ROLES = { bg: 'white', tx: 'black', pr: 'cur', ac: 'comp' };
TABS.push({ id: 'Vista previa', render(p) {
  const r = ROLES, C = k => roleCol(r[k]);
  const pick = (k, t) => lbl(t + ' ', sel(roleOpts(), r[k], v => { r[k] = v; renderPanel(); }));
  p.append(el('div', { class: 'opts' }, [pick('bg', 'Fondo'), pick('tx', 'Texto'), pick('pr', 'Primario'), pick('ac', 'Acento')]));
  const bg = hexOf(C('bg')), tx = hexOf(C('tx')), pr = C('pr'), ac = C('ac');
  const warn = contrast(C('tx'), C('bg')) < 4.5 ? 'El texto no alcanza contraste AA sobre el fondo (' + contrast(C('tx'), C('bg')).toFixed(1) + ':1).' : '';
  const page = el('div', { class: 'prev', style: `background:${bg};color:${tx}` }, [
    el('div', { style: `display:flex;gap:14px;align-items:center;padding-bottom:12px;border-bottom:1px solid ${tx}33` }, [el('b', { text: 'Mi proyecto' }), el('span', { text: 'Inicio' }), el('span', { text: 'Recursos' }), el('span', { text: 'Contacto' })]),
    el('h2', { style: 'font-size:30px;margin:18px 0 6px;font-stretch:112%;font-weight:720', text: 'Formación que se nota en el aula' }),
    el('p', { style: 'max-width:52ch', text: 'Un párrafo de ejemplo para ver cómo se comporta el texto con este esquema. Los enlaces usan el acento, los botones el color primario.' }),
    el('div', { style: 'display:flex;gap:10px;margin:14px 0;align-items:center' }, [
      el('span', { style: `background:${hexOf(pr)};color:${onColor(pr)};padding:8px 14px;border-radius:4px;font-weight:620`, text: 'Inscribirme' }),
      el('span', { style: `border:2px solid ${hexOf(pr)};color:${tx};padding:6px 12px;border-radius:4px`, text: 'Más información' }),
      el('span', { style: `color:${hexOf(ac)};text-decoration:underline`, text: 'Ver calendario' })]),
    el('div', { style: `border-left:4px solid ${hexOf(ac)};padding:8px 12px;background:${hexOf(pr)}1f`, text: 'Aviso: las plazas son limitadas y se asignan por orden de solicitud.' })]);
  p.append(page, warn ? el('p', { style: 'margin-top:8px', text: warn }) : '');
} });
let imgCanvas = null, imgPal = [], imgK = 6;
TABS.push({ id: 'Imagen', render(p) {
  const file = el('input', { type: 'file', accept: 'image/*' });
  const load = f => { if (!f) return; const im = new Image(); im.onload = () => { const s = Math.min(1, 640 / im.width); imgCanvas = document.createElement('canvas'); imgCanvas.width = Math.round(im.width * s); imgCanvas.height = Math.round(im.height * s); imgCanvas.getContext('2d').drawImage(im, 0, 0, imgCanvas.width, imgCanvas.height); imgPal = []; renderPanel(); }; im.src = URL.createObjectURL(f); };
  file.addEventListener('change', () => load(file.files[0]));
  const cam = el('input', { type: 'file', accept: 'image/*', capture: 'environment' });
  cam.addEventListener('change', () => load(cam.files[0]));
  const k = el('input', { type: 'range', min: 3, max: 10, value: imgK }); k.addEventListener('change', () => { imgK = +k.value; imgPal = []; renderPanel(); });
  const drop = el('div', { class: 'drop', text: 'Arrastra una imagen aquí o elígela. También sirve para tomar colores con un clic.' });
  ['dragover', 'drop'].forEach(ev => drop.addEventListener(ev, e => { e.preventDefault(); if (ev === 'drop') load(e.dataTransfer.files[0]); }));
  p.append(el('div', { class: 'opts' }, [file, document.body.classList.contains('mobile') ? lbl('Cámara ', cam) : '', lbl('Colores ', k), el('span', { text: String(imgK) })]));
  if (!imgCanvas) return p.append(drop);
  if (!imgPal.length) imgPal = extractPalette(imgCanvas.getContext('2d').getImageData(0, 0, imgCanvas.width, imgCanvas.height), imgK);
  const cv = el('canvas', { width: imgCanvas.width, height: imgCanvas.height }); cv.getContext('2d').drawImage(imgCanvas, 0, 0);
  cv.addEventListener('click', e => { const r = cv.getBoundingClientRect(); const d = cv.getContext('2d').getImageData(Math.floor((e.clientX - r.left) / r.width * cv.width), Math.floor((e.clientY - r.top) / r.height * cv.height), 1, 1).data; setColor(fromSrgb(d[0] / 255, d[1] / 255, d[2] / 255)); });
  p.append(el('div', { class: 'grid2' }, [el('div', { class: 'imgwrap' }, [cv]), el('div', {}, [
    el('h3', { text: 'Colores dominantes' }), run(imgPal, imgPal.map(c => Math.round(c.share * 100) + '%')),
    el('div', { class: 'opts', style: 'margin-top:10px' }, [btn('Añadir a la paleta', () => addAll(imgPal))])])]));
} });
const EXT = { 'Variables CSS': 'css', 'CSS en OKLCH': 'css', 'Tailwind': 'js', 'SCSS': 'scss', 'JSON': 'json', 'Lista HEX': 'txt', 'Variables de Obsidian': 'css', 'GIMP (.gpl)': 'gpl', 'SVG': 'svg' };
let expFmt = 'Variables CSS';
TABS.push({ id: 'Exportar', render(p) {
  const cols = S.pal.length ? S.pal : [S.col];
  const ta = el('textarea', { class: 'codebox', readonly: '' });
  const upd = () => { ta.value = EXPORTS[expFmt](cols); };
  p.append(el('div', { class: 'opts' }, [lbl('Formato ', sel(Object.keys(EXPORTS).map(k => [k, k]), expFmt, v => { expFmt = v; upd(); })),
    btn('Copiar', () => copy(ta.value, 'Código')), btn('Guardar archivo', () => {
      const a = el('a', { href: URL.createObjectURL(new Blob([ta.value], { type: 'text/plain' })), download: 'paleta.' + EXT[expFmt] }); a.click();
    }), el('span', { text: S.pal.length ? `${cols.length} colores de la paleta` : 'La paleta está vacía: se exporta el color actual.' })]), ta);
  upd();
} });

function renderPanel() {
  const tabs = $('tabs');
  if (!tabs.children.length) TABS.forEach(t => tabs.append(el('button', { role: 'tab', text: t.id, onclick: () => { S.tab = t.id; save(); renderPanel(); } })));
  [...tabs.children].forEach(b => b.setAttribute('aria-selected', b.textContent === S.tab));
  const panel = $('panel'), top = panel.scrollTop, t = TABS.find(x => x.id === S.tab) || TABS[0];
  const next = el('div'); t.render(next);
  panel.replaceChildren(...next.childNodes); panel.scrollTop = top;
}

/* Arranque */
load();
document.body.dataset.view = S.view; document.body.dataset.surround = S.surround;
document.querySelectorAll('.surr button').forEach(b => b.setAttribute('aria-pressed', b.dataset.s === S.surround));
$('vEditor').setAttribute('aria-pressed', S.view === 'editor'); $('vQuick').setAttribute('aria-pressed', S.view === 'quick');
if (location.hash === '#cuentagotas') { S.view = 'quick'; document.body.dataset.view = 'quick'; document.body.classList.add('forced'); }
document.body.dataset.m = S.m || 'color';
document.querySelectorAll('#mnav button').forEach(b => b.setAttribute('aria-pressed', b.dataset.m === document.body.dataset.m));
initControls(); applyMobile(); renderHist(); setColor(S.col);
/* Puente con la app de escritorio (Tauri). Ventanas: main, quick (cuentagotas pequeño) y pickerN (una lupa a pantalla completa por monitor) */
(function () {
  const T = window.__TAURI__;
  if (!T) return;
  let label = 'main';
  try { label = T.window.getCurrentWindow().label; } catch (e) { /* fuera de Tauri */ }
  if (label.startsWith('picker')) {
    document.body.dataset.view = 'picker';
    /* Con varias pantallas hay una ventana por monitor: el puntero que entra en una le da el foco */
    const w = T.window.getCurrentWindow();
    document.documentElement.addEventListener('pointerenter', () => { w.setFocus().catch(() => {}); });
    (async () => {
      let hex = null;
      try {
        const [x, y, cw, ch, n] = await T.core.invoke('picker_info', { label });
        const buf = await T.core.invoke('picker_image', { label });
        const bmp = await createImageBitmap(new Blob([buf], { type: 'image/png' }), x, y, cw, ch);
        hex = await runLoupe(bmp, $('lpHost'), n > 1);
      } catch (e) { /* se cancela */ }
      await T.core.invoke('picker_done', { hex });
    })();
    return;
  }
  T.event.listen('picked', ev => applyPicked(ev.payload, false));
  if (label === 'quick') {
    S.view = 'quick'; document.body.classList.add('forced'); setView('quick');
    T.core.invoke('take_autopick').then(v => v && pickScreen());
    T.event.listen('autopick', () => pickScreen());
  }
})();
