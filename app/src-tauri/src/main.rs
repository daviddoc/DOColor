// DOColor · lado nativo.
// El cuentagotas es propio: se oculta DOColor, se capturan TODAS las pantallas conectadas,
// se abre una ventana a pantalla completa en cada monitor con su imagen congelada y la lupa
// de píxeles (el mismo HTML, ventanas "picker0", "picker1"…) y se devuelve el HEX elegido.
// Ventanas: main (editor), quick (cuentagotas pequeño, siempre visible) y pickerN (la lupa).
// Además vive en la bandeja del sistema y, en Linux, se da de alta en el menú de aplicaciones.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

const ICON_WINDOW: &[u8] = include_bytes!("../icons/128x128.png");
const ICON_TRAY: &[u8] = include_bytes!("../icons/tray.png");
#[cfg(target_os = "linux")]
const ICON_APP: &[u8] = include_bytes!("../icons/icon.png");

/// Indica que la ventana "quick" debe lanzar el cuentagotas al terminar de cargar.
#[derive(Default)]
struct PendingPick(AtomicBool);

/// Estado de la captura en curso: imágenes, qué recorte ve cada ventana y el canal de respuesta.
#[derive(Default)]
struct Picker {
    images: Mutex<Vec<Vec<u8>>>,
    views: Mutex<HashMap<String, (usize, [u32; 4])>>,
    tx: Mutex<Option<oneshot::Sender<Option<String>>>>,
}

/// true si la bandeja del sistema está disponible: entonces cerrar una ventana solo la oculta.
#[derive(Default)]
struct TrayOk(AtomicBool);

const HIDEABLE: [&str; 2] = ["main", "quick"];

/// true si la sesión gráfica es Wayland.
fn on_wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("GDK_BACKEND").map(|v| v != "x11").unwrap_or(true)
}

/// Monitor de Tauri que corresponde al rectángulo físico de una captura (por su centro).
fn monitor_for(app: &AppHandle, r: [i32; 4]) -> Option<tauri::Monitor> {
    let (cx, cy) = (r[0] + r[2] / 2, r[1] + r[3] / 2);
    app.available_monitors().ok()?.into_iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
    })
}

/// Linux: pantalla completa en un monitor concreto. Funciona también en Wayland,
/// donde una ventana no puede colocarse a mano.
#[cfg(target_os = "linux")]
fn fullscreen_on(win: &tauri::WebviewWindow, mon: &tauri::Monitor) {
    use gtk::prelude::*;
    let (px, py) = (mon.position().x, mon.position().y);
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        let Ok(gw) = w.gtk_window() else { return };
        let Some(screen) = gtk::prelude::WidgetExt::screen(&gw) else { return };
        let display = screen.display();
        let mut idx = None;
        for i in 0..display.n_monitors() {
            if let Some(m) = display.monitor(i) {
                let g = m.geometry();
                let sf = m.scale_factor();
                if g.x() * sf == px && g.y() * sf == py {
                    idx = Some(i);
                    break;
                }
            }
        }
        match idx {
            Some(i) => gw.fullscreen_on_monitor(&screen, i),
            None => gw.fullscreen(),
        }
    });
}

fn restore(app: &AppHandle, labels: &[String]) {
    for (i, l) in labels.iter().enumerate() {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.show();
            if i == 0 {
                let _ = w.set_focus();
            }
        }
    }
}

/// Toma un color de cualquier pantalla con la lupa de DOColor. Devuelve el HEX o Err("cancelado").
#[tauri::command]
async fn pick_screen(app: AppHandle) -> Result<String, String> {
    if app.state::<Picker>().tx.lock().unwrap().is_some() {
        return Err("ya hay una captura en curso".into());
    }
    // 1. Ocultar DOColor para que no salga en la captura
    let shown: Vec<String> = HIDEABLE
        .iter()
        .filter(|l| app.get_webview_window(l).map(|w| w.is_visible().unwrap_or(false)).unwrap_or(false))
        .map(|l| l.to_string())
        .collect();
    for l in &shown {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.hide();
        }
    }
    tokio::time::sleep(Duration::from_millis(350)).await; // deja que el compositor retire las ventanas

    // 2. Capturar todas las pantallas
    let cap = match capture::capture_all(&app).await {
        Ok(c) => c,
        Err(e) => {
            restore(&app, &shown);
            return Err(e);
        }
    };
    {
        let st = app.state::<Picker>();
        *st.images.lock().unwrap() = cap.images;
        let mut views = st.views.lock().unwrap();
        views.clear();
        for (i, sh) in cap.shots.iter().enumerate() {
            views.insert(format!("picker{i}"), (sh.image, sh.crop));
        }
    }
    let (tx, rx) = oneshot::channel();
    *app.state::<Picker>().tx.lock().unwrap() = Some(tx);

    // 3. Una ventana de lupa a pantalla completa en cada monitor
    let mut wins: Vec<tauri::WebviewWindow> = Vec::new();
    for (i, sh) in cap.shots.iter().enumerate() {
        let monitor = monitor_for(&app, sh.mon);
        let mut b = WebviewWindowBuilder::new(&app, format!("picker{i}"), WebviewUrl::App("index.html".into()))
            .title("DOColor · Lupa")
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true);
        // En Wayland no se fija tamaño ni posición: el compositor pone la ventana a pantalla
        // completa en su monitor; un tamaño fijo choca con las sombras de la ventana (error de protocolo).
        if !on_wayland() {
            b = b.resizable(false);
            if let Some(m) = &monitor {
                let sf = m.scale_factor();
                b = b
                    .position(m.position().x as f64 / sf, m.position().y as f64 / sf)
                    .inner_size(m.size().width as f64 / sf, m.size().height as f64 / sf);
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            b = b.fullscreen(true);
        }
        match b.build() {
            Ok(w) => {
                #[cfg(target_os = "linux")]
                match &monitor {
                    Some(m) => fullscreen_on(&w, m),
                    None => {
                        let _ = w.set_fullscreen(true);
                    }
                }
                let app2 = app.clone();
                w.on_window_event(move |ev| {
                    // Si una ventana se cierra por otro camino (Alt+F4), se cancela
                    if matches!(ev, tauri::WindowEvent::Destroyed) {
                        if let Some(tx) = app2.state::<Picker>().tx.lock().unwrap().take() {
                            let _ = tx.send(None);
                        }
                    }
                });
                wins.push(w);
            }
            Err(e) => eprintln!("no se pudo abrir la lupa {i}: {e}"),
        }
    }
    if wins.is_empty() {
        app.state::<Picker>().tx.lock().unwrap().take();
        restore(&app, &shown);
        return Err("no se pudo abrir la lupa".into());
    }
    let _ = wins[0].set_focus();

    // 4. Esperar la elección
    let result = rx.await.ok().flatten();
    for w in &wins {
        let _ = w.destroy();
    }
    {
        let st = app.state::<Picker>();
        st.images.lock().unwrap().clear();
        st.views.lock().unwrap().clear();
    }
    restore(&app, &shown);
    match result {
        Some(hex) => {
            #[cfg(debug_assertions)]
            eprintln!("DOCOLOR-ELEGIDO {hex}");
            let _ = app.emit("picked", hex.clone());
            Ok(hex)
        }
        None => Err("cancelado".into()),
    }
}

/// Una ventana de lupa pide aquí su captura (PNG en binario).
#[tauri::command]
fn picker_image(label: String, state: tauri::State<Picker>) -> Result<tauri::ipc::Response, String> {
    let (idx, _) = *state.views.lock().unwrap().get(&label).ok_or("ventana desconocida")?;
    state
        .images
        .lock()
        .unwrap()
        .get(idx)
        .cloned()
        .map(tauri::ipc::Response::new)
        .ok_or_else(|| "no hay captura".to_string())
}

/// Recorte [x, y, ancho, alto] de la imagen de esa ventana y número de ventanas de lupa abiertas.
#[tauri::command]
fn picker_info(label: String, state: tauri::State<Picker>) -> Result<[u32; 5], String> {
    let views = state.views.lock().unwrap();
    let c = views.get(&label).map(|v| v.1).ok_or_else(|| "ventana desconocida".to_string())?;
    Ok([c[0], c[1], c[2], c[3], views.len() as u32])
}

/// Una ventana de lupa entrega el color elegido (o null si se cancela).
#[tauri::command]
fn picker_done(hex: Option<String>, state: tauri::State<Picker>) {
    if let Some(tx) = state.tx.lock().unwrap().take() {
        let _ = tx.send(hex);
    }
}

/// La ventana "quick" lo consulta al cargar: devuelve true una sola vez si hay captura pendiente.
#[tauri::command]
fn take_autopick(state: tauri::State<PendingPick>) -> bool {
    state.0.swap(false, Ordering::SeqCst)
}

fn show_quick(app: &AppHandle, autopick: bool) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.show();
        let _ = w.set_focus();
        if autopick {
            let _ = w.emit("autopick", ());
        }
        return;
    }
    if autopick {
        app.state::<PendingPick>().0.store(true, Ordering::SeqCst);
    }
    let built = WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("index.html".into()))
        .title("DOColor · Cuentagotas")
        .inner_size(380.0, 600.0)
        .min_inner_size(320.0, 420.0)
        .always_on_top(true)
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            if let Ok(img) = Image::from_bytes(ICON_WINDOW) {
                let _ = w.set_icon(img);
            }
            #[cfg(target_os = "linux")]
            brand_titlebar(&w, "DOColor · Cuentagotas");
            let _ = w.show();
            let _ = w.set_focus();
        }
        Err(e) => eprintln!("no se pudo abrir la ventana del cuentagotas: {e}"),
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Reparte los argumentos: --pick (lupa directa), --quick (ventana pequeña) o editor completo.
fn handle_args(app: &AppHandle, args: &[String]) {
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--pick") {
        show_quick(app, true);
    } else if has("--quick") {
        show_quick(app, false);
    } else {
        show_main(app);
    }
}

/// En Linux la bandeja necesita libayatana-appindicator (o libappindicator). Si falta, no se crea
/// la bandeja: sin esta comprobación la app se cerraría al arrancar.
#[cfg(target_os = "linux")]
fn tray_supported() -> bool {
    ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
        .iter()
        .any(|n| unsafe { libloading::Library::new(n) }.is_ok())
}
#[cfg(not(target_os = "linux"))]
fn tray_supported() -> bool {
    true
}

/// Linux: barra de título propia con el icono de la app (la de GTK solo muestra el título).
/// Debe llamarse antes de que la ventana se muestre por primera vez.
#[cfg(target_os = "linux")]
fn brand_titlebar(win: &tauri::WebviewWindow, title: &str) {
    use gtk::prelude::*;
    let (w, title) = (win.clone(), title.to_string());
    let _ = win.run_on_main_thread(move || {
        let Ok(gw) = w.gtk_window() else { return };
        if gw.is_realized() {
            return;
        }
        let hb = gtk::HeaderBar::new();
        hb.set_show_close_button(true);
        hb.set_title(Some(&title));
        if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(ICON_WINDOW)) {
            if let Some(small) = pb.scale_simple(20, 20, gtk::gdk_pixbuf::InterpType::Bilinear) {
                hb.pack_start(&gtk::Image::from_pixbuf(Some(&small)));
            }
        }
        hb.show_all();
        gw.set_titlebar(Some(&hb));
    });
}

/// Crea el icono de la bandeja con su menú. Devuelve false si no es posible.
fn build_tray(app: &tauri::App) -> bool {
    if !tray_supported() {
        eprintln!("bandeja no disponible: instala libayatana-appindicator3-1 (sudo apt install libayatana-appindicator3-1)");
        return false;
    }
    let build = || -> Result<(), Box<dyn std::error::Error>> {
        let open = MenuItem::with_id(app, "open", "Abrir el editor", true, None::<&str>)?;
        let pick = MenuItem::with_id(app, "pick", "Tomar color de la pantalla", true, None::<&str>)?;
        let quick = MenuItem::with_id(app, "quick", "Cuentagotas rápido", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &pick, &quick, &quit])?;
        #[allow(unused_mut)]
        let mut tb = TrayIconBuilder::with_id("docolor")
            .icon(Image::from_bytes(ICON_TRAY)?)
            .tooltip("DOColor")
            .menu(&menu)
            .on_menu_event(|app, ev| match ev.id.as_ref() {
                "open" => show_main(app),
                "pick" => show_quick(app, true),
                "quick" => show_quick(app, false),
                "quit" => app.exit(0),
                _ => {}
            });
        #[cfg(target_os = "windows")]
        {
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
            tb = tb.show_menu_on_left_click(false).on_tray_icon_event(|tray, ev| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                    show_main(tray.app_handle());
                }
            });
        }
        tb.build(app)?;
        Ok(())
    };
    match build() {
        Ok(()) => true,
        Err(e) => {
            eprintln!("no se pudo crear la bandeja: {e}");
            false
        }
    }
}

/// Linux: da de alta la app en el menú (archivo es.doc.docolor.desktop —igual que el app_id de Wayland— e icono) si no lo está o si ha cambiado
/// de sitio. Así el panel y la barra de tareas muestran el icono incluso con el binario suelto.
#[cfg(target_os = "linux")]
fn ensure_desktop_entry() {
    let Ok(exe) = std::env::current_exe() else { return };
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(|h| std::path::Path::new(&h).join(".local/share")));
    let Some(data) = data else { return };
    let icon_dir = data.join("icons/hicolor/512x512/apps");
    let icon = icon_dir.join("es.doc.docolor.png");
    if std::fs::metadata(&icon).map(|m| m.len() as usize != ICON_APP.len()).unwrap_or(true) {
        let _ = std::fs::create_dir_all(&icon_dir);
        let _ = std::fs::write(&icon, ICON_APP);
    }
    let exe = exe.to_string_lossy().replace('%', "%%");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=DOColor\nComment=Cuentagotas y editor de color\nExec=\"{exe}\"\nIcon=es.doc.docolor\nTerminal=false\nCategories=Graphics;Utility;\nStartupWMClass=es.doc.docolor\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\nActions=Pick;Quick;\n\n[Desktop Action Pick]\nName=Tomar color de la pantalla\nExec=\"{exe}\" --pick\n\n[Desktop Action Quick]\nName=Cuentagotas rápido\nExec=\"{exe}\" --quick\n"
    );
    let apps = data.join("applications");
    let file = apps.join("es.doc.docolor.desktop");
    if std::fs::read_to_string(&file).map(|c| c != entry).unwrap_or(true) {
        let _ = std::fs::create_dir_all(&apps);
        if std::fs::write(&file, entry).is_ok() {
            // Plasma: refrescar su base de aplicaciones para que KWin vea la autorización de capturas
            for bin in ["kbuildsycoca6", "kbuildsycoca5"] {
                if std::process::Command::new(bin).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok() {
                    break;
                }
            }
        }
    }
}

fn main() {
    tauri::Builder::default()
        .manage(PendingPick::default())
        .manage(Picker::default())
        .manage(TrayOk::default())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            handle_args(app, &argv);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        show_quick(app, true);
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            // Con la bandeja activa, cerrar el editor o el cuentagotas solo los oculta
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let l = window.label();
                if (l == "main" || l == "quick") && window.app_handle().state::<TrayOk>().0.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![pick_screen, picker_image, picker_info, picker_done, take_autopick])
        .setup(|app| {
            #[cfg(target_os = "linux")]
            ensure_desktop_entry();
            if let (Some(w), Ok(img)) = (app.get_webview_window("main"), Image::from_bytes(ICON_WINDOW)) {
                let _ = w.set_icon(img);
            }
            #[cfg(target_os = "linux")]
            if let Some(w) = app.get_webview_window("main") {
                brand_titlebar(&w, "DOColor");
            }
            if build_tray(app) {
                app.state::<TrayOk>().0.store(true, Ordering::SeqCst);
            }
            // Atajo global: funciona en Windows y X11. En Wayland puede fallar: se ignora el error.
            use tauri_plugin_global_shortcut::GlobalShortcutExt;
            if let Err(e) = app.global_shortcut().register("CommandOrControl+Alt+C") {
                eprintln!("atajo global no disponible ({e}); usa «docolor --pick» desde un atajo del sistema");
            }
            let args: Vec<String> = std::env::args().collect();
            handle_args(app.handle(), &args);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar DOColor");
}
