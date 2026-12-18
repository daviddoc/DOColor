/* DOColor · generadores: armonías, escalas, gradientes, extracción de imagen */
const withH = (c, dh) => ({ ...c, H: mod(c.H + dh, 360) });
/* La rueda puede ser perceptual (OKLCH) o clásica (HSL) */
function rotate(c, deg, mode) {
  if (mode === 'oklch') return withH(c, deg);
  const [h, s, l] = rgbToHsl(...toSrgb(c.L, c.C, c.H));
  const o = fromSrgb(...hslToRgb(mod(h + deg, 360), s, l)); o.a = c.a; return o;
}
const HARMONIES = [
  ['Complementario', [0, 180]],
  ['Análogos', [-30, 0, 30]],
  ['Triada', [0, 120, 240]],
  ['Tetrada cuadrada', [0, 90, 180, 270]],
  ['Tetrada rectangular', [0, 60, 180, 240]],
  ['Complementario dividido', [0, 150, 210]],
  ['Doble complementario', [0, 30, 180, 210]],
  ['Pentada', [0, 72, 144, 216, 288]]
];
const harmony = (c, offs, mode) => offs.map(d => (d === 0 ? { ...c } : rotate(c, d, mode)));

/* Variaciones de un solo color en OKLCH */
const lerp = (a, b, t) => a + (b - a) * t;
function lightnessScale(c, n = 11) {
  /* de claro a oscuro; el croma sigue la forma natural de la gamut */
  return Array.from({ length: n }, (_, i) => {
    const t = i / (n - 1), L = lerp(0.97, 0.18, t);
    const cap = maxChroma(L, c.H);
    return { L, C: Math.min(cap * 0.96, Math.max(c.C, 0.02) * (0.35 + 0.9 * Math.sin(Math.PI * Math.min(1, t * 0.9 + 0.05)))), H: c.H, a: 1 };
  });
}
const chromaScale = (c, n = 9) => Array.from({ length: n }, (_, i) => ({ ...c, C: Math.min(maxChroma(c.L, c.H), 0.4 * i / (n - 1)) }));
const hueScale = (c, n = 9, span = 60) => Array.from({ length: n }, (_, i) => withH(c, -span / 2 + span * i / (n - 1)));
const tints = (c, n = 7) => Array.from({ length: n }, (_, i) => ({ ...c, L: lerp(c.L, 1, i / (n - 1)), C: lerp(c.C, 0, (i / (n - 1)) * 0.7) }));
const shades = (c, n = 7) => Array.from({ length: n }, (_, i) => ({ ...c, L: lerp(c.L, 0, i / (n - 1)), C: lerp(c.C, 0, (i / (n - 1)) * 0.5) }));
const tones = (c, n = 7) => Array.from({ length: n }, (_, i) => ({ ...c, C: lerp(c.C, 0, i / (n - 1)) }));
const STEPS = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];

/* Mezcla en OKLab */
function mixOk(a, b, t) {
  const A = lchToLab(a.L, a.C, a.H), B = lchToLab(b.L, b.C, b.H);
  const [L, C, H] = labToLch(lerp(A[0], B[0], t), lerp(A[1], B[1], t), lerp(A[2], B[2], t));
  return { L, C, H, a: lerp(a.a, b.a, t) };
}

/* Gradientes: texto CSS y muestreo propio */
function gradientCss(stops, o) {
  const list = stops.map(s => hexOf(s)).join(', ');
  const sp = o.space === 'srgb' ? '' : `in ${o.space}${o.space === 'oklch' || o.space === 'hsl' ? ' ' + o.hue + ' hue' : ''}`;
  if (o.type === 'radial') return `radial-gradient(circle ${sp}, ${list})`.replace('circle  ', 'circle ').replace('circle ,', 'circle,');
  if (o.type === 'conic') return `conic-gradient(from ${o.angle}deg${sp ? ' ' + sp : ''}, ${list})`;
  return `linear-gradient(${o.angle}deg${sp ? ' ' + sp : ''}, ${list})`;
}

/* Extracción de paleta de una imagen: k-means en OKLab */
function extractPalette(imgData, k = 6) {
  const px = [], d = imgData.data;
  const step = Math.max(1, Math.floor(d.length / 4 / 6000));
  for (let i = 0; i < d.length; i += 4 * step) {
    if (d[i + 3] < 200) continue;
    const [L, a, b] = linToOklab(s2l(d[i] / 255), s2l(d[i + 1] / 255), s2l(d[i + 2] / 255));
    px.push([L, a, b]);
  }
  if (!px.length) return [];
  /* semillas: k-means++ determinista */
  const cent = [px[0].slice()];
  while (cent.length < k) {
    let best = -1, bd = -1;
    for (let i = 0; i < px.length; i += 3) {
      const dist = Math.min(...cent.map(c => (c[0] - px[i][0]) ** 2 + (c[1] - px[i][1]) ** 2 + (c[2] - px[i][2]) ** 2));
      if (dist > bd) { bd = dist; best = i; }
    }
    cent.push(px[best].slice());
  }
  const cnt = new Array(k).fill(0);
  for (let it = 0; it < 12; it++) {
    const sum = cent.map(() => [0, 0, 0]); cnt.fill(0);
    for (const p of px) {
      let bi = 0, bd = Infinity;
      for (let j = 0; j < k; j++) {
        const dd = (cent[j][0] - p[0]) ** 2 + (cent[j][1] - p[1]) ** 2 + (cent[j][2] - p[2]) ** 2;
        if (dd < bd) { bd = dd; bi = j; }
      }
      sum[bi][0] += p[0]; sum[bi][1] += p[1]; sum[bi][2] += p[2]; cnt[bi]++;
    }
    for (let j = 0; j < k; j++) if (cnt[j]) cent[j] = sum[j].map(x => x / cnt[j]);
  }
  return cent.map((c, j) => ({ c, n: cnt[j] })).filter(o => o.n).sort((a, b) => b.n - a.n)
    .map(o => { const [L, C, H] = labToLch(...o.c); return { L, C, H, a: 1, share: o.n / px.length }; });
}

/* Generador de paletas aleatorias (usa bloqueos desde la interfaz) */
function randomPalette(base, n) {
  const [, offs] = HARMONIES[Math.floor(Math.random() * HARMONIES.length)];
  const h0 = base ? base.H : Math.random() * 360;
  const out = [];
  for (let i = 0; i < n; i++) {
    const dh = offs[i % offs.length] + (Math.random() - 0.5) * 24;
    const L = 0.35 + Math.random() * 0.55, H = mod(h0 + dh, 360);
    out.push({ L, C: Math.min(maxChroma(L, H) * (0.35 + Math.random() * 0.6), 0.28), H, a: 1 });
  }
  return out.sort((a, b) => a.L - b.L);
}

/* Exportaciones */
const slug = i => 'color-' + (i + 1);
const EXPORTS = {
  'Variables CSS': p => ':root {\n' + p.map((c, i) => `  --${slug(i)}: ${hexOf(c)};`).join('\n') + '\n}',
  'CSS en OKLCH': p => ':root {\n' + p.map((c, i) => `  --${slug(i)}: ${cssOf(c)};`).join('\n') + '\n}',
  'Tailwind': p => 'colors: {\n' + p.map((c, i) => `  '${slug(i)}': '${hexOf(c)}',`).join('\n') + '\n}',
  'SCSS': p => p.map((c, i) => `$${slug(i)}: ${hexOf(c)};`).join('\n'),
  'JSON': p => JSON.stringify(p.map((c, i) => ({ nombre: slug(i), hex: hexOf(c), oklch: cssOf(c) })), null, 2),
  'Lista HEX': p => p.map(c => hexOf(c)).join('\n'),
  'Variables de Obsidian': p => 'body {\n' + p.map((c, i) => `  --doc-${slug(i)}: ${hexOf(c)};`).join('\n') + '\n}',
  'GIMP (.gpl)': p => 'GIMP Palette\nName: DOColor\nColumns: ' + Math.min(p.length, 8) + '\n#\n' +
    p.map((c, i) => { const [r, g, b] = rgbOf(c); return `${String(r).padStart(3)} ${String(g).padStart(3)} ${String(b).padStart(3)}\t${slug(i)}`; }).join('\n'),
  'SVG': p => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${p.length * 100} 100">\n` +
    p.map((c, i) => `  <rect x="${i * 100}" width="100" height="100" fill="${hexOf(c)}"/>`).join('\n') + '\n</svg>'
};
