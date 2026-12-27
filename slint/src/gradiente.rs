// Degradados: interpolación en varios espacios, texto CSS y dibujo de la vista previa.
use crate::color::{self, Color};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Suavizado {
    /// OKLCH: colores vivos, sin barro en el medio.
    Natural,
    /// OKLab: sin giro de tono, pasa por colores más apagados.
    SinGrises,
    /// sRGB: la mezcla de siempre.
    Clasico,
}
pub const SUAVIZADOS: [Suavizado; 3] = [Suavizado::Natural, Suavizado::SinGrises, Suavizado::Clasico];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Lineal,
    Radial,
    Conico,
}

#[derive(Clone, Copy, Debug)]
pub struct Punto {
    pub color: Color,
    pub pos: f64, // 0..1
}

pub fn ordenados(p: &[Punto]) -> Vec<Punto> {
    let mut v = p.to_vec();
    v.sort_by(|a, b| a.pos.partial_cmp(&b.pos).unwrap());
    v
}

fn mezcla(a: &Color, b: &Color, t: f64, s: Suavizado) -> Color {
    match s {
        Suavizado::SinGrises => color::mezclar(a, b, t),
        Suavizado::Clasico => {
            let (x, y) = (color::to_srgb(a.l, a.c, a.h), color::to_srgb(b.l, b.c, b.h));
            let m = |i: usize| x[i] + (y[i] - x[i]) * t;
            let mut c = color::from_srgb(m(0), m(1), m(2));
            c.a = a.a + (b.a - a.a) * t;
            c
        }
        Suavizado::Natural => {
            // camino corto del tono; si un color es gris, se toma el tono del otro
            let (ha, hb) = match (a.c < 0.004, b.c < 0.004) {
                (true, true) => (0.0, 0.0),
                (true, false) => (b.h, b.h),
                (false, true) => (a.h, a.h),
                _ => (a.h, b.h),
            };
            let mut d = hb - ha;
            if d > 180.0 {
                d -= 360.0;
            } else if d < -180.0 {
                d += 360.0;
            }
            Color { l: a.l + (b.l - a.l) * t, c: a.c + (b.c - a.c) * t, h: (ha + d * t).rem_euclid(360.0), a: a.a + (b.a - a.a) * t }
        }
    }
}

/// Color del degradado en la posición `t` (0..1); `p` ya está ordenado.
pub fn muestrear(p: &[Punto], t: f64, s: Suavizado) -> Color {
    let (primero, ultimo) = (p.first().unwrap(), p.last().unwrap());
    if t <= primero.pos {
        return primero.color;
    }
    if t >= ultimo.pos {
        return ultimo.color;
    }
    for w in p.windows(2) {
        if t >= w[0].pos && t <= w[1].pos {
            let u = if w[1].pos > w[0].pos { (t - w[0].pos) / (w[1].pos - w[0].pos) } else { 1.0 };
            return mezcla(&w[0].color, &w[1].color, u, s);
        }
    }
    ultimo.color
}

/// Texto CSS listo para pegar.
pub fn css(p: &[Punto], tipo: Tipo, angulo: f64, s: Suavizado) -> String {
    let espacio = match s {
        Suavizado::Natural => " in oklch",
        Suavizado::SinGrises => " in oklab",
        Suavizado::Clasico => "",
    };
    let paradas = ordenados(p).iter().map(|x| format!("{} {}%", x.color.hex(), color::fx(x.pos * 100.0, 1))).collect::<Vec<_>>().join(", ");
    let a = color::fx(angulo, 0);
    match tipo {
        Tipo::Lineal => format!("linear-gradient({a}deg{espacio}, {paradas})"),
        Tipo::Radial => format!("radial-gradient(circle{espacio}, {paradas})"),
        Tipo::Conico => format!("conic-gradient(from {a}deg{espacio}, {paradas})"),
    }
}

/// Dibuja el degradado (RGBA w×h). Ángulo como en CSS: 0° = hacia arriba, 90° = hacia la derecha.
pub fn pintar(p: &[Punto], tipo: Tipo, angulo: f64, s: Suavizado, w: usize, h: usize) -> Vec<u8> {
    const N: usize = 512;
    let p = ordenados(p);
    let lut: Vec<[u8; 3]> = (0..N).map(|i| muestrear(&p, i as f64 / (N - 1) as f64, s).rgb()).collect();
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let rad = angulo.to_radians();
    let (sn, cs) = (rad.sin(), rad.cos());
    let largo = (w as f64 * sn).abs() + (h as f64 * cs).abs();
    let radio = cx.hypot(cy);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let t = match tipo {
                Tipo::Lineal => (dx * sn - dy * cs) / largo.max(1e-9) + 0.5,
                Tipo::Radial => dx.hypot(dy) / radio,
                Tipo::Conico => ((dx.atan2(-dy).to_degrees() - angulo).rem_euclid(360.0)) / 360.0,
            };
            let [r, g, b] = lut[(t.clamp(0.0, 1.0) * (N - 1) as f64).round() as usize];
            out.extend_from_slice(&[r, g, b, 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn par(a: &str, b: &str) -> Vec<Punto> {
        vec![Punto { color: color::parse(a).unwrap(), pos: 0.0 }, Punto { color: color::parse(b).unwrap(), pos: 1.0 }]
    }

    #[test]
    fn los_extremos_son_los_colores() {
        let p = par("#ff0000", "#0000ff");
        for s in SUAVIZADOS {
            assert_eq!(muestrear(&p, 0.0, s).hex(), "#ff0000");
            assert_eq!(muestrear(&p, 1.0, s).hex(), "#0000ff");
        }
    }
    #[test]
    fn el_medio_depende_del_espacio() {
        let p = par("#0000ff", "#ffff00"); // azul → amarillo
        let clasico = muestrear(&p, 0.5, Suavizado::Clasico).hex();
        let natural = muestrear(&p, 0.5, Suavizado::Natural).hex();
        assert_eq!(clasico, "#808080", "sRGB pasa por gris");
        assert_ne!(natural, clasico);
        assert!(muestrear(&p, 0.5, Suavizado::Natural).c > 0.05, "OKLCH conserva color");
    }
    #[test]
    fn camino_corto_del_tono() {
        let a = Color::new(0.6, 0.15, 350.0);
        let b = Color::new(0.6, 0.15, 10.0);
        let m = mezcla(&a, &b, 0.5, Suavizado::Natural);
        assert!(m.h < 1.0 || m.h > 359.0, "{}", m.h); // por el 0°, no por el 180°
    }
    #[test]
    fn texto_css() {
        let p = par("#ff0000", "#0000ff");
        assert_eq!(css(&p, Tipo::Lineal, 90.0, Suavizado::Natural), "linear-gradient(90deg in oklch, #ff0000 0%, #0000ff 100%)");
        assert_eq!(css(&p, Tipo::Radial, 0.0, Suavizado::Clasico), "radial-gradient(circle, #ff0000 0%, #0000ff 100%)");
        assert!(css(&p, Tipo::Conico, 45.0, Suavizado::SinGrises).starts_with("conic-gradient(from 45deg in oklab,"));
    }
    #[test]
    fn dibujo_lineal_de_izquierda_a_derecha() {
        let p = par("#ff0000", "#0000ff");
        let img = pintar(&p, Tipo::Lineal, 90.0, Suavizado::Clasico, 100, 10);
        assert_eq!(img.len(), 100 * 10 * 4);
        assert!(img[0] > 240 && img[2] < 15, "izquierda roja: {:?}", &img[0..3]);
        let f = (99) * 4;
        assert!(img[f] < 15 && img[f + 2] > 240, "derecha azul: {:?}", &img[f..f + 3]);
        // 0° va de abajo hacia arriba: abajo es el primer color
        let v = pintar(&p, Tipo::Lineal, 0.0, Suavizado::Clasico, 10, 100);
        assert!(v[(99 * 10) * 4] > 240, "abajo rojo");
        assert!(v[2] > 240, "arriba azul");
    }
    #[test]
    fn dibujo_radial_y_conico() {
        let p = par("#ffffff", "#000000");
        let r = pintar(&p, Tipo::Radial, 0.0, Suavizado::Clasico, 41, 41);
        let centro = (20 * 41 + 20) * 4;
        assert!(r[centro] > 230);
        assert!(r[0] < 40, "esquina oscura");
        let c = pintar(&p, Tipo::Conico, 0.0, Suavizado::Clasico, 40, 40);
        // justo a la derecha del arriba (t≈0) es claro; justo a la izquierda (t≈1) es oscuro
        assert!(c[(5 * 40 + 21) * 4] > 200 && c[(5 * 40 + 18) * 4] < 60);
    }
}
