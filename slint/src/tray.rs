// Icono de bandeja. Linux: StatusNotifierItem por D-Bus (crate ksni, sin GTK). Windows: tray-icon.
use crate::Orden;

const ICONO: &[u8] = include_bytes!("../assets/tray.png");

const ICONOS_LINUX: [&[u8]; 3] = [include_bytes!("../assets/tray-16.png"), include_bytes!("../assets/tray-24.png"), ICONO];

fn icono_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let d = crate::capture::decode_png(ICONO).ok()?;
    Some((d.rgba, d.w, d.h))
}

#[cfg(target_os = "linux")]
pub fn iniciar(enviar: fn(Orden)) {
    use ksni::blocking::TrayMethods;
    use ksni::menu::*;

    struct Bandeja(fn(Orden));
    impl ksni::Tray for Bandeja {
        fn id(&self) -> String {
            "es.doc.docolor".into()
        }
        fn title(&self) -> String {
            "DOColor".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // 16, 24 y 32 px: la bandeja elige el que mejor encaja con su tamaño
            ICONOS_LINUX
                .iter()
                .filter_map(|png| crate::capture::decode_png(png).ok())
                .map(|d| {
                    let mut data = d.rgba;
                    for p in data.chunks_exact_mut(4) {
                        p.rotate_right(1); // RGBA → ARGB
                    }
                    ksni::Icon { width: d.w as i32, height: d.h as i32, data }
                })
                .collect()
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            (self.0)(Orden::Elegir);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            vec![
                StandardItem {
                    label: "Abrir el editor".into(),
                    activate: Box::new(|t: &mut Self| (t.0)(Orden::Editor)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Tomar color de la pantalla".into(),
                    activate: Box::new(|t: &mut Self| (t.0)(Orden::Elegir)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Salir".into(),
                    activate: Box::new(|t: &mut Self| (t.0)(Orden::Salir)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }
    match Bandeja(enviar).assume_sni_available(true).spawn() {
        Ok(h) => std::mem::forget(h),
        Err(e) => eprintln!("no se pudo crear la bandeja: {e}"),
    }
}

#[cfg(target_os = "windows")]
pub fn iniciar(enviar: fn(Orden)) {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let Some((rgba, w, h)) = icono_rgba() else { return };
    let Ok(icon) = Icon::from_rgba(rgba, w, h) else { return };
    let menu = Menu::new();
    let editor = MenuItem::new("Abrir el editor", true, None);
    let elegir = MenuItem::new("Tomar color de la pantalla", true, None);
    let salir = MenuItem::new("Salir", true, None);
    let _ = menu.append_items(&[&editor, &elegir, &PredefinedMenuItem::separator(), &salir]);
    let (id_e, id_s, id_d) = (elegir.id().clone(), salir.id().clone(), editor.id().clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == id_d {
            enviar(Orden::Editor);
        } else if e.id == id_e {
            enviar(Orden::Elegir);
        } else if e.id == id_s {
            enviar(Orden::Salir);
        }
    }));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            enviar(Orden::Elegir);
        }
    }));
    match TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("DOColor").with_icon(icon).build() {
        Ok(t) => std::mem::forget(t),
        Err(e) => eprintln!("no se pudo crear la bandeja: {e}"),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn iniciar(_enviar: fn(Orden)) {}
