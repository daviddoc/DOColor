// Informe de la vista previa: un HTML de un solo archivo con la captura de la página de ejemplo
// y la descripción del color de cada pieza (listo para imprimir o guardar como PDF).

pub struct Pieza {
    pub nombre: String,
    pub uso: String,
    pub hex: String,
    pub rgb: String,
    pub oklch: String,
    pub origen: String,
}

pub struct Prueba {
    pub nombre: String,
    pub ratio: f64,
    pub min: f64,
}

pub struct Datos {
    pub fecha: String,
    pub modo: String,
    pub vision: String,
    pub png: Option<Vec<u8>>,
    pub piezas: Vec<Pieza>,
    pub pruebas: Vec<Prueba>,
    pub paleta: Vec<String>,
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

/// Fecha (UTC) como AAAA-MM-DD a partir de los segundos desde 1970.
pub fn fecha(segundos: u64) -> String {
    let z = (segundos / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn html(d: &Datos) -> String {
    let mut s = String::new();
    s.push_str("<!doctype html><html lang=\"es\"><meta charset=\"utf-8\"><title>Informe de color · DOColor</title>");
    s.push_str("<style>body{font:15px/1.5 system-ui,sans-serif;max-width:860px;margin:32px auto;padding:0 20px;color:#1c1b20}h1{font-size:26px;margin:0 0 4px}h2{font-size:18px;margin:28px 0 8px}p.m{color:#666;margin:0}img{max-width:100%;border:1px solid #ccc;border-radius:8px}table{border-collapse:collapse;width:100%}td,th{text-align:left;padding:7px 9px;border-bottom:1px solid #e4e2ea;vertical-align:middle}th{font-size:13px;color:#555}code{font:13px ui-monospace,monospace}.sw{display:inline-block;width:22px;height:22px;border-radius:5px;border:1px solid #0003;vertical-align:middle;margin-right:8px}.ok{color:#15803d;font-weight:700}.no{color:#b91c1c;font-weight:700}.pal span{display:inline-block;margin:0 10px 8px 0}@media print{body{margin:0}}</style>");
    s.push_str(&format!("<h1>Informe de color</h1><p class=\"m\">{} · Página de ejemplo en modo {} · Visión: {}</p>", esc(&d.fecha), esc(&d.modo), esc(&d.vision)));
    if let Some(png) = &d.png {
        s.push_str(&format!("<h2>Captura</h2><img alt=\"Página de ejemplo con la paleta\" src=\"data:image/png;base64,{}\">", base64(png)));
    }
    s.push_str("<h2>Paleta</h2><div class=\"pal\">");
    for h in &d.paleta {
        s.push_str(&format!("<span><i class=\"sw\" style=\"background:{h}\"></i><code>{h}</code></span>"));
    }
    s.push_str("</div><h2>Color de cada elemento</h2><table><tr><th>Elemento</th><th>Dónde se usa</th><th>HEX</th><th>RGB</th><th>OKLCH</th><th>Origen</th></tr>");
    for p in &d.piezas {
        s.push_str(&format!(
            "<tr><td><i class=\"sw\" style=\"background:{}\"></i>{}</td><td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>",
            p.hex, esc(&p.nombre), esc(&p.uso), p.hex, esc(&p.rgb), esc(&p.oklch), esc(&p.origen)
        ));
    }
    s.push_str("</table><h2>Legibilidad (WCAG)</h2><table><tr><th>Comprobación</th><th>Contraste</th><th>Mínimo</th><th>Resultado</th></tr>");
    for p in &d.pruebas {
        let ok = p.ratio >= p.min;
        s.push_str(&format!(
            "<tr><td>{}</td><td>{:.2} : 1</td><td>{:.1} : 1</td><td class=\"{}\">{}</td></tr>",
            esc(&p.nombre), p.ratio, p.min, if ok { "ok" } else { "no" }, if ok { "Cumple" } else { "No cumple" }
        ).replace('.', ",").replace("class=\"ok\"", "class=\"ok\"").replace("<td class=\"no\"", "<td class=\"no\""));
    }
    s.push_str("</table><p class=\"m\" style=\"margin-top:28px\">Creado con DOColor.</p></html>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_basico() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }
    #[test]
    fn fecha_conocida() {
        assert_eq!(fecha(0), "1970-01-01");
        assert_eq!(fecha(1798329600), "2026-12-27");
    }
    #[test]
    fn el_html_lleva_los_colores() {
        let d = Datos {
            fecha: "2026-12-27".into(), modo: "claro".into(), vision: "Normal".into(), png: Some(vec![1, 2, 3]),
            piezas: vec![Pieza { nombre: "Fondo".into(), uso: "Página".into(), hex: "#ffffff".into(), rgb: "rgb(255 255 255)".into(), oklch: "oklch(100% 0 0)".into(), origen: "Paleta".into() }],
            pruebas: vec![Prueba { nombre: "Texto".into(), ratio: 7.0, min: 4.5 }],
            paleta: vec!["#ffffff".into()],
        };
        let h = html(&d);
        assert!(h.contains("#ffffff") && h.contains("data:image/png;base64,AQID") && h.contains("Cumple"));
    }
}
