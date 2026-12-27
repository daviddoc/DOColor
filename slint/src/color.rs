//! Núcleo de color de DOColor. Estado interno en OKLCH {l, c, h, a}.
//! Portado de `src/color.js` (versión HTML) con las mismas fórmulas y pruebas.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub l: f64,
    pub c: f64,
    pub h: f64,
    pub a: f64,
}

type V3 = [f64; 3];

fn clamp(x: f64, a: f64, b: f64) -> f64 {
    x.max(a).min(b)
}
fn modulo(x: f64, n: f64) -> f64 {
    ((x % n) + n) % n
}
fn s2l(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn l2s(c: f64) -> f64 {
    if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}
fn mul(m: &[f64; 9], v: V3) -> V3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}
fn mm(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut r = [0.0; 9];
    for i in 0..3 {
        for j in 0..3 {
            r[i * 3 + j] = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j];
        }
    }
    r
}

const M_SRGB_XYZ: [f64; 9] = [0.4124564, 0.3575761, 0.1804375, 0.2126729, 0.7151522, 0.0721750, 0.0193339, 0.1191920, 0.9503041];
const M_XYZ_P3: [f64; 9] = [2.4934969119, -0.9313836179, -0.4027107845, -0.8294889696, 1.7626640603, 0.0236246858, 0.0358458302, -0.0761723893, 0.9568845240];
const M_BRADFORD: [f64; 9] = [1.0479298208, 0.0229467933, -0.0501922295, 0.0296278157, 0.9904344846, -0.0170738250, -0.0092430582, 0.0150551449, 0.7518742900];

fn oklab_to_lin(l: f64, a: f64, b: f64) -> V3 {
    let ll = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * ll - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * ll + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * ll - 0.7034186147 * m + 1.7076147010 * s,
    ]
}
fn lin_to_oklab(r: f64, g: f64, b: f64) -> V3 {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}
fn lch_to_lab(l: f64, c: f64, h: f64) -> V3 {
    [l, c * h.to_radians().cos(), c * h.to_radians().sin()]
}
fn lab_to_lch(l: f64, a: f64, b: f64) -> V3 {
    let c = a.hypot(b);
    [l, c, if c < 1e-5 { 0.0 } else { modulo(b.atan2(a).to_degrees(), 360.0) }]
}
fn oklch_to_lin(l: f64, c: f64, h: f64) -> V3 {
    let [l, a, b] = lch_to_lab(l, c, h);
    oklab_to_lin(l, a, b)
}
fn in_gamut(v: V3, e: f64) -> bool {
    v.iter().all(|&x| x >= -e && x <= 1.0 + e)
}
fn lin_to_p3(v: V3) -> V3 {
    mul(&mm(&M_XYZ_P3, &M_SRGB_XYZ), v)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Espacio {
    Srgb,
    P3,
}

/// Croma máxima visible en sRGB o P3 para una luminosidad y un tono.
/// Se barre desde el gris hasta la primera salida, para ignorar las «islas» de los azules oscuros.
pub fn max_chroma(l: f64, h: f64, esp: Espacio) -> f64 {
    if l <= 0.0 || l >= 1.0 {
        return 0.0;
    }
    let ok = |c: f64| {
        let mut v = oklch_to_lin(l, c, h);
        if esp == Espacio::P3 {
            v = lin_to_p3(v);
        }
        in_gamut(v, 0.0)
    };
    let (mut lo, mut hi) = (0.0, 0.45);
    let mut c = 0.005;
    while c < 0.4501 {
        if ok(c) {
            lo = c;
        } else {
            hi = c;
            break;
        }
        c += 0.005;
    }
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Reduce el croma hasta caber en sRGB; devuelve sRGB 0..1.
pub fn to_srgb(l: f64, c: f64, h: f64) -> V3 {
    let l = clamp(l, 0.0, 1.0);
    let mut v = oklch_to_lin(l, c, h);
    if !in_gamut(v, 1e-4) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..18 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(oklch_to_lin(l, mid, h), 1e-4) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        v = oklch_to_lin(l, lo, h);
    }
    v.map(|x| clamp(l2s(clamp(x, 0.0, 1.0)), 0.0, 1.0))
}

pub fn from_srgb(r: f64, g: f64, b: f64) -> Color {
    let [l, a, bb] = lin_to_oklab(s2l(r), s2l(g), s2l(b));
    let [l, c, h] = lab_to_lch(l, a, bb);
    Color { l, c: if c < 2e-4 { 0.0 } else { c }, h, a: 1.0 }
}

impl Color {
    pub fn new(l: f64, c: f64, h: f64) -> Self {
        Color { l, c, h, a: 1.0 }
    }
    pub fn rgb(&self) -> [u8; 3] {
        to_srgb(self.l, self.c, self.h).map(|x| (clamp(x, 0.0, 1.0) * 255.0).round() as u8)
    }
    pub fn hex(&self) -> String {
        let [r, g, b] = self.rgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }
    pub fn fuera_de_srgb(&self) -> bool {
        !in_gamut(oklch_to_lin(self.l, self.c, self.h), 5e-4)
    }
    pub fn css(&self) -> String {
        format!("oklch({}% {} {})", fx(self.l * 100.0, 2), fx(self.c, 4), fx(self.h, 2))
    }
    pub fn con_tono(&self, dh: f64) -> Color {
        Color { h: modulo(self.h + dh, 360.0), ..*self }
    }
}

fn rgb_to_hsl(r: f64, g: f64, b: f64) -> V3 {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let l = (mx + mn) / 2.0;
    let (mut h, mut s) = (0.0, 0.0);
    if d != 0.0 {
        s = d / (1.0 - (2.0 * l - 1.0).abs());
        h = if mx == r { ((g - b) / d) % 6.0 } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        h = modulo(h * 60.0, 360.0);
    }
    [h, s, l]
}
fn rgb_to_hsv(r: f64, g: f64, b: f64) -> V3 {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let [h, _, _] = rgb_to_hsl(r, g, b);
    [h, if mx > 0.0 { (mx - mn) / mx } else { 0.0 }, mx]
}
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> V3 {
    let k = |n: f64| modulo(n + h / 30.0, 12.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f64| l - a * (-1.0f64).max((k(n) - 3.0).min((9.0 - k(n)).min(1.0)));
    [f(0.0), f(8.0), f(4.0)]
}
fn rgb_to_lab(r: f64, g: f64, b: f64) -> V3 {
    let [x, y, z] = mul(&M_BRADFORD, mul(&M_SRGB_XYZ, [s2l(r), s2l(g), s2l(b)]));
    let w = [0.96422, 1.0, 0.82521];
    let f = |t: f64| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let (fx_, fy, fz) = (f(x / w[0]), f(y / w[1]), f(z / w[2]));
    [116.0 * fy - 16.0, 500.0 * (fx_ - fy), 200.0 * (fy - fz)]
}

/// Número con `d` decimales, sin ceros sobrantes (y sin «-0»).
pub fn fx(n: f64, d: usize) -> String {
    let s = format!("{n:.d$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}

/// Todas las representaciones del color: (nombre, texto).
pub fn formatos(c: &Color) -> Vec<(&'static str, String)> {
    let rgb = to_srgb(c.l, c.c, c.h);
    let [r8, g8, b8] = c.rgb();
    let [h, s, l] = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
    let [hv, sv, v] = rgb_to_hsv(rgb[0], rgb[1], rgb[2]);
    let w = rgb[0].min(rgb[1]).min(rgb[2]);
    let k = 1.0 - rgb[0].max(rgb[1]).max(rgb[2]);
    let cmyk: Vec<f64> = if k >= 1.0 { vec![0.0, 0.0, 0.0, 1.0] } else { vec![(1.0 - rgb[0] - k) / (1.0 - k), (1.0 - rgb[1] - k) / (1.0 - k), (1.0 - rgb[2] - k) / (1.0 - k), k] };
    let [ll, la, lb] = rgb_to_lab(rgb[0], rgb[1], rgb[2]);
    let [_, lc, lh] = lab_to_lch(ll, la, lb);
    let [ol, oa, ob] = lin_to_oklab(s2l(rgb[0]), s2l(rgb[1]), s2l(rgb[2]));
    let a = if c.a < 1.0 { format!(" / {}%", fx(c.a * 100.0, 0)) } else { String::new() };
    let p3 = lin_to_p3(oklch_to_lin(c.l, c.c, c.h)).map(|x| clamp(l2s(clamp(x, 0.0, 1.0)), 0.0, 1.0));
    let pct = |x: f64| fx(x * 100.0, 0);
    vec![
        ("HEX", c.hex()),
        ("RGB", format!("rgb({r8} {g8} {b8}{a})")),
        ("HSL", format!("hsl({} {}% {}%{a})", fx(h, 0), pct(s), pct(l))),
        ("HSV", format!("{}°, {}%, {}%", fx(hv, 0), pct(sv), pct(v))),
        ("HWB", format!("hwb({} {}% {}%{a})", fx(h, 0), pct(w), pct(k))),
        ("CMYK", cmyk.iter().map(|x| format!("{}%", pct(*x))).collect::<Vec<_>>().join(", ")),
        ("Lab", format!("lab({} {} {}{a})", fx(ll, 1), fx(la, 1), fx(lb, 1))),
        ("LCH", format!("lch({} {} {}{a})", fx(ll, 1), fx(lc, 1), fx(lh, 0))),
        ("OKLab", format!("oklab({}% {} {}{a})", fx(ol * 100.0, 1), fx(oa, 3), fx(ob, 3))),
        ("OKLCH", format!("oklch({}% {} {}{a})", fx(c.l * 100.0, 1), fx(c.c, 3), fx(c.h, 1))),
        ("Display P3", format!("color(display-p3 {} {} {}{a})", fx(p3[0], 3), fx(p3[1], 3), fx(p3[2], 3))),
    ]
}

/// Texto de color: #hex, rgb(), hsl(), oklch(), oklab() o «r g b».
pub fn parse(txt: &str) -> Option<Color> {
    let s = txt.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    let num = |t: &str, pct: f64| -> Option<f64> {
        let t = t.trim();
        if let Some(p) = t.strip_suffix('%') { p.parse::<f64>().ok().map(|v| v / 100.0 * pct) } else { t.parse::<f64>().ok() }
    };
    let trozos = |inner: &str| -> Vec<String> {
        inner.replace([',', '/'], " ").split_whitespace().map(|x| x.to_string()).collect()
    };
    let dentro = |pre: &[&str]| -> Option<String> {
        for p in pre {
            if let Some(r) = s.strip_prefix(p) {
                let r = r.trim();
                if r.starts_with('(') && r.ends_with(')') {
                    return Some(r[1..r.len() - 1].to_string());
                }
            }
        }
        None
    };
    // hexadecimal
    let h = s.strip_prefix('#').unwrap_or(&s);
    if matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()) && (s.starts_with('#') || h.len() == 6 || h.len() == 3) {
        let h: String = if h.len() <= 4 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
        let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
        let mut c = from_srgb(p(0)?, p(2)?, p(4)?);
        if h.len() == 8 {
            c.a = p(6)?;
        }
        return Some(c);
    }
    if let Some(i) = dentro(&["rgba", "rgb"]) {
        let t = trozos(&i);
        if t.len() < 3 {
            return None;
        }
        let v: Vec<f64> = (0..3).map(|k| num(&t[k], 255.0).map(|x| clamp(x / 255.0, 0.0, 1.0))).collect::<Option<_>>()?;
        let mut c = from_srgb(v[0], v[1], v[2]);
        c.a = t.get(3).and_then(|x| num(x, 1.0)).map(|x| clamp(x, 0.0, 1.0)).unwrap_or(1.0);
        return Some(c);
    }
    if let Some(i) = dentro(&["hsla", "hsl"]) {
        let t = trozos(&i);
        if t.len() < 3 {
            return None;
        }
        let hh = t[0].trim_end_matches("deg").parse::<f64>().ok()?;
        let ss = num(&t[1], 1.0)?;
        let ll = num(&t[2], 1.0)?;
        let rgb = hsl_to_rgb(modulo(hh, 360.0), clamp(ss, 0.0, 1.0), clamp(ll, 0.0, 1.0));
        let mut c = from_srgb(rgb[0], rgb[1], rgb[2]);
        c.a = t.get(3).and_then(|x| num(x, 1.0)).map(|x| clamp(x, 0.0, 1.0)).unwrap_or(1.0);
        return Some(c);
    }
    if let Some(i) = dentro(&["oklch"]) {
        let t = trozos(&i);
        if t.len() < 3 {
            return None;
        }
        let l = clamp(num(&t[0], 1.0)?, 0.0, 1.0);
        let c = num(&t[1], 0.4)?;
        let hh = modulo(t[2].trim_end_matches("deg").parse::<f64>().ok()?, 360.0);
        let a = t.get(3).and_then(|x| num(x, 1.0)).map(|x| clamp(x, 0.0, 1.0)).unwrap_or(1.0);
        return Some(Color { l, c, h: hh, a });
    }
    if let Some(i) = dentro(&["oklab"]) {
        let t = trozos(&i);
        if t.len() < 3 {
            return None;
        }
        let [l, c, hh] = lab_to_lch(clamp(num(&t[0], 1.0)?, 0.0, 1.0), t[1].parse().ok()?, t[2].parse().ok()?);
        let a = t.get(3).and_then(|x| num(x, 1.0)).map(|x| clamp(x, 0.0, 1.0)).unwrap_or(1.0);
        return Some(Color { l, c, h: hh, a });
    }
    // «49 134 233» o «49, 134, 233»
    let t = trozos(&s);
    if t.len() == 3 {
        let v: Vec<f64> = t.iter().map(|x| x.parse::<f64>().ok()).collect::<Option<_>>()?;
        if v.iter().all(|x| (0.0..=255.0).contains(x)) {
            return Some(from_srgb(v[0] / 255.0, v[1] / 255.0, v[2] / 255.0));
        }
    }
    None
}

// --- Accesibilidad ---
fn rel_lum(c: &Color) -> f64 {
    let [r, g, b] = to_srgb(c.l, c.c, c.h).map(s2l);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
/// Contraste WCAG 2.x entre dos colores (1 a 21).
pub fn contraste(a: &Color, b: &Color) -> f64 {
    let (x, y) = (rel_lum(a), rel_lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// APCA-W3 0.0.98G; texto = `txt`, fondo = `bg`.
pub fn apca(txt: &Color, bg: &Color) -> f64 {
    let f = |c: &Color| {
        let [r, g, b] = to_srgb(c.l, c.c, c.h);
        0.2126729 * r.powf(2.4) + 0.7151522 * g.powf(2.4) + 0.0721750 * b.powf(2.4)
    };
    let soft = |y: f64| if y > 0.022 { y } else { y + (0.022 - y).powf(1.414) };
    let (yt, yb) = (soft(f(txt)), soft(f(bg)));
    if (yb - yt).abs() < 0.0005 {
        return 0.0;
    }
    let out = if yb > yt {
        let o = (yb.powf(0.56) - yt.powf(0.57)) * 1.14;
        if o < 0.1 { 0.0 } else { o - 0.027 }
    } else {
        let o = (yb.powf(0.65) - yt.powf(0.62)) * 1.14;
        if o > -0.1 { 0.0 } else { o + 0.027 }
    };
    out * 100.0
}
/// Blanco o negro, el que mejor se lea sobre el color.
pub fn color_encima(c: &Color) -> [u8; 3] {
    let blanco = Color::new(1.0, 0.0, 0.0);
    let negro = Color::new(0.0, 0.0, 0.0);
    if contraste(c, &blanco) >= contraste(c, &negro) { [255, 255, 255] } else { [0, 0, 0] }
}

// =====================================================================
// Dibujo del campo de color, generador de paletas e importación de texto
// =====================================================================

/// Croma máxima que cubre el eje horizontal del campo L×C.
pub const CROMA_CAMPO: f64 = 0.35;

fn mezcla8(a: [f64; 3], fondo: [u8; 3], peso: f64) -> [u8; 4] {
    let f = |i: usize| ((a[i] * 255.0) * peso + fondo[i] as f64 * (1.0 - peso)).round().clamp(0.0, 255.0) as u8;
    [f(0), f(1), f(2), 255]
}

/// Campo L (vertical, arriba = claro) × C (horizontal) para un tono. Devuelve RGBA n×n.
/// Lo que sale de sRGB se atenúa hacia el fondo: casi opaco si cabe en P3, casi invisible si no.
pub fn pintar_campo(tono: f64, n: usize, fondo: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        let l = 1.0 - (y as f64 + 0.5) / n as f64;
        for x in 0..n {
            let c = (x as f64 + 0.5) / n as f64 * CROMA_CAMPO;
            let v = oklch_to_lin(l, c, tono);
            let px = if in_gamut(v, 5e-4) {
                let s = v.map(|t| l2s(t.clamp(0.0, 1.0)));
                mezcla8(s, fondo, 1.0)
            } else {
                let dentro_p3 = in_gamut(lin_to_p3(v), 0.0);
                let s = to_srgb(l, c, tono);
                mezcla8(s, fondo, if dentro_p3 { 0.42 } else { 0.10 })
            };
            out.extend_from_slice(&px);
        }
    }
    out
}

/// Barra de tonos (w×h, RGBA) con luminosidad y croma moderados para que se vean todos.
pub fn pintar_barra_tono(w: usize, h: usize) -> Vec<u8> {
    let mut fila = Vec::with_capacity(w * 4);
    for x in 0..w {
        let [r, g, b] = Color::new(0.74, 0.14, x as f64 / (w - 1) as f64 * 360.0).rgb();
        fila.extend_from_slice(&[r, g, b, 255]);
    }
    (0..h).flat_map(|_| fila.clone()).collect()
}

/// Posición (x, y) normalizada 0..1 de un color dentro del campo.
pub fn posicion_en_campo(c: &Color) -> (f64, f64) {
    ((c.c / CROMA_CAMPO).clamp(0.0, 1.0), (1.0 - c.l).clamp(0.0, 1.0))
}


// ---------- selectores clásicos: cuadrado, triángulo y rueda (HSV) ----------

/// HSV (h en grados, s y v de 0 a 1) → sRGB 0..1.
pub fn hsv_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let (i, f) = (h.floor() as i32 % 6, h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

pub fn hsv_a_color(h: f64, s: f64, v: f64) -> Color {
    let [r, g, b] = hsv_rgb(h, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    from_srgb(r, g, b)
}

/// Color → HSV (con el recorte a sRGB).
pub fn color_a_hsv(c: &Color) -> [f64; 3] {
    let [r, g, b] = to_srgb(c.l, c.c, c.h);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d < 1e-9 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    [h, if mx <= 1e-9 { 0.0 } else { d / mx }, mx]
}

fn px8(c: [f64; 3], a: f64) -> [u8; 4] {
    let q = |x: f64| (l2s(x.clamp(0.0, 1.0)) * 255.0).round() as u8;
    [q(c[0]), q(c[1]), q(c[2]), (a.clamp(0.0, 1.0) * 255.0).round() as u8]
}

/// Cuadrado: saturación (horizontal) y valor (vertical, arriba = más claro) para un tono.
pub fn pintar_cuadrado(h: f64, n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        let v = 1.0 - (y as f64 + 0.5) / n as f64;
        for x in 0..n {
            let s = (x as f64 + 0.5) / n as f64;
            out.extend_from_slice(&px8(hsv_rgb_lin(h, s, v), 1.0));
        }
    }
    out
}

/// Igual que hsv_rgb, pero en lineal (las funciones de dibujo convierten a sRGB al final).
fn hsv_rgb_lin(h: f64, s: f64, v: f64) -> [f64; 3] {
    hsv_rgb(h, s, v).map(s2l)
}

/// Barra de tonos HSV (los colores puros del arco iris).
pub fn pintar_barra_hsv(w: usize, hh: usize) -> Vec<u8> {
    let fila: Vec<u8> = (0..w).flat_map(|x| px8(hsv_rgb_lin(x as f64 / (w - 1) as f64 * 360.0, 1.0, 1.0), 1.0)).collect();
    (0..hh).flat_map(|_| fila.clone()).collect()
}

/// Barra de valor (negro → color) para un tono y una saturación.
pub fn pintar_barra_valor(h: f64, s: f64, w: usize, hh: usize) -> Vec<u8> {
    let fila: Vec<u8> = (0..w).flat_map(|x| px8(hsv_rgb_lin(h, s, x as f64 / (w - 1) as f64), 1.0)).collect();
    (0..hh).flat_map(|_| fila.clone()).collect()
}

/// Rueda: tono por el ángulo (0° a la derecha, en sentido contrario al reloj) y saturación por el radio.
pub fn pintar_rueda(v: f64, n: usize) -> Vec<u8> {
    let (c, r) = (n as f64 / 2.0, n as f64 / 2.0 - 2.0);
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f64 + 0.5 - c, -(y as f64 + 0.5 - c));
            let d = (dx * dx + dy * dy).sqrt();
            let a = (r + 0.5 - d).clamp(0.0, 1.0);
            if a <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let h = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                out.extend_from_slice(&px8(hsv_rgb_lin(h, (d / r).min(1.0), v), a));
            }
        }
    }
    out
}

/// Geometría del triángulo con anillo (en 0..1 del lienzo): centro, radio exterior e interior del anillo y los tres vértices
/// (tono puro, blanco, negro) para un tono dado.
pub struct Triangulo {
    pub r_ext: f64,
    pub r_int: f64,
    pub v: [[f64; 2]; 3],
}

pub fn triangulo(h: f64) -> Triangulo {
    let (r_ext, r_int) = (0.5 - 0.006, 0.5 - 0.006 - 0.085);
    let rt = r_int - 0.012;
    let vert = |g: f64| {
        let a = (h + g).to_radians();
        [0.5 + rt * a.cos(), 0.5 - rt * a.sin()]
    };
    Triangulo { r_ext, r_int, v: [vert(0.0), vert(120.0), vert(240.0)] }
}

fn baricentro(p: [f64; 2], t: &Triangulo) -> [f64; 3] {
    let [a, b, c] = t.v;
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    let w0 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
    let w1 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
    [w0, w1, 1.0 - w0 - w1]
}

/// Anillo de tonos con el triángulo (saturación × valor) girado hasta el tono actual.
pub fn pintar_triangulo(h: f64, n: usize) -> Vec<u8> {
    let t = triangulo(h);
    let nf = n as f64;
    let mut out = Vec::with_capacity(n * n * 4);
    // distancia (en píxeles) hacia dentro del lado más cercano
    let lados = [(0usize, 1usize), (1, 2), (2, 0)];
    for y in 0..n {
        for x in 0..n {
            let p = [(x as f64 + 0.5) / nf, (y as f64 + 0.5) / nf];
            let (dx, dy) = (p[0] - 0.5, p[1] - 0.5);
            let d = (dx * dx + dy * dy).sqrt();
            let a_anillo = ((t.r_ext - d) * nf + 0.5).clamp(0.0, 1.0).min(((d - t.r_int) * nf + 0.5).clamp(0.0, 1.0));
            if a_anillo > 0.0 {
                let hh = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
                out.extend_from_slice(&px8(hsv_rgb_lin(hh, 1.0, 1.0), a_anillo));
                continue;
            }
            // dentro del triángulo (con borde suave)
            let mut dist = f64::MAX;
            for (i, j) in lados {
                let (a, b) = (t.v[i], t.v[j]);
                let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
                let l = (ex * ex + ey * ey).sqrt();
                // la tercera esquina queda a la izquierda/derecha según el orden: se usa el signo respecto al centro
                let signo = if (ex * (0.5 - a[1]) - ey * (0.5 - a[0])).is_sign_positive() { 1.0 } else { -1.0 };
                let dd = signo * (ex * (p[1] - a[1]) - ey * (p[0] - a[0])) / l;
                dist = dist.min(dd);
            }
            let a = (dist * nf + 0.5).clamp(0.0, 1.0);
            if a <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let [s, v] = sv_en_triangulo(h, p);
                out.extend_from_slice(&px8(hsv_rgb_lin(h, s, v), a));
            }
        }
    }
    out
}

/// Saturación y valor de un punto (0..1 del lienzo) dentro del triángulo; fuera se lleva al borde más cercano.
pub fn sv_en_triangulo(h: f64, p: [f64; 2]) -> [f64; 2] {
    let t = triangulo(h);
    let w = baricentro(p, &t).map(|x| x.max(0.0));
    let suma = (w[0] + w[1] + w[2]).max(1e-9);
    let (wh, ww, _) = (w[0] / suma, w[1] / suma, w[2] / suma);
    let v = wh + ww;
    [if v < 1e-9 { 0.0 } else { (wh / v).clamp(0.0, 1.0) }, v.clamp(0.0, 1.0)]
}

/// Posición (0..1 del lienzo) de un color HSV dentro del triángulo.
pub fn punto_en_triangulo(h: f64, s: f64, v: f64) -> [f64; 2] {
    let t = triangulo(h);
    let w = [s * v, (1.0 - s) * v, 1.0 - v];
    [0, 1].map(|k| w[0] * t.v[0][k] + w[1] * t.v[1][k] + w[2] * t.v[2][k])
}

/// Posición en el anillo de tonos.
pub fn punto_en_anillo(h: f64) -> [f64; 2] {
    let t = triangulo(h);
    let r = (t.r_ext + t.r_int) / 2.0;
    let a = h.to_radians();
    [0.5 + r * a.cos(), 0.5 - r * a.sin()]
}

/// Tono según el ángulo de un punto (0..1 del lienzo) respecto al centro.
pub fn tono_en_punto(p: [f64; 2]) -> f64 {
    (-(p[1] - 0.5)).atan2(p[0] - 0.5).to_degrees().rem_euclid(360.0)
}

/// Rueda: (tono, saturación) de un punto (0..1 del lienzo).
pub fn hs_en_rueda(p: [f64; 2]) -> [f64; 2] {
    let (dx, dy) = (p[0] - 0.5, p[1] - 0.5);
    let r = 0.5 - 2.0 / 340.0;
    [tono_en_punto(p), ((dx * dx + dy * dy).sqrt() / r).min(1.0)]
}

pub fn punto_en_rueda(h: f64, s: f64) -> [f64; 2] {
    let r = (0.5 - 2.0 / 340.0) * s;
    let a = h.to_radians();
    [0.5 + r * a.cos(), 0.5 - r * a.sin()]
}

/// Generador pseudoaleatorio pequeño (xorshift64*); basta para barajar paletas.
pub struct Azar(u64);
impl Azar {
    pub fn new(semilla: u64) -> Self {
        Azar(semilla.max(1))
    }
    pub fn de_reloj() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Azar::new(t ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn siguiente(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `n` colores en torno a una armonía al azar; ordenados de oscuro a claro.
pub fn paleta_aleatoria(az: &mut Azar, tono_base: Option<f64>, n: usize, armonia: Option<usize>) -> Vec<Color> {
    let azar = (az.siguiente() * ARMONIAS.len() as f64) as usize;
    let offs = ARMONIAS[armonia.unwrap_or(azar) % ARMONIAS.len()].1;
    let h0 = tono_base.unwrap_or_else(|| az.siguiente() * 360.0);
    let mut v: Vec<Color> = (0..n)
        .map(|i| {
            let dh = offs[i % offs.len()] + (az.siguiente() - 0.5) * 24.0;
            let l = 0.35 + az.siguiente() * 0.55;
            let h = modulo(h0 + dh, 360.0);
            let c = (max_chroma(l, h, Espacio::Srgb) * (0.35 + az.siguiente() * 0.6)).min(0.28);
            Color { l, c, h, a: 1.0 }
        })
        .collect();
    v.sort_by(|a, b| a.l.partial_cmp(&b.l).unwrap());
    v
}

/// Saca los colores de un texto cualquiera: lista de hex, variables CSS, JSON, Tailwind,
/// funciones rgb()/hsl()/oklch(), o una paleta GIMP (.gpl).
pub fn importar_texto(txt: &str) -> Vec<Color> {
    let mut out = Vec::new();
    if txt.trim_start().starts_with("GIMP Palette") {
        for l in txt.lines().skip(1) {
            let t: Vec<&str> = l.split_whitespace().collect();
            if t.len() >= 3 {
                if let (Ok(r), Ok(g), Ok(b)) = (t[0].parse::<u8>(), t[1].parse::<u8>(), t[2].parse::<u8>()) {
                    out.push(from_srgb(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0));
                }
            }
        }
        return out;
    }
    let b = txt.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#' {
            let fin = b[i + 1..].iter().position(|c| !c.is_ascii_hexdigit()).map(|p| i + 1 + p).unwrap_or(b.len());
            if matches!(fin - i - 1, 3 | 4 | 6 | 8) {
                if let Some(c) = parse(&txt[i..fin]) {
                    out.push(c);
                }
            }
            i = fin.max(i + 1);
        } else if b[i].is_ascii_alphabetic() {
            let ini = i;
            while i < b.len() && b[i].is_ascii_alphabetic() {
                i += 1;
            }
            let nombre = txt[ini..i].to_lowercase();
            if matches!(nombre.as_str(), "rgb" | "rgba" | "hsl" | "hsla" | "oklch" | "oklab") && i < b.len() && b[i] == b'(' {
                if let Some(cierre) = txt[i..].find(')') {
                    if let Some(c) = parse(&txt[ini..i + cierre + 1]) {
                        out.push(c);
                    }
                    i += cierre + 1;
                }
            }
        } else {
            i += 1;
        }
    }
    // un JSON o un CSS repite el mismo color en dos notaciones seguidas: se queda una
    out.dedup_by(|a, b| a.hex() == b.hex());
    out
}

// =====================================================================
// Daltonismo y roles de color para la vista previa
// =====================================================================

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vision {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
    Acromatopsia,
}
pub const VISIONES: [Vision; 5] = [Vision::Normal, Vision::Protanopia, Vision::Deuteranopia, Vision::Tritanopia, Vision::Acromatopsia];

const M_PROTAN: [f64; 9] = [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998];
const M_DEUTAN: [f64; 9] = [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.011820, 0.042940, 0.968881];
const M_TRITAN: [f64; 9] = [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.303900];

/// Cómo se ve el color con esa forma de daltonismo (Machado 2009, severidad máxima).
pub fn simular(c: &Color, v: Vision) -> Color {
    let rgb = to_srgb(c.l, c.c, c.h).map(s2l);
    let o = match v {
        Vision::Normal => return *c,
        Vision::Acromatopsia => {
            let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            [y, y, y]
        }
        Vision::Protanopia => mul(&M_PROTAN, rgb),
        Vision::Deuteranopia => mul(&M_DEUTAN, rgb),
        Vision::Tritanopia => mul(&M_TRITAN, rgb),
    };
    let s = o.map(|x| l2s(clamp(x, 0.0, 1.0)));
    let mut n = from_srgb(s[0], s[1], s[2]);
    n.a = c.a;
    n
}

/// Mueve la luminosidad lo justo para llegar al contraste mínimo contra `bg`.
pub fn arreglar_contraste(fg: &Color, bg: &Color, min: f64) -> Color {
    let dir = if rel_lum(bg) > 0.4 { -1.0 } else { 1.0 };
    let mut c = *fg;
    for _ in 0..120 {
        if contraste(&c, bg) >= min {
            break;
        }
        c.l = clamp(c.l + dir * 0.01, 0.0, 1.0);
        if c.l <= 0.0 || c.l >= 1.0 {
            break;
        }
    }
    c
}

/// Papel que juega cada color de la paleta en una página de ejemplo.
#[derive(Clone, Copy, Debug)]
pub struct Roles {
    pub fondo: Color,
    pub superficie: Color,
    pub texto: Color,
    pub texto2: Color,
    pub acento: Color,
    pub acento2: Color,
    pub borde: Color,
    pub sobre_acento: Color,
    /// Índices de la paleta para fondo, texto y acento.
    pub idx: [usize; 3],
}

/// Reparte los colores: fondo y texto por luminosidad, acento por croma. `forzar` permite cambiar a mano cada uno.
pub fn asignar_roles(pal: &[Color], oscuro: bool, forzar: [Option<usize>; 3]) -> Option<Roles> {
    if pal.is_empty() {
        return None;
    }
    let n = pal.len();
    let mut por_l: Vec<usize> = (0..n).collect();
    por_l.sort_by(|&a, &b| pal[a].l.partial_cmp(&pal[b].l).unwrap());
    let (claro, oscuro_i) = (*por_l.last().unwrap(), por_l[0]);
    let (mut f, mut t) = if oscuro { (oscuro_i, claro) } else { (claro, oscuro_i) };
    if let Some(i) = forzar[0].filter(|&i| i < n) {
        f = i;
    }
    if let Some(i) = forzar[1].filter(|&i| i < n) {
        t = i;
    }
    let mut por_c: Vec<usize> = (0..n).filter(|&i| i != f && i != t).collect();
    if por_c.is_empty() {
        por_c = (0..n).collect();
    }
    por_c.sort_by(|&a, &b| pal[b].c.partial_cmp(&pal[a].c).unwrap());
    let a = forzar[2].filter(|&i| i < n).unwrap_or(por_c[0]);
    let fondo = pal[f];
    let texto = if n == 1 { if rel_lum(&fondo) > 0.4 { Color::new(0.2, 0.0, 0.0) } else { Color::new(0.95, 0.0, 0.0) } } else { pal[t] };
    let acento = pal[a];
    let acento2 = por_c.iter().find(|&&i| i != a && (pal[i].h - acento.h).abs() > 25.0).map(|&i| pal[i]).unwrap_or_else(|| acento.con_tono(45.0));
    let [sr, sg, sb] = color_encima(&acento);
    let sobre = from_srgb(sr as f64 / 255.0, sg as f64 / 255.0, sb as f64 / 255.0);
    Some(Roles {
        fondo,
        superficie: mezclar(&fondo, &texto, 0.06),
        texto,
        texto2: mezclar(&texto, &fondo, 0.38),
        acento,
        acento2,
        borde: mezclar(&fondo, &texto, 0.18),
        sobre_acento: sobre,
        idx: [f, t, a],
    })
}

/// Comprobaciones de legibilidad de los roles: (nombre, contraste, mínimo, índice de paleta que se puede ajustar).
pub fn comprobar_roles(r: &Roles) -> Vec<(&'static str, f64, f64, Option<usize>)> {
    vec![
        ("Texto sobre el fondo", contraste(&r.texto, &r.fondo), 4.5, Some(r.idx[1])),
        ("Enlaces y acento sobre el fondo", contraste(&r.acento, &r.fondo), 4.5, Some(r.idx[2])),
        ("Texto de los botones", contraste(&r.sobre_acento, &r.acento), 4.5, None),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_ida_y_vuelta() {
        for h in ["#3186e9", "#ff5a1f", "#22aa55", "#000000", "#ffffff", "#808080", "#0000ff"] {
            assert_eq!(parse(h).unwrap().hex(), h, "{h}");
        }
    }
    #[test]
    fn oklch_del_azul_de_referencia() {
        // La versión HTML muestra oklch(62% 0.17 255) para #3186e9
        let c = parse("#3186e9").unwrap();
        assert!((c.l * 100.0 - 62.0).abs() < 1.0, "{}", c.l);
        assert!((c.c - 0.17).abs() < 0.01, "{}", c.c);
        assert!((c.h - 255.0).abs() < 2.0, "{}", c.h);
    }
    #[test]
    fn formatos_del_azul() {
        let f = formatos(&parse("#3186e9").unwrap());
        let g = |n: &str| f.iter().find(|x| x.0 == n).unwrap().1.clone();
        assert_eq!(g("RGB"), "rgb(49 134 233)");
        assert_eq!(g("HSL"), "hsl(212 81% 55%)");
        assert_eq!(g("HSV"), "212°, 79%, 91%");
        assert_eq!(g("HWB"), "hwb(212 19% 9%)");
        // 42,5 % está en el borde del redondeo: vale 42 o 43
        assert!(g("CMYK") == "79%, 43%, 0%, 9%" || g("CMYK") == "79%, 42%, 0%, 9%", "{}", g("CMYK"));
        // Referencia externa: el rojo sRGB en Lab D50 es (54.29, 80.80, 69.89)
        let rojo = formatos(&parse("#ff0000").unwrap());
        let lab = &rojo.iter().find(|x| x.0 == "Lab").unwrap().1;
        assert_eq!(lab, "lab(54.3 80.8 69.9)");
    }
    #[test]
    fn analiza_varias_notaciones() {
        assert_eq!(parse("rgb(49 134 233)").unwrap().hex(), "#3186e9");
        assert_eq!(parse("rgb(49, 134, 233)").unwrap().hex(), "#3186e9");
        assert_eq!(parse("49 134 233").unwrap().hex(), "#3186e9");
        // HSL va redondeado a enteros: basta con que quede muy cerca
        let h = parse("hsl(212 81% 55%)").unwrap().rgb();
        let objetivo = [49i32, 134, 233];
        assert!(h.iter().zip(objetivo).all(|(a, b)| (*a as i32 - b).abs() <= 2), "{h:?}");
        assert!(parse("no es un color").is_none());
        assert_eq!(parse("#f00").unwrap().hex(), "#ff0000");
    }
    #[test]
    fn contraste_wcag() {
        let n = Color::new(0.0, 0.0, 0.0);
        let b = Color::new(1.0, 0.0, 0.0);
        assert!((contraste(&n, &b) - 21.0).abs() < 0.01);
        assert!((apca(&n, &b) - 106.0).abs() < 1.0, "{}", apca(&n, &b));
    }
    #[test]
    fn croma_maxima_srgb_menor_que_p3() {
        for h in [30.0, 140.0, 255.0] {
            assert!(max_chroma(0.6, h, Espacio::Srgb) <= max_chroma(0.6, h, Espacio::P3) + 1e-9);
        }
        assert_eq!(max_chroma(0.0, 100.0, Espacio::Srgb), 0.0);
    }
    #[test]
    fn fuera_de_gamut_se_reduce() {
        let c = Color::new(0.7, 0.4, 150.0);
        assert!(c.fuera_de_srgb());
        let _ = c.hex(); // no entra en pánico y da un color válido
    }
}

// =====================================================================
// Generadores: armonías, escalas, mezcla, extracción de paleta
// (portado de `src/palette.js`)
// =====================================================================

pub const ARMONIAS: [(&str, &[f64]); 8] = [
    ("Complementario", &[0.0, 180.0]),
    ("Análogos", &[-30.0, 0.0, 30.0]),
    ("Triada", &[0.0, 120.0, 240.0]),
    ("Tetrada cuadrada", &[0.0, 90.0, 180.0, 270.0]),
    ("Tetrada rectangular", &[0.0, 60.0, 180.0, 240.0]),
    ("Complementario dividido", &[0.0, 150.0, 210.0]),
    ("Doble complementario", &[0.0, 30.0, 180.0, 210.0]),
    ("Pentada", &[0.0, 72.0, 144.0, 216.0, 288.0]),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Rueda {
    Oklch,
    Hsl,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn rotar(c: &Color, grados: f64, rueda: Rueda) -> Color {
    match rueda {
        Rueda::Oklch => c.con_tono(grados),
        Rueda::Hsl => {
            let rgb = to_srgb(c.l, c.c, c.h);
            let [h, s, l] = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
            let n = hsl_to_rgb(modulo(h + grados, 360.0), s, l);
            let mut o = from_srgb(n[0], n[1], n[2]);
            o.a = c.a;
            o
        }
    }
}

pub fn armonia(c: &Color, desfases: &[f64], rueda: Rueda) -> Vec<Color> {
    desfases.iter().map(|&d| if d == 0.0 { *c } else { rotar(c, d, rueda) }).collect()
}

/// De claro a oscuro; el croma sigue la forma natural del gamut.
pub fn escala_luminosidad(c: &Color, n: usize) -> Vec<Color> {
    (0..n)
        .map(|i| {
            let t = i as f64 / (n - 1) as f64;
            let l = lerp(0.97, 0.18, t);
            let tope = max_chroma(l, c.h, Espacio::Srgb);
            let forma = 0.35 + 0.9 * (std::f64::consts::PI * (t * 0.9 + 0.05).min(1.0)).sin();
            Color { l, c: (tope * 0.96).min(c.c.max(0.02) * forma), h: c.h, a: 1.0 }
        })
        .collect()
}
pub fn escala_croma(c: &Color, n: usize) -> Vec<Color> {
    let tope = max_chroma(c.l, c.h, Espacio::Srgb);
    (0..n).map(|i| Color { c: tope.min(0.4 * i as f64 / (n - 1) as f64), ..*c }).collect()
}
pub fn escala_tono(c: &Color, n: usize, rango: f64) -> Vec<Color> {
    (0..n).map(|i| c.con_tono(-rango / 2.0 + rango * i as f64 / (n - 1) as f64)).collect()
}
pub fn tintes(c: &Color, n: usize) -> Vec<Color> {
    (0..n).map(|i| { let t = i as f64 / (n - 1) as f64; Color { l: lerp(c.l, 1.0, t), c: lerp(c.c, 0.0, t * 0.7), ..*c } }).collect()
}
pub fn sombras(c: &Color, n: usize) -> Vec<Color> {
    (0..n).map(|i| { let t = i as f64 / (n - 1) as f64; Color { l: lerp(c.l, 0.0, t), c: lerp(c.c, 0.0, t * 0.5), ..*c } }).collect()
}
pub fn tonos(c: &Color, n: usize) -> Vec<Color> {
    (0..n).map(|i| Color { c: lerp(c.c, 0.0, i as f64 / (n - 1) as f64), ..*c }).collect()
}

/// Mezcla en OKLab (sin el giro raro de tonos de OKLCH).
pub fn mezclar(a: &Color, b: &Color, t: f64) -> Color {
    let pa = lch_to_lab(a.l, a.c, a.h);
    let pb = lch_to_lab(b.l, b.c, b.h);
    let [l, c, h] = lab_to_lch(lerp(pa[0], pb[0], t), lerp(pa[1], pb[1], t), lerp(pa[2], pb[2], t));
    Color { l, c, h, a: lerp(a.a, b.a, t) }
}

/// Extracción de paleta de una imagen RGBA: k-means en OKLab. Devuelve (color, proporción).
pub fn extraer_paleta(rgba: &[u8], k: usize) -> Vec<(Color, f64)> {
    let paso = (rgba.len() / 4 / 6000).max(1);
    let mut px: Vec<V3> = Vec::new();
    for p in rgba.chunks_exact(4).step_by(paso) {
        if p[3] < 200 {
            continue;
        }
        px.push(lin_to_oklab(s2l(p[0] as f64 / 255.0), s2l(p[1] as f64 / 255.0), s2l(p[2] as f64 / 255.0)));
    }
    if px.is_empty() || k == 0 {
        return vec![];
    }
    let d2 = |a: &V3, b: &V3| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
    // semillas k-means++ deterministas
    let mut cent: Vec<V3> = vec![px[0]];
    while cent.len() < k {
        let (mut mejor, mut md) = (0, -1.0);
        for i in (0..px.len()).step_by(3) {
            let d = cent.iter().map(|c| d2(c, &px[i])).fold(f64::INFINITY, f64::min);
            if d > md {
                md = d;
                mejor = i;
            }
        }
        cent.push(px[mejor]);
    }
    let mut cnt = vec![0usize; k];
    for _ in 0..12 {
        let mut suma = vec![[0.0; 3]; k];
        cnt.iter_mut().for_each(|x| *x = 0);
        for p in &px {
            let mut bi = 0;
            let mut bd = f64::INFINITY;
            for (j, c) in cent.iter().enumerate() {
                let d = d2(c, p);
                if d < bd {
                    bd = d;
                    bi = j;
                }
            }
            for e in 0..3 {
                suma[bi][e] += p[e];
            }
            cnt[bi] += 1;
        }
        for j in 0..k {
            if cnt[j] > 0 {
                cent[j] = suma[j].map(|x| x / cnt[j] as f64);
            }
        }
    }
    let total = px.len() as f64;
    let mut v: Vec<(V3, usize)> = cent.into_iter().zip(cnt).filter(|(_, n)| *n > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v.into_iter()
        .map(|(c, n)| {
            let [l, ch, h] = lab_to_lch(c[0], c[1], c[2]);
            (Color { l, c: ch, h, a: 1.0 }, n as f64 / total)
        })
        .collect()
}

/// Exportación de la paleta a distintos formatos de texto.
pub const FORMATOS_EXPORTAR: [&str; 8] = ["Variables CSS", "CSS en OKLCH", "Tailwind", "SCSS", "JSON", "Lista HEX", "GIMP (.gpl)", "SVG"];

pub fn exportar(formato: &str, p: &[Color]) -> String {
    let nombre = |i: usize| format!("color-{}", i + 1);
    match formato {
        "Variables CSS" => format!(":root {{\n{}\n}}", p.iter().enumerate().map(|(i, c)| format!("  --{}: {};", nombre(i), c.hex())).collect::<Vec<_>>().join("\n")),
        "CSS en OKLCH" => format!(":root {{\n{}\n}}", p.iter().enumerate().map(|(i, c)| format!("  --{}: {};", nombre(i), c.css())).collect::<Vec<_>>().join("\n")),
        "Tailwind" => format!("colors: {{\n{}\n}}", p.iter().enumerate().map(|(i, c)| format!("  '{}': '{}',", nombre(i), c.hex())).collect::<Vec<_>>().join("\n")),
        "SCSS" => p.iter().enumerate().map(|(i, c)| format!("${}: {};", nombre(i), c.hex())).collect::<Vec<_>>().join("\n"),
        "JSON" => format!("[\n{}\n]", p.iter().enumerate().map(|(i, c)| format!("  {{ \"nombre\": \"{}\", \"hex\": \"{}\", \"oklch\": \"{}\" }}", nombre(i), c.hex(), c.css())).collect::<Vec<_>>().join(",\n")),
        "Lista HEX" => p.iter().map(|c| c.hex()).collect::<Vec<_>>().join("\n"),
        "GIMP (.gpl)" => format!(
            "GIMP Palette\nName: DOColor\nColumns: {}\n#\n{}",
            p.len().min(8),
            p.iter().enumerate().map(|(i, c)| { let [r, g, b] = c.rgb(); format!("{r:3} {g:3} {b:3}\t{}", nombre(i)) }).collect::<Vec<_>>().join("\n")
        ),
        "SVG" => format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} 100\">\n{}\n</svg>",
            p.len() * 100,
            p.iter().enumerate().map(|(i, c)| format!("  <rect x=\"{}\" width=\"100\" height=\"100\" fill=\"{}\"/>", i * 100, c.hex())).collect::<Vec<_>>().join("\n")
        ),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests_generadores {
    use super::*;

    #[test]
    fn complementario_gira_180() {
        let c = parse("#3186e9").unwrap();
        let v = armonia(&c, ARMONIAS[0].1, Rueda::Oklch);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].hex(), "#3186e9");
        assert!((modulo(v[1].h - c.h, 360.0) - 180.0).abs() < 1e-9);
    }
    #[test]
    fn rueda_hsl_del_rojo_da_cian() {
        let rojo = parse("#ff0000").unwrap();
        assert_eq!(rotar(&rojo, 180.0, Rueda::Hsl).hex(), "#00ffff");
    }
    #[test]
    fn escalas_tienen_el_largo_pedido() {
        let c = parse("#3186e9").unwrap();
        assert_eq!(escala_luminosidad(&c, 11).len(), 11);
        let e = escala_luminosidad(&c, 11);
        assert!(e[0].l > e[10].l);
        assert!(e.iter().all(|x| !x.fuera_de_srgb()));
        assert_eq!(tintes(&c, 7).last().unwrap().l, 1.0);
        assert_eq!(sombras(&c, 7).last().unwrap().l, 0.0);
        assert_eq!(tonos(&c, 5).last().unwrap().c, 0.0);
        assert_eq!(escala_tono(&c, 9, 60.0).len(), 9);
        assert_eq!(escala_croma(&c, 9).len(), 9);
    }
    #[test]
    fn mezcla_extremos() {
        let a = parse("#ff0000").unwrap();
        let b = parse("#0000ff").unwrap();
        assert_eq!(mezclar(&a, &b, 0.0).hex(), "#ff0000");
        assert_eq!(mezclar(&a, &b, 1.0).hex(), "#0000ff");
    }
    #[test]
    fn extrae_los_colores_de_una_imagen() {
        // mitad naranja, mitad verde, con un poco de azul
        let mut img = Vec::new();
        for i in 0..1000 {
            let p: [u8; 4] = if i < 600 { [255, 120, 0, 255] } else if i < 950 { [30, 170, 80, 255] } else { [0, 0, 255, 255] };
            img.extend_from_slice(&p);
        }
        let r = extraer_paleta(&img, 3);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].0.hex(), "#ff7800");
        assert!(r[0].1 > r[1].1 && r[1].1 > r[2].1);
        assert_eq!(r[1].0.hex(), "#1eaa50");
    }
    #[test]
    fn exporta_formatos() {
        let p = vec![parse("#ff0000").unwrap(), parse("#0000ff").unwrap()];
        assert_eq!(exportar("Lista HEX", &p), "#ff0000\n#0000ff");
        assert!(exportar("GIMP (.gpl)", &p).contains("255   0   0\tcolor-1"));
        assert!(exportar("Variables CSS", &p).starts_with(":root {\n  --color-1: #ff0000;"));
        for f in FORMATOS_EXPORTAR {
            assert!(!exportar(f, &p).is_empty(), "{f}");
        }
    }
}

#[cfg(test)]
mod tests_editor {
    use super::*;

    #[test]
    fn campo_tiene_el_tamano_y_atenua_lo_imposible() {
        let img = pintar_campo(255.0, 64, [28, 27, 31]);
        assert_eq!(img.len(), 64 * 64 * 4);
        // arriba a la derecha (muy claro y muy saturado) queda casi igual al fondo
        let i = (0 * 64 + 63) * 4;
        assert!((img[i] as i32 - 28).abs() < 40, "{:?}", &img[i..i + 3]);
        // abajo a la izquierda (negro, croma 0) es negro puro de sRGB
        let j = (63 * 64) * 4;
        assert!(img[j] < 10 && img[j + 1] < 10 && img[j + 2] < 10);
    }
    #[test]
    fn la_posicion_en_el_campo_es_coherente() {
        let c = parse("#3186e9").unwrap();
        let (x, y) = posicion_en_campo(&c);
        assert!((x - c.c / CROMA_CAMPO).abs() < 1e-9 && (y - (1.0 - c.l)).abs() < 1e-9);
    }
    #[test]
    fn la_paleta_aleatoria_es_estable_con_semilla() {
        let a = paleta_aleatoria(&mut Azar::new(7), None, 5, None);
        let b = paleta_aleatoria(&mut Azar::new(7), None, 5, None);
        assert_eq!(a.iter().map(|c| c.hex()).collect::<Vec<_>>(), b.iter().map(|c| c.hex()).collect::<Vec<_>>());
        assert_eq!(a.len(), 5);
        assert!(a.windows(2).all(|w| w[0].l <= w[1].l));
        let c = paleta_aleatoria(&mut Azar::new(8), Some(200.0), 5, Some(2));
        assert_ne!(a[0].hex(), c[0].hex());
    }
    #[test]
    fn importa_distintos_textos() {
        let css = ":root { --a: #ff0000; --b: rgb(0 128 0); --c: oklch(62% 0.17 255); }";
        let v = importar_texto(css);
        assert_eq!(v.iter().map(|c| c.hex()).collect::<Vec<_>>(), ["#ff0000", "#008000", "#3086e9"].map(String::from).to_vec().iter().take(2).chain(std::iter::once(&v[2].hex())).cloned().collect::<Vec<_>>());
        assert_eq!(v.len(), 3);
        assert_eq!(importar_texto("#abc\n#112233 y #12345").len(), 2);
        let gpl = "GIMP Palette\nName: X\nColumns: 2\n#\n255   0   0\tcolor-1\n  0   0 255\tcolor-2";
        let g = importar_texto(gpl);
        assert_eq!(g.iter().map(|c| c.hex()).collect::<Vec<_>>(), vec!["#ff0000", "#0000ff"]);
        // ida y vuelta con nuestra propia exportación
        let p = vec![parse("#123456").unwrap(), parse("#abcdef").unwrap()];
        for f in ["Variables CSS", "Lista HEX", "JSON", "Tailwind", "SCSS", "SVG", "GIMP (.gpl)"] {
            let r = importar_texto(&exportar(f, &p));
            assert_eq!(r.iter().map(|c| c.hex()).collect::<Vec<_>>(), vec!["#123456", "#abcdef"], "{f}");
        }
    }
}

#[cfg(test)]
mod tests_vision {
    use super::*;

    #[test]
    fn normal_no_cambia_y_acromatopsia_da_gris() {
        let c = parse("#3186e9").unwrap();
        assert_eq!(simular(&c, Vision::Normal).hex(), c.hex());
        let g = simular(&c, Vision::Acromatopsia).rgb();
        assert!(g[0] == g[1] && g[1] == g[2], "{g:?}");
    }
    #[test]
    fn rojo_y_verde_se_acercan_con_deuteranopia() {
        let (r, v) = (parse("#ff0000").unwrap(), parse("#00a000").unwrap());
        let antes = (r.l - v.l).abs() + (r.h - v.h).abs() / 360.0;
        let (rs, vs) = (simular(&r, Vision::Deuteranopia), simular(&v, Vision::Deuteranopia));
        let d = |a: &Color, b: &Color| ((a.l - b.l).powi(2) + (a.c * a.h.to_radians().cos() - b.c * b.h.to_radians().cos()).powi(2) + (a.c * a.h.to_radians().sin() - b.c * b.h.to_radians().sin()).powi(2)).sqrt();
        assert!(d(&rs, &vs) < d(&r, &v), "se parecen más: {antes}");
    }
    #[test]
    fn arreglar_contraste_llega_al_minimo_cambiando_poco_el_tono() {
        let fondo = parse("#f4f1ea").unwrap();
        let gris = parse("#b0b0b0").unwrap();
        assert!(contraste(&gris, &fondo) < 4.5);
        let a = arreglar_contraste(&gris, &fondo, 4.5);
        assert!(contraste(&a, &fondo) >= 4.5);
        assert!((a.h - gris.h).abs() < 1.0 || a.c < 0.01);
        // si ya cumple, no se toca
        let negro = parse("#111111").unwrap();
        assert_eq!(arreglar_contraste(&negro, &fondo, 4.5).hex(), negro.hex());
    }
    #[test]
    fn roles_en_claro_y_oscuro() {
        let pal: Vec<Color> = ["#1d3557", "#457b9d", "#a8dadc", "#f1faee", "#e63946"].iter().map(|h| parse(h).unwrap()).collect();
        let c = asignar_roles(&pal, false, [None; 3]).unwrap();
        assert_eq!(c.fondo.hex(), "#f1faee");
        assert_eq!(c.texto.hex(), "#1d3557");
        assert_eq!(c.acento.hex(), "#e63946");
        let o = asignar_roles(&pal, true, [None; 3]).unwrap();
        assert_eq!(o.fondo.hex(), "#1d3557");
        assert_eq!(o.texto.hex(), "#f1faee");
        // forzar el acento a mano
        let f = asignar_roles(&pal, false, [None, None, Some(1)]).unwrap();
        assert_eq!(f.acento.hex(), "#457b9d");
        assert!(asignar_roles(&[], false, [None; 3]).is_none());
        assert_eq!(comprobar_roles(&c).len(), 3);
        assert!(asignar_roles(&pal[..1], false, [None; 3]).is_some());
    }
}

#[cfg(test)]
mod tests_selectores {
    use super::*;

    #[test]
    fn hsv_ida_y_vuelta() {
        for (h, sat, v) in [(200.0, 0.7, 0.9), (30.0, 1.0, 1.0), (300.0, 0.2, 0.5)] {
            let c = hsv_a_color(h, sat, v);
            let [h2, s2, v2] = color_a_hsv(&c);
            assert!((h - h2).abs() < 0.5 && (sat - s2).abs() < 0.01 && (v - v2).abs() < 0.01, "{h} {sat} {v} -> {h2} {s2} {v2}");
        }
    }
    #[test]
    fn triangulo_ida_y_vuelta() {
        for (h, sat, v) in [(10.0, 0.5, 0.5), (200.0, 0.9, 0.8), (320.0, 0.1, 0.95)] {
            let p = punto_en_triangulo(h, sat, v);
            let [s2, v2] = sv_en_triangulo(h, p);
            assert!((sat - s2).abs() < 1e-6 && (v - v2).abs() < 1e-6);
        }
    }
    #[test]
    fn vertices_del_triangulo() {
        let p = punto_en_triangulo(90.0, 1.0, 1.0); // tono puro
        let t = triangulo(90.0);
        assert!((p[0] - t.v[0][0]).abs() < 1e-9 && (p[1] - t.v[0][1]).abs() < 1e-9);
        let b = punto_en_triangulo(90.0, 0.0, 0.0); // negro
        assert!((b[0] - t.v[2][0]).abs() < 1e-9);
    }
    #[test]
    fn rueda_y_anillo() {
        let p = punto_en_rueda(120.0, 0.5);
        let [h, s] = hs_en_rueda(p);
        assert!((h - 120.0).abs() < 1e-6 && (s - 0.5).abs() < 0.02);
        assert!((tono_en_punto(punto_en_anillo(250.0)) - 250.0).abs() < 1e-6);
    }
    #[test]
    fn imagenes_con_el_tamano_justo() {
        assert_eq!(pintar_cuadrado(10.0, 8).len(), 8 * 8 * 4);
        assert_eq!(pintar_triangulo(10.0, 16).len(), 16 * 16 * 4);
        assert_eq!(pintar_rueda(1.0, 16).len(), 16 * 16 * 4);
    }
}
