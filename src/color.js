/* DOColor · núcleo de color. Estado interno en OKLCH {L,C,H,a}. */
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
const mod = (x, n) => ((x % n) + n) % n;
const s2l = c => (c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4));
const l2s = c => (c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055);
const mul = (m, v) => [
  m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
  m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
  m[6] * v[0] + m[7] * v[1] + m[8] * v[2]];
const mm = (a, b) => {
  const r = [];
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++)
    r.push(a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j]);
  return r;
};
const M_SRGB_XYZ = [0.4124564, 0.3575761, 0.1804375, 0.2126729, 0.7151522, 0.0721750, 0.0193339, 0.1191920, 0.9503041];
const M_XYZ_SRGB = [3.2404542, -1.5371385, -0.4985314, -0.9692660, 1.8760108, 0.0415560, 0.0556434, -0.2040259, 1.0572252];
const M_XYZ_P3 = [2.4934969119, -0.9313836179, -0.4027107845, -0.8294889696, 1.7626640603, 0.0236246858, 0.0358458302, -0.0761723893, 0.9568845240];
const M_P3_XYZ = [0.4865709486, 0.2656676932, 0.1982172852, 0.2289745641, 0.6917385218, 0.0792869141, 0, 0.0451133819, 1.0439443689];
const M_SRGB_P3 = mm(M_XYZ_P3, M_SRGB_XYZ);
const M_BRADFORD = [1.0479298208, 0.0229467933, -0.0501922295, 0.0296278157, 0.9904344846, -0.0170738250, -0.0092430582, 0.0150551449, 0.7518742900];

/* OKLab ⇄ sRGB lineal */
function oklabToLin(L, a, b) {
  const l = Math.pow(L + 0.3963377774 * a + 0.2158037573 * b, 3);
  const m = Math.pow(L - 0.1055613458 * a - 0.0638541728 * b, 3);
  const s = Math.pow(L - 0.0894841775 * a - 1.2914855480 * b, 3);
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s];
}
function linToOklab(r, g, b) {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s];
}
const lchToLab = (L, C, H) => [L, C * Math.cos(H * Math.PI / 180), C * Math.sin(H * Math.PI / 180)];
const labToLch = (L, a, b) => {
  const C = Math.hypot(a, b);
  return [L, C, C < 1e-5 ? 0 : mod(Math.atan2(b, a) * 180 / Math.PI, 360)];
};
const oklchToLin = (L, C, H) => { const [l, a, b] = lchToLab(L, C, H); return oklabToLin(l, a, b); };
const inGamut = (v, e = 1e-4) => v[0] >= -e && v[0] <= 1 + e && v[1] >= -e && v[1] <= 1 + e && v[2] >= -e && v[2] <= 1 + e;
const linToP3 = v => mul(M_SRGB_P3, v);

/* Chroma máxima visible en sRGB o P3 para L y H */
function maxChroma(L, H, space = 'srgb') {
  if (L <= 0 || L >= 1) return 0;
  const ok = c => { let v = oklchToLin(L, c, H); if (space === 'p3') v = linToP3(v); return inGamut(v, 0); };
  /* Barrido desde el gris hasta la primera salida: así se ignoran las
     "islas" que algunos tonos azules tienen a croma alta y poca luz. */
  let lo = 0, hi = 0.45;
  for (let c = 0.005; c < 0.4501; c += 0.005) { if (ok(c)) lo = c; else { hi = c; break; } }
  for (let i = 0; i < 12; i++) { const mid = (lo + hi) / 2; if (ok(mid)) lo = mid; else hi = mid; }
  return lo;
}
/* Reduce el croma hasta caber en sRGB; devuelve sRGB 0..1 */
function toSrgb(L, C, H) {
  L = clamp(L, 0, 1);
  let v = oklchToLin(L, C, H);
  if (!inGamut(v)) {
    let lo = 0, hi = C;
    for (let i = 0; i < 18; i++) {
      const mid = (lo + hi) / 2;
      if (inGamut(oklchToLin(L, mid, H))) lo = mid; else hi = mid;
    }
    v = oklchToLin(L, lo, H);
  }
  return v.map(x => clamp(l2s(clamp(x, 0, 1)), 0, 1));
}
function fromSrgb(r, g, b) {
  const [L, a, bb] = linToOklab(s2l(r), s2l(g), s2l(b));
  const [l, C, H] = labToLch(L, a, bb);
  return { L: l, C: C < 2e-4 ? 0 : C, H, a: 1 };
}
const to255 = c => Math.round(clamp(c, 0, 1) * 255);
const hex2 = n => n.toString(16).padStart(2, '0');
function toHex(col, withAlpha) {
  const [r, g, b] = toSrgb(col.L, col.C, col.H).map(to255);
  return '#' + hex2(r) + hex2(g) + hex2(b) + (withAlpha && col.a < 1 ? hex2(to255(col.a)) : '');
}
const rgbOf = col => toSrgb(col.L, col.C, col.H).map(to255);

/* Otros modelos a partir de sRGB 0..1 */
function rgbToHsl(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn, l = (mx + mn) / 2;
  let h = 0, s = 0;
  if (d) {
    s = d / (1 - Math.abs(2 * l - 1));
    h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    h = mod(h * 60, 360);
  }
  return [h, s, l];
}
function rgbToHsv(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  const [h] = rgbToHsl(r, g, b);
  return [h, mx ? d / mx : 0, mx];
}
function hslToRgb(h, s, l) {
  const k = n => mod(n + h / 30, 12), a = s * Math.min(l, 1 - l);
  const f = n => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return [f(0), f(8), f(4)];
}
function rgbToXyzD50(r, g, b) {
  return mul(M_BRADFORD, mul(M_SRGB_XYZ, [s2l(r), s2l(g), s2l(b)]));
}
function rgbToLab(r, g, b) {
  const [x, y, z] = rgbToXyzD50(r, g, b);
  const W = [0.96422, 1, 0.82521];
  const f = t => (t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116);
  const fx = f(x / W[0]), fy = f(y / W[1]), fz = f(z / W[2]);
  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)];
}
const fx = (n, d = 2) => { const s = (+n.toFixed(d)).toString(); return s === '-0' ? '0' : s; };

function formats(col) {
  const rgb = toSrgb(col.L, col.C, col.H);
  const [R, G, B] = rgb.map(to255);
  const [h, s, l] = rgbToHsl(...rgb), [hv, sv, v] = rgbToHsv(...rgb);
  const w = Math.min(...rgb), bl = 1 - Math.max(...rgb);
  const k = 1 - Math.max(...rgb);
  const cmyk = k >= 1 ? [0, 0, 0, 1] : rgb.map(c => (1 - c - k) / (1 - k)).concat(k);
  const [lL, la, lb] = rgbToLab(...rgb), [, lc, lh] = labToLch(lL, la, lb);
  const [ol, oa, ob] = linToOklab(...rgb.map(s2l));
  const a = col.a < 1 ? ` / ${fx(col.a * 100, 0)}%` : '';
  const p3 = linToP3(oklchToLin(col.L, col.C, col.H)).map(x => clamp(l2s(clamp(x, 0, 1)), 0, 1));
  return [
    ['HEX', toHex(col, true)],
    ['RGB', `rgb(${R} ${G} ${B}${a})`],
    ['HSL', `hsl(${fx(h, 0)} ${fx(s * 100, 0)}% ${fx(l * 100, 0)}%${a})`],
    ['HSV', `${fx(hv, 0)}°, ${fx(sv * 100, 0)}%, ${fx(v * 100, 0)}%`],
    ['HWB', `hwb(${fx(h, 0)} ${fx(w * 100, 0)}% ${fx(bl * 100, 0)}%${a})`],
    ['CMYK', `${cmyk.map(x => fx(x * 100, 0) + '%').join(', ')}`],
    ['Lab', `lab(${fx(lL, 1)} ${fx(la, 1)} ${fx(lb, 1)}${a})`],
    ['LCH', `lch(${fx(lL, 1)} ${fx(lc, 1)} ${fx(lh, 0)}${a})`],
    ['OKLab', `oklab(${fx(ol * 100, 1)}% ${fx(oa, 3)} ${fx(ob, 3)}${a})`],
    ['OKLCH', `oklch(${fx(col.L * 100, 1)}% ${fx(col.C, 3)} ${fx(col.H, 1)}${a})`],
    ['Display P3', `color(display-p3 ${p3.map(x => fx(x, 3)).join(' ')}${a})`],
    ['Decimal RGB', `${fx(rgb[0], 3)}, ${fx(rgb[1], 3)}, ${fx(rgb[2], 3)}`]];
}
const outOfSrgb = col => !inGamut(oklchToLin(col.L, col.C, col.H), 5e-4);
const cssOf = col => `oklch(${fx(col.L * 100, 2)}% ${fx(col.C, 4)} ${fx(col.H, 2)}${col.a < 1 ? ' / ' + fx(col.a, 3) : ''})`;
const hexOf = col => toHex(col, true);

/* Análisis de texto de color */
let _ctx;
function parseColor(str) {
  str = String(str).trim().toLowerCase();
  if (!str) return null;
  let m;
  const num = (s, pct = 1) => (s.endsWith('%') ? parseFloat(s) / 100 * pct : parseFloat(s));
  if ((m = str.match(/^#?([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/)) && (str[0] === '#' || m[1].length === 6 || m[1].length === 3)) {
    let h = m[1]; if (h.length <= 4) h = h.split('').map(c => c + c).join('');
    const c = fromSrgb(parseInt(h.slice(0, 2), 16) / 255, parseInt(h.slice(2, 4), 16) / 255, parseInt(h.slice(4, 6), 16) / 255);
    c.a = h.length === 8 ? parseInt(h.slice(6), 16) / 255 : 1; return c;
  }
  const al = s => (s == null ? 1 : clamp(num(s, 1), 0, 1));
  if ((m = str.match(/^rgba?\(\s*([\d.]+%?)[\s,]+([\d.]+%?)[\s,]+([\d.]+%?)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/))) {
    const c = fromSrgb(...[1, 2, 3].map(i => clamp(num(m[i], 255) / 255, 0, 1))); c.a = al(m[4]); return c;
  }
  if ((m = str.match(/^([\d.]+)[\s,;]+([\d.]+)[\s,;]+([\d.]+)$/)) && +m[1] <= 255 && +m[2] <= 255 && +m[3] <= 255) {
    return fromSrgb(m[1] / 255, m[2] / 255, m[3] / 255);
  }
  if ((m = str.match(/^hsla?\(\s*([\d.]+)(?:deg)?[\s,]+([\d.]+)%[\s,]+([\d.]+)%(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/))) {
    const c = fromSrgb(...hslToRgb(mod(+m[1], 360), clamp(m[2] / 100, 0, 1), clamp(m[3] / 100, 0, 1))); c.a = al(m[4]); return c;
  }
  if ((m = str.match(/^oklch\(\s*([\d.]+%?)\s+([\d.]+%?)\s+([\d.]+)(?:deg)?(?:\s*\/\s*([\d.]+%?))?\s*\)$/))) {
    return { L: clamp(num(m[1]), 0, 1), C: m[2].endsWith('%') ? parseFloat(m[2]) / 100 * 0.4 : +m[2], H: mod(+m[3], 360), a: al(m[4]) };
  }
  if ((m = str.match(/^oklab\(\s*([\d.]+%?)\s+(-?[\d.]+)\s+(-?[\d.]+)(?:\s*\/\s*([\d.]+%?))?\s*\)$/))) {
    const [L, C, H] = labToLch(clamp(num(m[1]), 0, 1), +m[2], +m[3]); return { L, C, H, a: al(m[4]) };
  }
  if (/^[a-z]+$/.test(str)) {
    _ctx = _ctx || document.createElement('canvas').getContext('2d');
    _ctx.fillStyle = '#010203'; _ctx.fillStyle = str; const a = _ctx.fillStyle;
    _ctx.fillStyle = '#030201'; _ctx.fillStyle = str; const b = _ctx.fillStyle;
    if (a !== b) return null;
    return parseColor(a);
  }
  return null;
}

/* Accesibilidad */
const relLum = col => { const [r, g, b] = toSrgb(col.L, col.C, col.H).map(s2l); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
function contrast(a, b) {
  const x = relLum(a), y = relLum(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
/* APCA-W3 0.0.98G; texto = a, fondo = b */
function apca(txt, bg) {
  const f = c => { const [r, g, b] = toSrgb(c.L, c.C, c.H); return 0.2126729 * Math.pow(r, 2.4) + 0.7151522 * Math.pow(g, 2.4) + 0.0721750 * Math.pow(b, 2.4); };
  let yt = f(txt), yb = f(bg);
  const soft = y => (y > 0.022 ? y : y + Math.pow(0.022 - y, 1.414));
  yt = soft(yt); yb = soft(yb);
  if (Math.abs(yb - yt) < 0.0005) return 0;
  let out;
  if (yb > yt) { out = (Math.pow(yb, 0.56) - Math.pow(yt, 0.57)) * 1.14; out = out < 0.1 ? 0 : out - 0.027; }
  else { out = (Math.pow(yb, 0.65) - Math.pow(yt, 0.62)) * 1.14; out = out > -0.1 ? 0 : out + 0.027; }
  return out * 100;
}
const onColor = col => (contrast(col, { L: 1, C: 0, H: 0, a: 1 }) >= contrast(col, { L: 0, C: 0, H: 0, a: 1 }) ? '#fff' : '#000');
/* Daltonismo (Machado 2009, severidad 1) sobre sRGB lineal */
const CVD = {
  protanopia: [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
  deuteranopia: [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.011820, 0.042940, 0.968881],
  tritanopia: [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.303900]
};
function simulate(col, kind) {
  const rgb = toSrgb(col.L, col.C, col.H).map(s2l);
  let o;
  if (kind === 'achromatopsia') { const y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]; o = [y, y, y]; }
  else o = mul(CVD[kind], rgb);
  const s = o.map(x => clamp(l2s(clamp(x, 0, 1)), 0, 1));
  const c = fromSrgb(...s); c.a = col.a; return c;
}
/* Ajusta L hasta alcanzar un contraste mínimo contra bg */
function fixContrast(fg, bg, min) {
  const dir = relLum(bg) > 0.4 ? -1 : 1;
  const c = { ...fg };
  for (let i = 0; i < 120 && contrast(c, bg) < min; i++) {
    c.L = clamp(c.L + dir * 0.01, 0, 1);
    if (c.L <= 0 || c.L >= 1) break;
  }
  return c;
}
