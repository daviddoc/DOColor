// Ventana del editor: estado, pantallas Color y Paleta, y su enlace con la interfaz Slint.
use crate::color::{self, Azar, Color, Espacio, Rueda};
use crate::{Derivado, EditorWindow, Fila, Muestra};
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
    armonia: usize, // 0 = automática
    azar: Azar,
    tono_pintado: f64,
}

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
        armonia: 0,
        azar: Azar::de_reloj(),
        tono_pintado: -1.0,
    };
    if let Some(t) = ruta_estado().and_then(|r| std::fs::read_to_string(r).ok()) {
        for l in t.lines() {
            if let Some(h) = l.strip_prefix("color=") {
                if let Some(c) = color::parse(h) {
                    e.col = c;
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

fn guardar() {
    let Some(r) = ruta_estado() else { return };
    let t = estado(|e| {
        format!(
            "color={}\npaleta={}\n",
            e.col.hex(),
            e.pal.iter().map(|(c, l)| format!("{}:{}", c.hex(), if *l { 1 } else { 0 })).collect::<Vec<_>>().join(",")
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
        let repintar = (e.tono_pintado - e.col.h).abs() > 0.05 && e.col.c > 1e-4 || e.tono_pintado < 0.0;
        if repintar {
            e.tono_pintado = e.col.h;
        }
        (e.col, e.pal.clone(), e.sel, e.editando, e.pantalla, e.formato, e.exportar, e.armonia, repintar)
    });
    ui(|w| {
        w.set_pantalla(pantalla);
        w.set_editando(editando.map(|i| i as i32).unwrap_or(-1));
        if repintar {
            w.set_campo(imagen(&color::pintar_campo(col.h, LADO_CAMPO, FONDO_CAMPO), LADO_CAMPO, LADO_CAMPO));
        }
        let (cx, cy) = color::posicion_en_campo(&col);
        w.set_campo_x(cx as f32);
        w.set_campo_y(cy as f32);
        w.set_tono_x((col.h / 360.0) as f32);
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
        if let Some(i) = e.editando {
            if let Some(p) = e.pal.get_mut(i) {
                p.0 = c;
            }
        }
    });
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

// ---------- conexión de la ventana ----------
fn conectar(w: &EditorWindow) {
    w.on_copiar(|t| copiar(&t));
    w.on_cuentagotas(|| cuentagotas_a(al_elegir_color));
    w.on_campo_mover(|x, y| {
        let (x, y) = (x.clamp(0.0, 1.0) as f64, y.clamp(0.0, 1.0) as f64);
        let mut c = estado(|e| e.col);
        c.c = x * color::CROMA_CAMPO;
        c.l = 1.0 - y;
        poner_color(c);
        refrescar_sin_hex_y_texto();
    });
    w.on_tono_mover(|x| {
        let mut c = estado(|e| e.col);
        c.h = (x.clamp(0.0, 1.0) as f64) * 360.0;
        poner_color(c);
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
        estado(|e| e.exportar = !e.exportar);
        refrescar();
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
