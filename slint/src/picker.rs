// Cuentagotas con lupa: una ventana a pantalla completa por monitor, con la captura de ese monitor.
// Solo se ve la lupa de la pantalla donde está el puntero.
use crate::capture::{self, Captured, Mon};
use crate::PickerWindow;
use slint::winit_030::winit::monitor::MonitorHandle;
use slint::winit_030::winit::window::Fullscreen;
use slint::winit_030::WinitWindowAccessor;
use slint::{Color, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Pantalla {
    ui: PickerWindow,
    buf: SharedPixelBuffer<Rgba8Pixel>,
    px: Cell<i32>,
    py: Cell<i32>,
}

thread_local! {
    static OCUPADO: Cell<bool> = const { Cell::new(false) };
    static SESION: RefCell<Vec<Rc<Pantalla>>> = const { RefCell::new(Vec::new()) };
    static ACTIVA: Cell<usize> = const { Cell::new(0) };
    static CUADRICULA: Cell<i32> = const { Cell::new(15) };
    /// Si hay destino, el color elegido (o None si se cancela) va allí en vez de al portapapeles.
    /// Monitores en los que se crearán, por orden, las próximas ventanas de lupa (se piden ya al crearlas: en Wayland
    /// pedirlo después no siempre lo respeta el compositor y todas acababan en la misma pantalla).
    static COLA_MONITORES: RefCell<std::collections::VecDeque<MonitorHandle>> = const { RefCell::new(std::collections::VecDeque::new()) };
    static DESTINO: Cell<Option<fn(Option<[u8; 3]>)>> = const { Cell::new(None) };
}

/// Gancho de creación de ventanas: la siguiente ventana de lupa nace a pantalla completa en su monitor.
pub fn atributos_ventana(a: slint::winit_030::winit::window::WindowAttributes) -> slint::winit_030::winit::window::WindowAttributes {
    // icono de la ventana (X11 y Windows; en Wayland lo pone el .desktop)
    let a = match capture::decode_png(include_bytes!("../../icons/desktop/icon-64.png")).ok().and_then(|d| slint::winit_030::winit::window::Icon::from_rgba(d.rgba, d.w, d.h).ok()) {
        Some(i) => a.with_window_icon(Some(i)),
        None => a,
    };
    match COLA_MONITORES.with(|c| c.borrow_mut().pop_front()) {
        Some(m) => a.with_fullscreen(Some(Fullscreen::Borderless(Some(m)))),
        None => a,
    }
}

/// Cuentagotas cuyo resultado recoge `destino` (el editor).
pub fn iniciar_para(destino: fn(Option<[u8; 3]>)) {
    if OCUPADO.get() {
        return;
    }
    DESTINO.set(Some(destino));
    iniciar();
}

pub fn iniciar() {
    if OCUPADO.get() {
        return;
    }
    OCUPADO.set(true);
    std::thread::spawn(|| {
        let r = capture::capture();
        let _ = slint::invoke_from_event_loop(move || al_capturar(r));
    });
}

fn al_capturar(r: Result<Captured, String>) {
    match r {
        Err(e) => {
            OCUPADO.set(false);
            if let Some(d) = DESTINO.take() {
                d(None);
            }
            eprintln!("DOColor: {e}");
            crate::toast::mostrar("No se pudo capturar", &e.chars().take(60).collect::<String>(), Color::from_rgb_u8(220, 38, 38), 5000);
        }
        Ok(c) => abrir(c),
    }
}

fn buffer(w: u32, h: u32, rgba: &[u8]) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    b.make_mut_bytes().copy_from_slice(rgba);
    b
}

fn a_pantallas(c: Captured, mons: &[(MonitorHandle, [i32; 4])]) -> Vec<(usize, SharedPixelBuffer<Rgba8Pixel>)> {
    let rects: Vec<[i32; 4]> = mons.iter().map(|m| m.1).collect();
    match c {
        Captured::Desktop(d) => capture::split_by_monitors(d.w, d.h, &rects)
            .into_iter()
            .enumerate()
            .map(|(i, r)| (i, buffer(r[2], r[3], &capture::crop(&d, r))))
            .collect(),
        Captured::Monitors(v) => {
            // cada captura va a un monitor distinto: primero por nombre de salida y,
            // lo que no case, al monitor libre de tamaño más parecido (o, si empatan, por orden de posición)
            let mut libres: Vec<usize> = (0..rects.len()).collect();
            libres.sort_by_key(|&i| (rects[i][0], rects[i][1]));
            let mut hechos: Vec<(usize, Mon)> = Vec::new();
            let mut sin_pareja: Vec<Mon> = Vec::new();
            for m in v {
                let por_nombre = m.nombre.as_ref().and_then(|n| libres.iter().position(|&i| mons[i].0.name().as_deref() == Some(n.as_str())));
                match por_nombre {
                    Some(k) => hechos.push((libres.remove(k), m)),
                    None => sin_pareja.push(m),
                }
            }
            for m in sin_pareja {
                let k = if m.nombre.is_some() {
                    libres
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, &i)| ((rects[i][2] as i64 * rects[i][3] as i64) - (m.w as i64 * m.h as i64)).abs())
                        .map(|(k, _)| k)
                } else {
                    libres
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, &i)| (rects[i][0] - m.rect[0]).abs() + (rects[i][1] - m.rect[1]).abs())
                        .map(|(k, _)| k)
                };
                if let Some(k) = k {
                    hechos.push((libres.remove(k), m));
                }
            }
            hechos.into_iter().map(|(i, Mon { w, h, rgba, .. })| (i, buffer(w, h, &rgba))).collect()
        }
    }
}

fn abrir(c: Captured) {
    // la primera ventana sirve también para saber qué monitores hay; el sistema tarda un instante en crearla
    let primera = PickerWindow::new().expect("ventana de lupa");
    primera.window().set_fullscreen(true);
    let _ = primera.show();
    esperar_ventana(c, primera, 0);
}

/// El sistema crea la ventana de forma asíncrona: se reintenta hasta que exista (máx. ~2 s).
fn esperar_ventana(c: Captured, primera: PickerWindow, intento: u32) {
    let lista = primera.window().with_winit_window(|w| w.available_monitors().count()).unwrap_or(0) > 0;
    if lista || intento >= 80 {
        continuar(c, primera);
    } else {
        slint::Timer::single_shot(std::time::Duration::from_millis(25), move || esperar_ventana(c, primera, intento + 1));
    }
}

fn continuar(c: Captured, primera: PickerWindow) {
    let mons: Vec<(MonitorHandle, [i32; 4])> = primera
        .window()
        .with_winit_window(|w| {
            w.available_monitors()
                .map(|m| {
                    let (p, s) = (m.position(), m.size());
                    let r = [p.x, p.y, s.width as i32, s.height as i32];
                    (m, r)
                })
                .collect()
        })
        .unwrap_or_default();
    let pantallas = a_pantallas(c, &mons);
    if pantallas.is_empty() {
        let _ = primera.hide();
        OCUPADO.set(false);
        return;
    }
    // la ventana de prueba se cierra: cada ventana de lupa nace ya en su monitor
    let _ = primera.hide();
    drop(primera);
    COLA_MONITORES.with(|c| {
        let mut c = c.borrow_mut();
        c.clear();
        for (i, _) in &pantallas {
            if let Some((m, _)) = mons.get(*i) {
                c.push_back(m.clone());
            }
        }
    });
    let mut lista = Vec::new();
    for (i, buf) in pantallas.into_iter() {
        let ui = PickerWindow::new().expect("ventana de lupa");
        let _ = ui.show();
        match mons.get(i) {
            Some((m, _)) => pantalla_completa(ui.as_weak(), m.clone(), 0),
            None => ui.window().set_fullscreen(true),
        }
        let p = Rc::new(Pantalla { ui, buf, px: Cell::new(0), py: Cell::new(0) });
        p.ui.set_shot(Image::from_rgba8(p.buf.clone()));
        conectar(&p, lista.len());
        lista.push(p);
    }
    ACTIVA.set(0);
    SESION.with(|s| *s.borrow_mut() = lista);
    SESION.with(|s| {
        for p in s.borrow().iter() {
            // posición inicial: centro de la pantalla, hasta que el puntero se mueva
            p.px.set((p.buf.width() / 2) as i32);
            p.py.set((p.buf.height() / 2) as i32);
            refrescar(p);
        }
    });
}

/// Pone la ventana a pantalla completa en un monitor concreto; la ventana real se crea de forma asíncrona.
fn pantalla_completa(ui: slint::Weak<PickerWindow>, m: MonitorHandle, intento: u32) {
    let Some(u) = ui.upgrade() else { return };
    let mm = m.clone();
    let hecho = u.window().with_winit_window(move |w| w.set_fullscreen(Some(Fullscreen::Borderless(Some(mm))))).is_some();
    if !hecho && intento < 80 {
        slint::Timer::single_shot(std::time::Duration::from_millis(25), move || pantalla_completa(ui, m, intento + 1));
    }
}

fn pixel(p: &Pantalla, x: i32, y: i32) -> Option<[u8; 3]> {
    if x < 0 || y < 0 || x >= p.buf.width() as i32 || y >= p.buf.height() as i32 {
        return None;
    }
    let i = ((y as u32 * p.buf.width() + x as u32) * 4) as usize;
    let b = p.buf.as_bytes();
    Some([b[i], b[i + 1], b[i + 2]])
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn refrescar(p: &Pantalla) {
    let g = CUADRICULA.get();
    let mitad = g / 2;
    let mut l = SharedPixelBuffer::<Rgba8Pixel>::new(g as u32, g as u32);
    {
        let bytes = l.make_mut_bytes();
        for j in 0..g {
            for i in 0..g {
                let c = pixel(p, p.px.get() - mitad + i, p.py.get() - mitad + j).unwrap_or([22, 22, 28]);
                let k = ((j * g + i) * 4) as usize;
                bytes[k..k + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    let c = pixel(p, p.px.get(), p.py.get()).unwrap_or([0, 0, 0]);
    let sz = p.ui.window().size();
    let k = p.ui.window().scale_factor().max(0.1);
    let (lw, lh) = (sz.width as f32 / k, sz.height as f32 / k);
    let (ex, ey) = (lw.max(1.0) / p.buf.width() as f32, lh.max(1.0) / p.buf.height() as f32);
    p.ui.set_grid(g);
    p.ui.set_loupe(Image::from_rgba8(l));
    p.ui.set_hex(hex(c).into());
    p.ui.set_info(format!("rgb({}, {}, {})\nx {}   y {}", c[0], c[1], c[2], p.px.get(), p.py.get()).into());
    p.ui.set_swatch(Color::from_rgb_u8(c[0], c[1], c[2]));
    p.ui.set_lupa_x(p.px.get() as f32 * ex);
    p.ui.set_lupa_y(p.py.get() as f32 * ey);
}

fn conectar(p: &Rc<Pantalla>, idx: usize) {
    let d = Rc::downgrade(p);
    p.ui.on_moved(move |mx, my| {
        let Some(p) = d.upgrade() else { return };
        ACTIVA.set(idx);
        // del tamaño lógico de la ventana a los píxeles de la captura (vale con cualquier escala)
        let (lw, lh) = (p.ui.window().size().width as f32 / p.ui.window().scale_factor(), p.ui.window().size().height as f32 / p.ui.window().scale_factor());
        p.px.set(((mx / lw.max(1.0)) * p.buf.width() as f32).round().clamp(0.0, p.buf.width() as f32 - 1.0) as i32);
        p.py.set(((my / lh.max(1.0)) * p.buf.height() as f32).round().clamp(0.0, p.buf.height() as f32 - 1.0) as i32);
        refrescar(&p);
    });
    p.ui.on_picked(|| elegir());
    p.ui.on_cancelled(|| {
        let destino = DESTINO.take();
        cerrar();
        if let Some(d) = destino {
            d(None);
        }
    });
    p.ui.on_zoom(|d| {
        // rueda hacia arriba: más zoom (menos celdas)
        let g = (CUADRICULA.get() - 2 * d).clamp(5, 41);
        CUADRICULA.set(g);
        SESION.with(|s| s.borrow().iter().for_each(|p| refrescar(p)));
    });
    p.ui.on_nudge(|dx, dy, mayus| {
        let paso = if mayus { 10 } else { 1 };
        SESION.with(|s| {
            if let Some(p) = s.borrow().get(ACTIVA.get()) {
                p.px.set((p.px.get() + dx * paso).clamp(0, p.buf.width() as i32 - 1));
                p.py.set((p.py.get() + dy * paso).clamp(0, p.buf.height() as i32 - 1));
                refrescar(p);
            }
        });
    });
}

fn cerrar() {
    COLA_MONITORES.with(|c| c.borrow_mut().clear());
    SESION.with(|s| {
        for p in s.borrow_mut().drain(..) {
            let _ = p.ui.hide();
        }
    });
    OCUPADO.set(false);
    // devuelve al sistema la memoria de las capturas (glibc no la suelta sola)
    #[cfg(target_os = "linux")]
    unsafe {
        libc::malloc_trim(0);
    }
}

fn elegir() {
    let color = SESION.with(|s| {
        let s = s.borrow();
        let p = s.get(ACTIVA.get())?;
        pixel(p, p.px.get(), p.py.get())
    });
    let destino = DESTINO.take();
    cerrar();
    if let Some(d) = destino {
        d(color);
        return;
    }
    if let Some(c) = color {
        let h = hex(c);
        crate::portapapeles::copiar(&h);
        // en depuración, publica el resultado para las pruebas automáticas
        #[cfg(debug_assertions)]
        eprintln!("DOCOLOR-ELEGIDO {h}");
        crate::toast::mostrar(&h, "Copiado al portapapeles", Color::from_rgb_u8(c[0], c[1], c[2]), 1800);
    }
}
