// Ventana del editor: estado, pantallas Color y Paleta, y su enlace con la interfaz Slint.
use crate::color::{self, Azar, Color, Espacio, Rueda};
use crate::gradiente::{self, Punto, Suavizado, Tipo, SUAVIZADOS};
use crate::imagen::{self, Img};
use crate::informe;
use crate::{Chequeo, Derivado, EditorWindow, Fila, Muestra, PuntoG};
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::time::Duration;

const MAX_PALETA: usize = 12;
const LADO_CAMPO: usize = 340;
const FONDO_CAMPO: [u8; 3] = [32, 32, 37];
const NOMBRES_ARMONIA: [&str; 9] = ["Automática", "Complementario", "Análogos", "Triada", "Tetrada cuadrada", "Tetrada rectangular", "Complementario dividido", "Doble complementario", "Pentada"];

struct Estado {
    col: Color,
    pal: Vec<(Color, bool)>,
    sel: Option<usize>,
    editando: Option<usize>,
    pantalla: i32,
    formato: usize,
    exportar: bool,
    vista: bool,
    pv_oscuro: bool,
    pv_vision: usize,
    pv_forzar: [Option<usize>; 3],
    pv_sel: usize,
    pv_ovr: [Option<Color>; 9],
    armonia: usize, // 0 = automática
    azar: Azar,
    tono_pintado: f64,
    selector: usize,
    hsv: [f64; 3],
    arrastre: u8,
    campo_clave: (usize, i64),
    // degradado
    grad: Vec<Punto>,
    g_tipo: usize,
    g_ang: f64,
    g_suave: usize,
    g_sel: usize,
    g_cmp: bool,
    g_arr: Option<usize>,
    // imagen
    img: Option<Img>,
    img_nueva: bool,
    img_k: usize,
    img_pal: Vec<(Color, f64)>,
    img_pin: Option<Color>,
}

const TIPOS: [Tipo; 3] = [Tipo::Lineal, Tipo::Radial, Tipo::Conico];
const GW: usize = 800;
const GH: usize = 300;

thread_local! {
    static ESTADO: RefCell<Estado> = RefCell::new(cargar());
    static VENTANA: RefCell<Option<EditorWindow>> = const { RefCell::new(None) };
    static AVISO: slint::Timer = slint::Timer::default();
}

fn estado<R>(f: impl FnOnce(&mut Estado) -> R) -> R {
    ESTADO.with(|e| f(&mut e.borrow_mut()))
}
fn ui<R>(f: impl FnOnce(&EditorWindow) -> R) -> Option<R> {
    VENTANA.with(|v| v.borrow().as_ref().map(f))
}

// ---------- persistencia mínima: último color y paleta ----------
fn ruta_estado() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("DOColor").join("estado.txt"))
}

fn cargar() -> Estado {
    let mut e = Estado {
        col: color::parse("#3186e9").unwrap(),
        pal: vec![],
        sel: None,
        editando: None,
        pantalla: 0,
        formato: 0,
        exportar: false,
        vista: false,
        pv_oscuro: false,
        pv_vision: 0,
        pv_forzar: [None; 3],
        pv_sel: 0,
        pv_ovr: [None; 9],
        armonia: 0,
        azar: Azar::de_reloj(),
        tono_pintado: -1.0,
        selector: 0,
        hsv: [200.0, 0.7, 0.9],
        arrastre: 0,
        campo_clave: (99, 0),
        grad: vec![],
        g_tipo: 0,
        g_ang: 90.0,
        g_suave: 0,
        g_sel: 0,
        g_cmp: false,
        g_arr: None,
        img: None,
        img_nueva: false,
        img_k: 6,
        img_pal: vec![],
        img_pin: None,
    };
    e.grad = degradado_inicial(&e.col);
    if let Some(t) = ruta_estado().and_then(|r| std::fs::read_to_string(r).ok()) {
        for l in t.lines() {
            if let Some(h) = l.strip_prefix("color=") {
                if let Some(c) = color::parse(h) {
                    e.col = c;
                    e.hsv = color::color_a_hsv(&c);
                }
            } else if let Some(h) = l.strip_prefix("selector=") {
                e.selector = h.trim().parse::<usize>().unwrap_or(0).min(3);
            } else if let Some(h) = l.strip_prefix("degradado=") {
                let v: Vec<Punto> = h
                    .split(',')
                    .filter_map(|it| {
                        let (hx, ps) = it.split_once(':')?;
                        Some(Punto { color: color::parse(hx)?, pos: ps.parse::<f64>().ok()?.clamp(0.0, 1.0) })
                    })
                    .collect();
                if v.len() >= 2 {
                    e.grad = v;
                }
            } else if let Some(h) = l.strip_prefix("paleta=") {
                for it in h.split(',').take(MAX_PALETA) {
                    let (hx, lk) = it.split_once(':').unwrap_or((it, "0"));
                    if let Some(c) = color::parse(hx) {
                        e.pal.push((c, lk == "1"));
                    }
                }
            }
        }
    }
    e
}

fn degradado_inicial(c: &Color) -> Vec<Punto> {
    let fin = Color { l: (c.l + 0.12).min(0.92), c: c.c, h: (c.h + 70.0) % 360.0, a: 1.0 };
    vec![Punto { color: *c, pos: 0.0 }, Punto { color: fin, pos: 1.0 }]
}

fn guardar() {
    let Some(r) = ruta_estado() else { return };
    let t = estado(|e| {
        format!(
            "color={}\nselector={}\npaleta={}\ndegradado={}\n",
            e.col.hex(),
            e.selector,
            e.pal.iter().map(|(c, l)| format!("{}:{}", c.hex(), if *l { 1 } else { 0 })).collect::<Vec<_>>().join(","),
            e.grad.iter().map(|p| format!("{}:{}", p.color.hex(), color::fx(p.pos, 4))).collect::<Vec<_>>().join(",")
        )
    });
    if let Some(d) = r.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(r, t);
}

// ---------- utilidades ----------
fn rgb(c: &Color) -> slint::Color {
    let [r, g, b] = c.rgb();
    slint::Color::from_rgb_u8(r, g, b)
}
fn muestra(c: &Color, bloqueado: bool) -> Muestra {
    let [r, g, b] = color::color_encima(c);
    Muestra { color: rgb(c), hex: c.hex().into(), texto: slint::Color::from_rgb_u8(r, g, b), bloqueado }
}
fn imagen(bytes: &[u8], lado_x: usize, lado_y: usize) -> slint::Image {
    slint::Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(bytes, lado_x as u32, lado_y as u32))
}
fn nivel(r: f64) -> &'static str {
    if r >= 7.0 { "AAA" } else if r >= 4.5 { "AA" } else if r >= 3.0 { "solo texto grande" } else { "no cumple" }
}
fn linea_contraste(c: &Color, fondo: &Color) -> String {
    let r = color::contraste(c, fondo);
    format!("{} : 1 · {} · APCA {}", format!("{r:.2}").replace('.', ","), nivel(r), color::apca(c, fondo).abs().round())
}

fn derivados(c: &Color) -> Vec<(String, Vec<Color>, bool)> {
    let mut v: Vec<(String, Vec<Color>, bool)> = color::ARMONIAS.iter().map(|(n, o)| (n.to_string(), color::armonia(c, o, Rueda::Oklch), true)).collect();
    v.push(("Escala de claro a oscuro".into(), color::escala_luminosidad(c, 11), true));
    v.push(("Tintes (hacia blanco)".into(), color::tintes(c, 7), true));
    v.push(("Sombras (hacia negro)".into(), color::sombras(c, 7), true));
    v.push(("Tonos (menos color)".into(), color::tonos(c, 7), true));
    v.push(("Más o menos color".into(), color::escala_croma(c, 9), true));
    v.push(("Giro de matiz ±30°".into(), color::escala_tono(c, 9, 60.0), true));
    v
}

// ---------- refresco de la interfaz ----------
fn refrescar() {
    let (col, pal, sel, editando, pantalla, formato, exportar, armonia, repintar) = estado(|e| {
        let clave = match e.selector {
            0 => (0, (e.hsv[0] * 10.0) as i64),
            1 => (1, (e.hsv[0] * 10.0) as i64),
            2 => (2, (e.hsv[2] * 200.0) as i64),
            _ => (3, if e.col.c > 1e-4 { (e.col.h * 10.0) as i64 } else { e.campo_clave.1 }),
        };
        let repintar = clave != e.campo_clave;
        if repintar {
            e.campo_clave = clave;
        }
        (e.col, e.pal.clone(), e.sel, e.editando, e.pantalla, e.formato, e.exportar, e.armonia, repintar)
    });
    ui(|w| {
        w.set_pantalla(pantalla);
        w.set_editando(editando.map(|i| i as i32).unwrap_or(-1));
        let (sel_, hsv) = estado(|e| (e.selector, e.hsv));
        w.set_selector(sel_ as i32);
        w.set_anillo_visible(sel_ == 1);
        w.set_barra_visible(sel_ != 1);
        if repintar {
            let n = LADO_CAMPO;
            let px = match sel_ {
                0 => color::pintar_cuadrado(hsv[0], n),
                1 => color::pintar_triangulo(hsv[0], n),
                2 => color::pintar_rueda(hsv[2], n),
                _ => color::pintar_campo(col.h, n, FONDO_CAMPO),
            };
            w.set_campo(imagen(&px, n, n));
            // la barra de debajo: tonos (cuadrado y OKLCH) o valor (rueda)
            let barra = match sel_ {
                2 => color::pintar_barra_valor(hsv[0], hsv[1], 512, 8),
                0 => color::pintar_barra_hsv(512, 8),
                _ => color::pintar_barra_tono(512, 8),
            };
            w.set_barra_tono(imagen(&barra, 512, 8));
        }
        let (cx, cy, tx) = match sel_ {
            0 => (hsv[1], 1.0 - hsv[2], hsv[0] / 360.0),
            1 => {
                let p = color::punto_en_triangulo(hsv[0], hsv[1], hsv[2]);
                let a = color::punto_en_anillo(hsv[0]);
                w.set_anillo_x(a[0] as f32);
                w.set_anillo_y(a[1] as f32);
                (p[0], p[1], 0.0)
            }
            2 => {
                let p = color::punto_en_rueda(hsv[0], hsv[1]);
                (p[0], p[1], hsv[2])
            }
            _ => {
                let (a, b) = color::posicion_en_campo(&col);
                (a, b, col.h / 360.0)
            }
        };
        w.set_campo_x(cx as f32);
        w.set_campo_y(cy as f32);
        w.set_tono_x(tx as f32);
        w.set_color_actual(rgb(&col));
        let [r, g, b] = color::color_encima(&col);
        w.set_texto_sobre(slint::Color::from_rgb_u8(r, g, b));
        w.set_fuera_srgb(col.fuera_de_srgb());
        let filas: Vec<Fila> = color::formatos(&col).into_iter().map(|(n, v)| Fila { nombre: n.into(), valor: v.into() }).collect();
        w.set_valores(ModelRc::new(VecModel::from(filas)));
        let ds: Vec<Derivado> = derivados(&col)
            .into_iter()
            .map(|(n, cs, a)| Derivado { nombre: n.into(), colores: ModelRc::new(VecModel::from(cs.iter().map(|c| muestra(c, false)).collect::<Vec<_>>())), anadible: a })
            .collect();
        w.set_derivados(ModelRc::new(VecModel::from(ds)));
        w.set_contraste_blanco(linea_contraste(&col, &Color::new(1.0, 0.0, 0.0)).into());
        w.set_contraste_negro(linea_contraste(&col, &Color::new(0.0, 0.0, 0.0)).into());

        w.set_paleta(ModelRc::new(VecModel::from(pal.iter().map(|(c, l)| muestra(c, *l)).collect::<Vec<_>>())));
        w.set_pal_sel(sel.map(|i| i as i32).unwrap_or(-1));
        w.set_armonia_nombre(NOMBRES_ARMONIA[armonia].into());
        w.set_formatos(ModelRc::new(VecModel::from(color::FORMATOS_EXPORTAR.iter().map(|f| SharedString::from(*f)).collect::<Vec<_>>())));
        w.set_formato(formato as i32);
        w.set_exportar_abierto(exportar);
        let cols: Vec<Color> = pal.iter().map(|p| p.0).collect();
        w.set_exportar_texto(color::exportar(color::FORMATOS_EXPORTAR[formato], &cols).into());
    });
    if pantalla == 1 {
        refrescar_vista();
    }
    match pantalla {
        2 => refrescar_grad(),
        3 => refrescar_img(),
        _ => {}
    }
}

fn imagen_rgba(v: &[u8], w: usize, h: usize) -> slint::Image {
    imagen(v, w, h)
}

const ROLES: [&str; 9] = ["Fondo de la página", "Cabecera", "Tarjetas y avisos", "Texto", "Texto suave", "Acento", "Texto del botón", "Detalle", "Bordes"];
const ROLES_USO: [&str; 9] = [
    "Fondo de la página",
    "Barra superior",
    "Fondo de tarjetas, campos y avisos",
    "Títulos y párrafos",
    "Texto secundario y menú",
    "Botón principal, enlaces y botón secundario",
    "Texto sobre el botón principal",
    "Etiquetas y barra del aviso",
    "Líneas y bordes",
];

/// Colores de cada pieza de la página de ejemplo (ya con los cambios a mano) y el reparto base.
fn colores_pagina() -> Option<([Color; 9], color::Roles)> {
    let (pal, oscuro, forzar, ovr) = estado(|e| (e.pal.iter().map(|p| p.0).collect::<Vec<Color>>(), e.pv_oscuro, e.pv_forzar, e.pv_ovr));
    let r = color::asignar_roles(&pal, oscuro, forzar)?;
    let mut c = [r.fondo, r.superficie, r.superficie, r.texto, r.texto2, r.acento, r.sobre_acento, r.acento2, r.borde];
    for i in 0..9 {
        if let Some(x) = ovr[i] {
            c[i] = x;
        }
    }
    // el texto del botón sigue al acento mientras no se haya fijado a mano
    if ovr[6].is_none() {
        let [a, b, d] = color::color_encima(&c[5]);
        c[6] = color::from_srgb(a as f64 / 255.0, b as f64 / 255.0, d as f64 / 255.0);
    }
    Some((c, r))
}

/// Comprobaciones: (nombre, color del texto, color del fondo, mínimo, pieza que se retoca).
fn comprobaciones(c: &[Color; 9]) -> Vec<(&'static str, usize, usize, f64)> {
    let _ = c;
    vec![
        ("Texto sobre el fondo", 3, 0, 4.5),
        ("Texto sobre las tarjetas", 3, 2, 4.5),
        ("Texto suave sobre el fondo", 4, 0, 4.5),
        ("Enlaces y acento sobre el fondo", 5, 0, 4.5),
        ("Texto de los botones", 6, 5, 4.5),
    ]
}

fn refrescar_vista() {
    let (oscuro, vision, abierta, sel, ovr, forzar, pal) = estado(|e| (e.pv_oscuro, e.pv_vision, e.vista, e.pv_sel, e.pv_ovr, e.pv_forzar, e.pal.iter().map(|p| p.0).collect::<Vec<Color>>()));
    ui(|w| w.set_vista_abierta(abierta));
    if !abierta {
        return;
    }
    let Some((c, _)) = colores_pagina() else { return };
    let v = color::VISIONES[vision];
    let sim = |x: &Color| color::simular(x, v);
    let enc = |x: &Color| {
        let [a, b, d] = color::color_encima(x);
        slint::Color::from_rgb_u8(a, b, d)
    };
    let comas = |x: f64| format!("{x:.1}").replace('.', ",");
    let checks: Vec<Chequeo> = comprobaciones(&c)
        .into_iter()
        .map(|(n, f, g, min)| {
            let ratio = color::contraste(&c[f], &c[g]);
            Chequeo { nombre: n.into(), valor: format!("{} : 1", comas(ratio)).into(), ok: ratio >= min, arreglable: true }
        })
        .collect();
    let personal = ovr[sel].is_some() || (sel == 0 && forzar[0].is_some()) || (sel == 3 && forzar[1].is_some()) || (sel == 5 && forzar[2].is_some());
    let _ = pal;
    let hex = c[sel].hex();
    ui(|w| {
        w.set_pv_modo(oscuro as i32);
        w.set_pv_vision(vision as i32);
        w.set_pv_fondo(rgb(&sim(&c[0])));
        w.set_pv_cabecera(rgb(&sim(&c[1])));
        w.set_pv_tarjeta(rgb(&sim(&c[2])));
        w.set_pv_texto(rgb(&sim(&c[3])));
        w.set_pv_texto2(rgb(&sim(&c[4])));
        w.set_pv_acento(rgb(&sim(&c[5])));
        w.set_pv_sobre_acento(rgb(&sim(&c[6])));
        w.set_pv_detalle(rgb(&sim(&c[7])));
        w.set_pv_sobre_detalle(enc(&sim(&c[7])));
        w.set_pv_borde(rgb(&sim(&c[8])));
        w.set_pv_checks(ModelRc::new(VecModel::from(checks)));
        w.set_pv_sel(sel as i32);
        w.set_pv_nombre_rol(ROLES[sel].into());
        w.set_pv_color_rol(rgb(&c[sel]));
        w.set_pv_personal(personal);
        if color::parse(&w.get_pv_hex_texto()).map(|x| x.hex()) != Some(hex.clone()) {
            w.set_pv_hex_texto(hex.clone().into());
        }
    });
}

fn crear_informe() {
    let Some((c, _)) = colores_pagina() else { return };
    let (oscuro, vision, ovr, forzar, pal) = estado(|e| (e.pv_oscuro, e.pv_vision, e.pv_ovr, e.pv_forzar, e.pal.iter().map(|p| p.0).collect::<Vec<Color>>()));
    // captura de la página de ejemplo (se recorta de la captura de la ventana)
    let png = ui(|w| {
        let k = w.window().scale_factor();
        // sin el marcador de la pieza elegida
        let antes = w.get_pv_sel();
        w.set_pv_sel(-1);
        let snap = w.window().take_snapshot().ok();
        w.set_pv_sel(antes);
        let snap = snap?;
        let (x, y, ww, hh) = ((w.get_pv_x() * k) as u32, (w.get_pv_y() * k) as u32, (w.get_pv_w() * k) as u32, (w.get_pv_h() * k) as u32);
        let (iw, ih) = (snap.width(), snap.height());
        if x + ww > iw || y + hh > ih || ww == 0 || hh == 0 {
            return None;
        }
        let mut im = image::RgbaImage::new(ww, hh);
        for j in 0..hh {
            for i in 0..ww {
                let k = (((y + j) * iw + x + i) * 4) as usize;
                let b = snap.as_bytes();
                im.put_pixel(i, j, image::Rgba([b[k], b[k + 1], b[k + 2], 255]));
            }
        }
        let mut out = Vec::new();
        im.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
        Some(out)
    })
    .flatten();
    let origen = |i: usize| -> String {
        if ovr[i].is_some() {
            return "Elegido a mano".into();
        }
        let f = match i { 0 => forzar[0], 3 => forzar[1], 5 => forzar[2], _ => None };
        if f.is_some() { return "Paleta (elegido)".into() }
        match i {
            0 | 3 | 5 => "Paleta (automático)".into(),
            1 | 2 => "Derivado del fondo".into(),
            4 | 8 => "Mezcla de texto y fondo".into(),
            6 => "Blanco o negro según el acento".into(),
            _ => "Paleta (automático)".into(),
        }
    };
    let formato = |x: &Color, n: &str| color::formatos(x).into_iter().find(|f| f.0 == n).map(|f| f.1).unwrap_or_default();
    let piezas = (0..9)
        .map(|i| informe::Pieza { nombre: ROLES[i].into(), uso: ROLES_USO[i].into(), hex: c[i].hex(), rgb: formato(&c[i], "RGB"), oklch: formato(&c[i], "OKLCH"), origen: origen(i) })
        .collect();
    let pruebas = comprobaciones(&c).into_iter().map(|(n, f, g, min)| informe::Prueba { nombre: n.into(), ratio: color::contraste(&c[f], &c[g]), min }).collect();
    let nombres = ["Normal", "Protanopia", "Deuteranopia", "Tritanopia", "Escala de grises"];
    let segs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let datos = informe::Datos {
        fecha: informe::fecha(segs),
        modo: if oscuro { "oscuro" } else { "claro" }.into(),
        vision: nombres[vision].into(),
        png,
        piezas,
        pruebas,
        paleta: pal.iter().map(|x| x.hex()).collect(),
    };
    let html = informe::html(&datos);
    let nombre = format!("Informe-DOColor-{}.html", datos.fecha);
    #[cfg(debug_assertions)]
    if let Some(ruta) = std::env::var_os("DOCOLOR_INFORME") {
        let _ = std::fs::write(ruta, &html);
        return;
    }
    std::thread::spawn(move || {
        let f = rfd::FileDialog::new().set_title("Guardar informe").set_file_name(&nombre).add_filter("Página web", &["html"]).save_file();
        let r = f.map(|p| std::fs::write(&p, html).map(|_| p.display().to_string()).map_err(|e| e.to_string()));
        let _ = slint::invoke_from_event_loop(move || match r {
            Some(Ok(_)) => aviso("Informe guardado"),
            Some(Err(e)) => aviso(&format!("No se pudo guardar: {e}")),
            None => {}
        });
    });
}

fn refrescar_grad() {
    let (grad, tipo, ang, suave, sel, cmp) = estado(|e| (e.grad.clone(), e.g_tipo, e.g_ang, e.g_suave, e.g_sel, e.g_cmp));
    let su = SUAVIZADOS[suave];
    let img = gradiente::pintar(&grad, TIPOS[tipo], ang, su, GW, GH);
    let barra = gradiente::pintar(&grad, Tipo::Lineal, 90.0, su, GW, 26);
    let tiras: Vec<slint::Image> = if cmp {
        SUAVIZADOS.iter().map(|s| imagen_rgba(&gradiente::pintar(&grad, Tipo::Lineal, 90.0, *s, GW, 32), GW, 32)).collect()
    } else {
        vec![]
    };
    let css = gradiente::css(&grad, TIPOS[tipo], ang, su);
    ui(|w| {
        w.set_grad_img(imagen_rgba(&img, GW, GH));
        w.set_grad_barra(imagen_rgba(&barra, GW, 26));
        w.set_grad_tiras(ModelRc::new(VecModel::from(tiras)));
        w.set_grad_tipo(tipo as i32);
        w.set_grad_suave(suave as i32);
        w.set_grad_angulo(ang as f32);
        w.set_grad_css(css.into());
        w.set_grad_comparar(cmp);
        let pts: Vec<PuntoG> = grad.iter().enumerate().map(|(i, p)| PuntoG { x: p.pos as f32, color: rgb(&p.color), sel: i == sel }).collect();
        w.set_puntos(ModelRc::new(VecModel::from(pts)));
        if let Some(p) = grad.get(sel) {
            w.set_grad_hay_sel(true);
            w.set_grad_sel_color(rgb(&p.color));
            w.set_grad_hex_texto(p.color.hex().into());
            w.set_grad_sel_pos((p.pos * 100.0).round() as i32);
        } else {
            w.set_grad_hay_sel(false);
        }
    });
}

fn refrescar_img() {
    let (hay, dims, k, pal, nueva) = estado(|e| {
        let n = e.img_nueva;
        e.img_nueva = false;
        (e.img.is_some(), e.img.as_ref().map(|i| (i.w, i.h)).unwrap_or((0, 0)), e.img_k, e.img_pal.clone(), n)
    });
    if nueva {
        let im = estado(|e| e.img.as_ref().map(|i| imagen_rgba(&i.rgba, i.w as usize, i.h as usize)));
        ui(|w| {
            if let Some(im) = im {
                w.set_img_imagen(im);
            }
        });
    }
    let pin = estado(|e| e.img_pin);
    ui(|w| {
        w.set_img_hay(hay);
        w.set_img_w(dims.0 as i32);
        w.set_img_h(dims.1 as i32);
        w.set_img_k(k as i32);
        w.set_img_paleta(ModelRc::new(VecModel::from(pal.iter().map(|(c, _)| muestra(c, false)).collect::<Vec<_>>())));
        w.set_img_porcentajes(ModelRc::new(VecModel::from(pal.iter().map(|(_, f)| SharedString::from(format!("{} %", (f * 100.0).round() as i32))).collect::<Vec<_>>())));
        match pin {
            Some(c) => {
                w.set_img_pin_color(rgb(&c));
                w.set_img_pin_hex(c.hex().into());
            }
            None => w.set_img_pin_hex("".into()),
        }
    });
}

fn refrescar_sin_hex_y_texto() {
    refrescar();
    let h = estado(|e| e.col.hex());
    ui(|w| w.set_hex_texto(h.into()));
}

fn aviso(t: &str) {
    ui(|w| w.set_aviso(t.into()));
    AVISO.with(|a| {
        a.start(slint::TimerMode::SingleShot, Duration::from_millis(1800), || {
            ui(|w| w.set_aviso("".into()));
        })
    });
}

fn copiar(t: &str) {
    crate::portapapeles::copiar(t);
    let corto: String = t.chars().take(28).collect();
    aviso(&format!("Copiado: {corto}"));
}

/// Cambia el color actual. Si se está editando un color de la paleta, ese color lo sigue.
fn poner_color(c: Color) {
    estado(|e| {
        e.col = c;
        // el tono y la saturación no cambian si el color es gris o negro (no tienen)
        let [h, sat, v] = color::color_a_hsv(&c);
        e.hsv = [if sat < 1e-3 || v < 1e-3 { e.hsv[0] } else { h }, if v < 1e-3 { e.hsv[1] } else { sat }, v];
        if let Some(i) = e.editando {
            if let Some(p) = e.pal.get_mut(i) {
                p.0 = c;
            }
        }
    });
}

/// Cambia el color desde un selector HSV: se guarda el HSV tal cual para que el tono no salte en grises.
fn poner_hsv(h: f64, sat: f64, v: f64) {
    let c = color::hsv_a_color(h, sat, v);
    poner_color(c);
    estado(|e| e.hsv = [h.rem_euclid(360.0), sat.clamp(0.0, 1.0), v.clamp(0.0, 1.0)]);
}

fn añadir(cs: &[Color]) -> usize {
    let n = estado(|e| {
        let mut n = 0;
        for c in cs {
            if e.pal.len() < MAX_PALETA {
                e.pal.push((*c, false));
                n += 1;
            }
        }
        n
    });
    n
}

// ---------- pantalla Paleta ----------
fn generar() {
    estado(|e| {
        if e.pal.is_empty() {
            for _ in 0..5 {
                e.pal.push((Color::new(0.5, 0.0, 0.0), false));
            }
        }
        let base = e.pal.iter().find(|p| p.1).map(|p| p.0.h);
        let n = e.pal.len();
        let arm = if e.armonia == 0 { None } else { Some(e.armonia - 1) };
        let nuevos = color::paleta_aleatoria(&mut e.azar, base, n, arm);
        for (i, c) in nuevos.into_iter().enumerate() {
            if !e.pal[i].1 {
                e.pal[i].0 = c;
            }
        }
        if let Some(i) = e.editando {
            if let Some(p) = e.pal.get(i) {
                e.col = p.0;
            }
        }
    });
    refrescar();
    guardar();
}

fn cuentagotas_a(destino: fn(Option<[u8; 3]>)) {
    // se oculta el editor para que no salga en la captura
    ui(|w| {
        let _ = w.hide();
    });
    crate::picker::iniciar_para(destino);
}

fn volver_del_cuentagotas() {
    ui(|w| {
        let _ = w.show();
    });
    if ui(|_| ()).is_none() {
        abrir();
    }
}

fn repartidos(cs: &[Color]) -> Vec<Punto> {
    let n = cs.len();
    cs.iter().enumerate().map(|(i, c)| Punto { color: *c, pos: if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 } }).collect()
}

fn refrescar_grad_sin_texto() {
    // al escribir un HEX no se reescribe el texto que está tecleando la persona
    let t = ui(|w| w.get_grad_hex_texto());
    refrescar_grad();
    if let Some(t) = t {
        ui(|w| w.set_grad_hex_texto(t));
    }
}

fn pixel_de(img: Option<&Img>, fx: f32, fy: f32) -> Option<Color> {
    let i = img?;
    if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) {
        return None;
    }
    let (x, y) = ((fx * i.w as f32) as usize, (fy * i.h as f32) as usize);
    let o = (y * i.w as usize + x) * 4;
    let p = i.rgba.get(o..o + 3)?;
    Some(color::from_srgb(p[0] as f64 / 255.0, p[1] as f64 / 255.0, p[2] as f64 / 255.0))
}

fn extraer() {
    estado(|e| {
        if let Some(i) = &e.img {
            e.img_pal = color::extraer_paleta(&i.rgba, e.img_k);
        }
    });
}

fn poner_imagen(i: Img) {
    estado(|e| {
        e.img = Some(i);
        e.img_nueva = true;
        e.img_pin = None;
        e.pantalla = 3;
    });
    extraer();
    refrescar();
}

fn al_cargar_imagen(r: Option<Result<Img, String>>) {
    match r {
        Some(Ok(i)) => poner_imagen(i),
        Some(Err(e)) => aviso(&e),
        None => {}
    }
}

fn pegar_imagen_silencioso() -> bool {
    match imagen::desde_portapapeles() {
        Some(i) => {
            poner_imagen(i);
            true
        }
        None => false,
    }
}

fn pegar_imagen() {
    if !pegar_imagen_silencioso() {
        aviso("No hay ninguna imagen en el portapapeles");
    }
}

fn al_elegir_para_degradado(r: Option<[u8; 3]>) {
    if let Some([rr, g, b]) = r {
        let c = color::from_srgb(rr as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        estado(|e| {
            let i = e.g_sel;
            if let Some(p) = e.grad.get_mut(i) {
                p.color = c;
            }
        });
        guardar();
    }
    volver_del_cuentagotas();
    refrescar();
}

/// Abre una imagen desde la línea de órdenes (`--imagen ruta`).
pub fn abrir_imagen(ruta: &str) {
    abrir();
    match imagen::desde_ruta(std::path::Path::new(ruta)) {
        Ok(i) => poner_imagen(i),
        Err(e) => aviso(&e),
    }
}

fn al_elegir_color(r: Option<[u8; 3]>) {
    if let Some([rr, g, b]) = r {
        poner_color(color::from_srgb(rr as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0));
        guardar();
    }
    volver_del_cuentagotas();
    refrescar_sin_hex_y_texto();
    if let Some([rr, g, b]) = r {
        aviso(&format!("Color tomado: #{rr:02x}{g:02x}{b:02x}"));
    }
}

fn al_elegir_para_pieza(r: Option<[u8; 3]>) {
    if let Some([rr, g, b]) = r {
        let c = color::from_srgb(rr as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        estado(|e| {
            let i = e.pv_sel;
            e.pv_ovr[i] = Some(c);
        });
    }
    volver_del_cuentagotas();
    refrescar();
}

fn al_elegir_para_paleta(r: Option<[u8; 3]>) {
    if let Some([rr, g, b]) = r {
        let c = color::from_srgb(rr as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        if añadir(&[c]) == 0 {
            aviso("La paleta ya tiene 12 colores");
        }
        guardar();
    }
    volver_del_cuentagotas();
    refrescar();
}

/// Arrastre dentro del campo, según el selector elegido.
fn mover_campo(x: f64, y: f64) {
    let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
    let (sel, hsv, arr) = estado(|e| (e.selector, e.hsv, e.arrastre));
    match sel {
        0 => poner_hsv(hsv[0], x, 1.0 - y),
        1 => {
            if arr == 1 {
                poner_hsv(color::tono_en_punto([x, y]), hsv[1], hsv[2]);
            } else {
                let [s, v] = color::sv_en_triangulo(hsv[0], [x, y]);
                poner_hsv(hsv[0], s, v);
            }
        }
        2 => {
            let [h, s] = color::hs_en_rueda([x, y]);
            poner_hsv(h, s, hsv[2]);
        }
        _ => {
            let mut c = estado(|e| e.col);
            c.c = x * color::CROMA_CAMPO;
            c.l = 1.0 - y;
            poner_color(c);
        }
    }
    refrescar_sin_hex_y_texto();
}

// ---------- conexión de la ventana ----------
fn conectar(w: &EditorWindow) {
    w.on_copiar(|t| copiar(&t));
    w.on_cuentagotas(|| cuentagotas_a(al_elegir_color));
    w.on_selector_elegir(|i| {
        estado(|e| {
            e.selector = (i as usize).min(3);
            e.campo_clave = (99, 0);
        });
        refrescar();
        guardar();
    });
    w.on_campo_pulsar(|x, y| {
        // en el triángulo, lo que se arrastra depende de dónde se pulse: anillo (tono) o triángulo
        let region = estado(|e| {
            if e.selector == 1 {
                let d = ((x as f64 - 0.5).powi(2) + (y as f64 - 0.5).powi(2)).sqrt();
                if d >= color::triangulo(e.hsv[0]).r_int { 1 } else { 2 }
            } else {
                0
            }
        });
        estado(|e| e.arrastre = region);
        mover_campo(x as f64, y as f64);
    });
    w.on_campo_mover(|x, y| mover_campo(x as f64, y as f64));
    w.on_tono_mover(|x| {
        let x = x.clamp(0.0, 1.0) as f64;
        let (sel, hsv) = estado(|e| (e.selector, e.hsv));
        match sel {
            2 => poner_hsv(hsv[0], hsv[1], x),
            3 => {
                let mut c = estado(|e| e.col);
                c.h = x * 360.0;
                poner_color(c);
            }
            _ => poner_hsv(x * 360.0, hsv[1], hsv[2]),
        }
        refrescar_sin_hex_y_texto();
    });
    w.on_hex_editado(|t| {
        if let Some(c) = color::parse(&t) {
            poner_color(c);
            refrescar(); // el texto que escribe la persona no se reescribe
        }
    });
    w.on_derivado_elegir(|i, j| {
        let c = estado(|e| e.col);
        if let Some(cs) = derivados(&c).get(i as usize).map(|d| d.1.clone()) {
            if let Some(n) = cs.get(j as usize) {
                poner_color(*n);
                refrescar_sin_hex_y_texto();
            }
        }
    });
    w.on_derivado_anadir(|i| {
        let c = estado(|e| e.col);
        if let Some(cs) = derivados(&c).get(i as usize).map(|d| d.1.clone()) {
            let n = añadir(&cs);
            guardar();
            refrescar();
            aviso(&if n == 0 { "La paleta ya tiene 12 colores".to_string() } else { format!("Añadidos {n} colores a la paleta") });
        }
    });
    w.on_anadir_actual(|| {
        let c = estado(|e| e.col);
        let n = añadir(&[c]);
        guardar();
        refrescar();
        aviso(if n == 0 { "La paleta ya tiene 12 colores" } else { "Color añadido a la paleta" });
    });
    w.on_terminar_edicion(|| {
        estado(|e| e.editando = None);
        refrescar();
    });

    w.on_ir(|p| {
        estado(|e| e.pantalla = p);
        if p == 1 && estado(|e| e.pal.is_empty()) {
            generar(); // como Coolors: la paleta nunca se ve vacía al entrar
        } else {
            refrescar();
        }
    });

    // Degradado
    w.on_g_tipo(|i| {
        estado(|e| e.g_tipo = i as usize);
        refrescar();
    });
    w.on_g_suave(|i| {
        estado(|e| e.g_suave = i as usize);
        guardar();
        refrescar();
    });
    w.on_g_angulo(|x| {
        estado(|e| e.g_ang = (x.clamp(0.0, 1.0) as f64 * 360.0).round());
        refrescar();
    });
    w.on_g_down(|x| {
        estado(|e| {
            let x = x as f64;
            let cerca = e.grad.iter().enumerate().map(|(i, p)| (i, (p.pos - x).abs() * GW as f64)).filter(|(_, d)| *d < 16.0).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            e.g_arr = cerca.map(|(i, _)| i);
            if let Some(i) = e.g_arr {
                e.g_sel = i;
            }
        });
        refrescar();
    });
    w.on_g_drag(|x| {
        estado(|e| {
            if let Some(i) = e.g_arr {
                if let Some(p) = e.grad.get_mut(i) {
                    p.pos = (x as f64).clamp(0.0, 1.0);
                }
            }
        });
        refrescar();
    });
    w.on_g_doble(|x| {
        let x = (x as f64).clamp(0.0, 1.0);
        estado(|e| {
            let su = SUAVIZADOS[e.g_suave];
            let c = gradiente::muestrear(&gradiente::ordenados(&e.grad), x, su);
            e.grad.push(Punto { color: c, pos: x });
            e.g_sel = e.grad.len() - 1;
        });
        guardar();
        refrescar();
    });
    w.on_g_hex(|t| {
        if let Some(c) = color::parse(&t) {
            estado(|e| {
                let i = e.g_sel;
                if let Some(p) = e.grad.get_mut(i) {
                    p.color = c;
                }
            });
            refrescar_grad_sin_texto();
        }
    });
    w.on_g_quitar(|| {
        estado(|e| {
            if e.grad.len() > 2 {
                let i = e.g_sel;
                e.grad.remove(i);
                e.g_sel = 0;
            }
        });
        if estado(|e| e.grad.len()) <= 2 {
            aviso("Un degradado necesita al menos dos puntos");
        }
        guardar();
        refrescar();
    });
    w.on_g_color_editor(|| {
        estado(|e| {
            let (c, i) = (e.col, e.g_sel);
            if let Some(p) = e.grad.get_mut(i) {
                p.color = c;
            }
        });
        guardar();
        refrescar();
    });
    w.on_g_cuentagotas(|| cuentagotas_a(al_elegir_para_degradado));
    w.on_g_invertir(|| {
        estado(|e| e.grad.iter_mut().for_each(|p| p.pos = 1.0 - p.pos));
        guardar();
        refrescar();
    });
    w.on_g_repartir(|| {
        estado(|e| {
            let sel_color = e.grad.get(e.g_sel).map(|p| p.color.hex());
            e.grad = gradiente::ordenados(&e.grad);
            let n = e.grad.len();
            for (i, p) in e.grad.iter_mut().enumerate() {
                p.pos = i as f64 / (n - 1) as f64;
            }
            e.g_sel = sel_color.and_then(|h| e.grad.iter().position(|p| p.color.hex() == h)).unwrap_or(0);
        });
        guardar();
        refrescar();
    });
    w.on_g_de_paleta(|| {
        let pal: Vec<Color> = estado(|e| e.pal.iter().map(|p| p.0).collect());
        if pal.len() < 2 {
            aviso("La paleta necesita al menos 2 colores");
            return;
        }
        estado(|e| e.grad = repartidos(&pal));
        estado(|e| e.g_sel = 0);
        guardar();
        refrescar();
    });
    w.on_g_a_paleta(|| {
        let cs: Vec<Color> = estado(|e| gradiente::ordenados(&e.grad).iter().map(|p| p.color).collect());
        let n = añadir(&cs);
        guardar();
        refrescar();
        aviso(&if n == 0 { "La paleta ya tiene 12 colores".to_string() } else { format!("Añadidos {n} colores a la paleta") });
    });
    w.on_g_comparar(|| {
        estado(|e| e.g_cmp = !e.g_cmp);
        refrescar();
    });
    w.on_g_copiar_imagen(|| {
        let (g, t, a, s) = estado(|e| (e.grad.clone(), e.g_tipo, e.g_ang, e.g_suave));
        let (cw, ch) = (1200, 450);
        let px = gradiente::pintar(&g, TIPOS[t], a, SUAVIZADOS[s], cw, ch);
        crate::portapapeles::copiar_imagen(cw, ch, &px);
        aviso("Imagen del degradado copiada");
    });

    // Imagen
    w.on_i_abrir(|| imagen::elegir_archivo(al_cargar_imagen));
    w.on_i_pegar(|| pegar_imagen());
    w.on_pegar(|| {
        // Ctrl+V: una imagen va a Imagen; si no, se leen colores de texto para la paleta
        if !pegar_imagen_silencioso() {
            ui(|w| w.invoke_pal_pegar());
        }
    });
    w.on_i_mover(|fx, fy| {
        let c = estado(|e| pixel_de(e.img.as_ref(), fx, fy));
        if let Some(c) = c {
            ui(|w| {
                w.set_img_hover_color(rgb(&c));
                w.set_img_hover_hex(c.hex().into());
            });
        }
    });
    w.on_i_clic(|fx, fy| {
        let c = estado(|e| pixel_de(e.img.as_ref(), fx, fy));
        if let Some(c) = c {
            estado(|e| e.img_pin = Some(c));
            refrescar_img();
        }
    });
    w.on_i_k(|d| {
        estado(|e| {
            e.img_k = (e.img_k as i32 + d).clamp(2, 12) as usize;
        });
        extraer();
        refrescar_img();
    });
    w.on_i_a_paleta(|| {
        let cs: Vec<Color> = estado(|e| e.img_pal.iter().map(|p| p.0).collect());
        estado(|e| {
            e.pal = cs.iter().take(MAX_PALETA).map(|c| (*c, false)).collect();
            e.sel = None;
            e.editando = None;
            e.pantalla = 1;
        });
        guardar();
        refrescar();
        aviso("Paleta de la imagen enviada");
    });
    w.on_i_a_degradado(|| {
        let mut cs: Vec<Color> = estado(|e| e.img_pal.iter().map(|p| p.0).collect());
        if cs.len() < 2 {
            return;
        }
        cs.sort_by(|a, b| b.l.partial_cmp(&a.l).unwrap());
        estado(|e| {
            e.grad = repartidos(&cs);
            e.g_sel = 0;
            e.pantalla = 2;
        });
        guardar();
        refrescar();
    });
    w.on_i_usar_pin(|| {
        if let Some(c) = estado(|e| e.img_pin) {
            poner_color(c);
            estado(|e| e.pantalla = 0);
            guardar();
            refrescar_sin_hex_y_texto();
        }
    });
    w.on_i_pin_a_paleta(|| {
        if let Some(c) = estado(|e| e.img_pin) {
            let n = añadir(&[c]);
            guardar();
            aviso(if n == 0 { "La paleta ya tiene 12 colores" } else { "Color añadido a la paleta" });
        }
    });

    // Paleta
    w.on_generar(|| generar());
    w.on_pal_seleccionar(|i| {
        estado(|e| e.sel = Some(i as usize));
        refrescar();
    });
    w.on_pal_bloquear(|i| {
        estado(|e| {
            if let Some(p) = e.pal.get_mut(i as usize) {
                p.1 = !p.1;
            }
        });
        guardar();
        refrescar();
    });
    w.on_pal_quitar(|i| {
        estado(|e| {
            let i = i as usize;
            if i < e.pal.len() {
                e.pal.remove(i);
                e.sel = None;
                e.editando = match e.editando {
                    Some(k) if k == i => None,
                    Some(k) if k > i => Some(k - 1),
                    o => o,
                };
            }
        });
        guardar();
        refrescar();
    });
    w.on_pal_editar(|i| {
        estado(|e| {
            if let Some(p) = e.pal.get(i as usize) {
                e.col = p.0;
                e.editando = Some(i as usize);
                e.sel = Some(i as usize);
                e.pantalla = 0;
            }
        });
        refrescar_sin_hex_y_texto();
    });
    w.on_pal_mas(|| {
        estado(|e| {
            if e.pal.len() < MAX_PALETA {
                let c = e.pal.last().map(|p| p.0).unwrap_or(e.col);
                e.pal.push((color::mezclar(&c, &Color::new(0.9, 0.05, c.h), 0.4), false));
            }
        });
        generar();
    });
    w.on_pal_menos(|| {
        estado(|e| {
            if e.pal.len() > 1 {
                e.pal.pop();
                e.sel = None;
                if let Some(k) = e.editando {
                    if k >= e.pal.len() {
                        e.editando = None;
                    }
                }
            }
        });
        guardar();
        refrescar();
    });
    w.on_pal_armonia(|| {
        estado(|e| e.armonia = (e.armonia + 1) % NOMBRES_ARMONIA.len());
        refrescar();
    });
    w.on_pal_pegar(|| {
        let cs = crate::portapapeles::leer().map(|t| color::importar_texto(&t)).unwrap_or_default();
        if cs.is_empty() {
            aviso("No hay colores en el portapapeles");
            return;
        }
        let n = cs.len().min(MAX_PALETA);
        estado(|e| {
            e.pal = cs.into_iter().take(MAX_PALETA).map(|c| (c, false)).collect();
            e.sel = None;
            e.editando = None;
        });
        guardar();
        refrescar();
        aviso(&format!("Paleta importada: {n} colores"));
    });
    w.on_pal_cuentagotas(|| cuentagotas_a(al_elegir_para_paleta));
    w.on_exportar_alternar(|| {
        estado(|e| {
            e.exportar = !e.exportar;
            if e.exportar {
                e.vista = false;
            }
        });
        refrescar();
    });
    w.on_vista_alternar(|| {
        estado(|e| {
            e.vista = !e.vista;
            if e.vista {
                e.exportar = false;
            }
        });
        refrescar();
    });
    w.on_pv_modo_elegir(|i| {
        estado(|e| e.pv_oscuro = i == 1);
        refrescar();
    });
    w.on_pv_vision_elegir(|i| {
        estado(|e| e.pv_vision = i as usize);
        refrescar();
    });
    w.on_pv_rol(|i| {
        estado(|e| e.pv_sel = (i as usize).min(8));
        ui(|w| w.set_pv_hex_texto("".into()));
        refrescar();
    });
    w.on_pv_paleta(|i| {
        let i = i as usize;
        estado(|e| {
            let Some(c) = e.pal.get(i).map(|p| p.0) else { return };
            let r = e.pv_sel;
            match r {
                0 => { e.pv_forzar[0] = Some(i); e.pv_ovr[0] = None; }
                3 => { e.pv_forzar[1] = Some(i); e.pv_ovr[3] = None; }
                5 => { e.pv_forzar[2] = Some(i); e.pv_ovr[5] = None; }
                _ => e.pv_ovr[r] = Some(c),
            }
        });
        ui(|w| w.set_pv_hex_texto("".into()));
        refrescar();
    });
    w.on_pv_hex(|t| {
        if let Some(c) = color::parse(&t) {
            estado(|e| {
                let r = e.pv_sel;
                e.pv_ovr[r] = Some(c);
            });
            refrescar();
        }
    });
    w.on_pv_auto(|| {
        estado(|e| {
            let r = e.pv_sel;
            e.pv_ovr[r] = None;
            match r {
                0 => e.pv_forzar[0] = None,
                3 => e.pv_forzar[1] = None,
                5 => e.pv_forzar[2] = None,
                _ => {}
            }
        });
        ui(|w| w.set_pv_hex_texto("".into()));
        refrescar();
    });
    w.on_pv_cuentagotas(|| cuentagotas_a(al_elegir_para_pieza));
    w.on_pv_informe(|| crear_informe());
    w.on_pv_arreglar(|i| {
        let Some((c, r)) = colores_pagina() else { return };
        let Some((_, f, g, min)) = comprobaciones(&c).get(i as usize).copied() else { return };
        let nuevo = color::arreglar_contraste(&c[f], &c[g], min);
        let (ovr, forzar) = estado(|e| (e.pv_ovr[f], e.pv_forzar));
        // un color de la paleta se retoca en la paleta; si se eligió a mano, solo ese ajuste
        let pal_idx = match f {
            3 if ovr.is_none() => Some(forzar[1].unwrap_or(r.idx[1])),
            5 if ovr.is_none() => Some(forzar[2].unwrap_or(r.idx[2])),
            _ => None,
        };
        match pal_idx {
            Some(pi) => estado(|e| {
                if let Some(x) = e.pal.get_mut(pi) {
                    x.0 = nuevo;
                }
            }),
            None => estado(|e| e.pv_ovr[f] = Some(nuevo)),
        }
        guardar();
        refrescar();
        aviso("Color ajustado para que se lea bien");
    });
    w.on_exportar_formato(|i| {
        estado(|e| e.formato = i as usize);
        refrescar();
    });
}

/// Abre el editor (o lo trae al frente si ya estaba abierto).
pub fn abrir() {
    if let Some(w) = VENTANA.with(|v| v.borrow().as_ref().map(|w| w.clone_strong())) {
        let _ = w.show();
        return;
    }
    let w = EditorWindow::new().expect("ventana del editor");
    w.set_barra_tono(imagen(&color::pintar_barra_tono(512, 8), 512, 8));
    conectar(&w);
    // al cerrar la ventana se libera: el editor no gasta memoria mientras no se usa
    w.window().on_close_requested(|| {
        let _ = slint::invoke_from_event_loop(|| {
            VENTANA.with(|v| *v.borrow_mut() = None);
            estado(|e| {
                e.img = None;
                e.img_pal.clear();
                e.img_pin = None;
            });
            #[cfg(target_os = "linux")]
            unsafe {
                libc::malloc_trim(0);
            }
        });
        slint::CloseRequestResponse::HideWindow
    });
    VENTANA.with(|v| *v.borrow_mut() = Some(w));
    estado(|e| e.tono_pintado = -1.0);
    refrescar_sin_hex_y_texto();
    ui(|w| {
        let _ = w.show();
    });
}

#[allow(dead_code)]
fn _silenciar() {
    let _ = Espacio::Srgb;
    let _ = ui(|w| w.get_paleta().row_count());
}
