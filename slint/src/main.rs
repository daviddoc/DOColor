#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
// DOColor (versión nativa Rust + Slint). Fase 1: cuentagotas con lupa, bandeja y atajo global.

mod capture;
mod color;
mod desktop;
mod editor;
mod gradiente;
mod imagen;
mod informe;
mod ipc;
mod picker;
mod portapapeles;
mod toast;
mod tray;

slint::include_modules!();

#[derive(Clone, Copy)]
pub enum Orden {
    Elegir,
    Editor,
    Salir,
}

fn ejecutar(o: Orden) {
    let _ = slint::invoke_from_event_loop(move || match o {
        Orden::Elegir => picker::iniciar(),
        Orden::Editor => editor::abrir(),
        Orden::Salir => {
            let _ = slint::quit_event_loop();
        }
    });
}

fn atajo_global() {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        use global_hotkey::hotkey::{Code, HotKey, Modifiers};
        use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
        if capture::on_wayland() {
            return; // Wayland no permite atajos globales a las apps; se usa la bandeja o el atajo del escritorio con --pick
        }
        let Ok(m) = GlobalHotKeyManager::new() else { return };
        let hk = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyC);
        if m.register(hk).is_ok() {
            GlobalHotKeyEvent::set_event_handler(Some(|e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    ejecutar(Orden::Elegir);
                }
            }));
            std::mem::forget(m);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("DOColor\n  --pick     toma un color de la pantalla y lo copia\n  --editor   abre el editor de color\n  --imagen R abre el editor con la imagen R para sacar su paleta\n  (sin opciones: queda en la bandeja)");
        return;
    }
    let elegir = args.iter().any(|a| a == "--pick");
    let editor = args.iter().any(|a| a == "--editor");
    let imagen = args.iter().position(|a| a == "--imagen").and_then(|i| args.get(i + 1)).cloned();

    // ya hay una copia en marcha: se le pasa la orden y se termina
    if ipc::enviar(&if elegir { "pick".to_string() } else if let Some(r) = &imagen { format!("imagen:{r}") } else if editor { "editor".to_string() } else { "hola".to_string() }) {
        return;
    }

    desktop::asegurar_entrada();
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(picker::atributos_ventana)
        .select()
        .expect("no se pudo iniciar la interfaz");
    // el nombre de aplicación (app_id) solo se puede fijar cuando la interfaz ya existe; KDE lo usa para el icono
    #[cfg(target_os = "linux")]
    let _ = slint::set_xdg_app_id("es.doc.docolor");

    ipc::escuchar(|orden| match orden.as_str() {
        "pick" => ejecutar(Orden::Elegir),
        "editor" => ejecutar(Orden::Editor),
        o if o.starts_with("imagen:") => {
            let ruta = o["imagen:".len()..].to_string();
            let _ = slint::invoke_from_event_loop(move || editor::abrir_imagen(&ruta));
        }
        _ => {
            let _ = slint::invoke_from_event_loop(|| {
                toast::mostrar("DOColor está en la bandeja", "Ctrl+Alt+C o clic en el icono", slint::Color::from_rgb_u8(236, 72, 153), 2500)
            });
        }
    });
    tray::iniciar(ejecutar);
    atajo_global();

    if elegir {
        picker::iniciar();
    } else if let Some(r) = imagen {
        editor::abrir_imagen(&r);
    } else if editor {
        editor::abrir();
    }
    // en modo bandeja no se crea ninguna ventana hasta que se necesite (ahorra los búferes de Wayland)
    slint::run_event_loop_until_quit().expect("error en el bucle de eventos");
}
