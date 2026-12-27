// Linux: da de alta la app en el menú (es.doc.docolor.desktop, igual que el app_id de Wayland) y su icono.
// Así el panel y la barra de tareas muestran el icono con el binario suelto, y Plasma (KWin) concede
// la interfaz de capturas gracias a X-KDE-DBUS-Restricted-Interfaces.
#[cfg(target_os = "linux")]
pub fn asegurar_entrada() {
    const ICONO: &[u8] = include_bytes!("../assets/icon-512.png");
    let Ok(exe) = std::env::current_exe() else { return };
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(|h| std::path::Path::new(&h).join(".local/share")));
    let Some(data) = data else { return };
    // el icono en varios tamaños; se reescribe si el contenido cambia (no solo el tamaño del archivo)
    const ICONOS: [(&str, &[u8]); 6] = [
        ("32x32", include_bytes!("../../icons/desktop/icon-32.png")),
        ("48x48", include_bytes!("../../icons/desktop/icon-48.png")),
        ("64x64", include_bytes!("../../icons/desktop/icon-64.png")),
        ("128x128", include_bytes!("../../icons/desktop/icon-128.png")),
        ("256x256", include_bytes!("../../icons/desktop/icon-256.png")),
        ("512x512", ICONO),
    ];
    let mut cambiado = false;
    for (tam, bytes) in ICONOS {
        let dir = data.join("icons/hicolor").join(tam).join("apps");
        let icon = dir.join("es.doc.docolor.png");
        if std::fs::read(&icon).map(|c| c != bytes).unwrap_or(true) {
            let _ = std::fs::create_dir_all(&dir);
            cambiado |= std::fs::write(&icon, bytes).is_ok();
        }
    }
    if cambiado {
        // que Plasma y los gestores de iconos vean el cambio
        if let Ok(f) = std::fs::File::open(data.join("icons/hicolor")) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        let _ = std::process::Command::new("gtk-update-icon-cache")
            .args(["-f", "-t"])
            .arg(data.join("icons/hicolor"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
    let exe = exe.to_string_lossy().replace('%', "%%");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=DOColor\nComment=Cuentagotas y herramientas de color\nExec=\"{exe}\"\nIcon=es.doc.docolor\nTerminal=false\nCategories=Graphics;Utility;\nStartupWMClass=es.doc.docolor\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\nActions=Pick;\n\n[Desktop Action Pick]\nName=Tomar color de la pantalla\nExec=\"{exe}\" --pick\n"
    );
    let apps = data.join("applications");
    let file = apps.join("es.doc.docolor.desktop");
    let entrada_nueva = std::fs::read_to_string(&file).map(|c| c != entry).unwrap_or(true);
    if entrada_nueva || cambiado {
        let _ = std::fs::create_dir_all(&apps);
        if !entrada_nueva || std::fs::write(&file, entry).is_ok() {
            // Plasma: refrescar su base de aplicaciones para que KWin vea la autorización de capturas
            for bin in ["kbuildsycoca6", "kbuildsycoca5"] {
                if std::process::Command::new(bin)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .is_ok()
                {
                    break;
                }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn asegurar_entrada() {}
