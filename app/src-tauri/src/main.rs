// DOColor · lado nativo.
// El cuentagotas es propio: se oculta DOColor, se captura el monitor donde está el cursor,
// se abre una ventana a pantalla completa con esa imagen congelada y la lupa de píxeles
// (el mismo HTML, ventana "picker") y se devuelve el HEX elegido.
// Ventanas: main (editor), quick (cuentagotas pequeño, siempre visible) y picker (la lupa).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

/// Indica que la ventana "quick" debe lanzar el cuentagotas al terminar de cargar.
#[derive(Default)]
struct PendingPick(AtomicBool);

/// Estado de la captura en curso.
#[derive(Default)]
struct Picker {
    image: Mutex<Option<Vec<u8>>>,
    tx: Mutex<Option<oneshot::Sender<Option<String>>>>,
}

const HIDEABLE: [&str; 2] = ["main", "quick"];

fn monitor_under_cursor(app: &AppHandle) -> Option<tauri::Monitor> {
    let c = app.cursor_position().ok()?;
    app.available_monitors().ok()?.into_iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        c.x >= p.x as f64 && c.x < (p.x + s.width as i32) as f64 && c.y >= p.y as f64 && c.y < (p.y + s.height as i32) as f64
    })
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

/// Toma un color de la pantalla con la lupa de DOColor. Devuelve el HEX o Err("cancelado").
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

    // 2. Capturar
    let png = match capture::capture_png(&app).await {
        Ok(p) => p,
        Err(e) => {
            restore(&app, &shown);
            return Err(e);
        }
    };
    let monitor = monitor_under_cursor(&app);
    *app.state::<Picker>().image.lock().unwrap() = Some(png);
    let (tx, rx) = oneshot::channel();
    *app.state::<Picker>().tx.lock().unwrap() = Some(tx);

    // 3. Ventana de la lupa a pantalla completa en el monitor del cursor
    let mut b = WebviewWindowBuilder::new(&app, "picker", WebviewUrl::App("index.html".into()))
        .title("DOColor · Lupa")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .fullscreen(true);
    if let Some(m) = &monitor {
        let sf = m.scale_factor();
        b = b
            .position(m.position().x as f64 / sf, m.position().y as f64 / sf)
            .inner_size(m.size().width as f64 / sf, m.size().height as f64 / sf);
    }
    let win = match b.build() {
        Ok(w) => w,
        Err(e) => {
            app.state::<Picker>().tx.lock().unwrap().take();
            restore(&app, &shown);
            return Err(e.to_string());
        }
    };
    let app2 = app.clone();
    win.on_window_event(move |ev| {
        // Si la ventana se cierra por otro camino (Alt+F4), se cancela
        if matches!(ev, tauri::WindowEvent::Destroyed) {
            if let Some(tx) = app2.state::<Picker>().tx.lock().unwrap().take() {
                let _ = tx.send(None);
            }
        }
    });
    let _ = win.set_focus();

    // 4. Esperar la elección
    let result = rx.await.ok().flatten();
    let _ = win.destroy();
    *app.state::<Picker>().image.lock().unwrap() = None;
    restore(&app, &shown);
    match result {
        Some(hex) => {
            let _ = app.emit("picked", hex.clone());
            Ok(hex)
        }
        None => Err("cancelado".into()),
    }
}

/// La ventana "picker" pide aquí la captura (PNG en binario).
#[tauri::command]
fn picker_image(state: tauri::State<Picker>) -> Result<tauri::ipc::Response, String> {
    state
        .image
        .lock()
        .unwrap()
        .clone()
        .map(tauri::ipc::Response::new)
        .ok_or_else(|| "no hay captura".to_string())
}

/// La ventana "picker" entrega el color elegido (o null si se cancela).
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
        .build();
    if let Err(e) = built {
        eprintln!("no se pudo abrir la ventana del cuentagotas: {e}");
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

fn main() {
    tauri::Builder::default()
        .manage(PendingPick::default())
        .manage(Picker::default())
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
        .invoke_handler(tauri::generate_handler![pick_screen, picker_image, picker_done, take_autopick])
        .setup(|app| {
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
