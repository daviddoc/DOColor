// Captura del monitor donde está el cursor, devuelta como PNG.
// Windows: crate xcap (GDI/DXGI, píxeles físicos).
// Linux: herramientas del sistema sin avisos ni ventanas (spectacle, grim, gnome-screenshot, scrot)
//        y, si ninguna existe, el portal del escritorio.
use tauri::AppHandle;

#[cfg(target_os = "windows")]
pub async fn capture_png(app: &AppHandle) -> Result<Vec<u8>, String> {
    let pos = app.cursor_position().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let monitor = xcap::Monitor::from_point(pos.x as i32, pos.y as i32).map_err(|e| e.to_string())?;
        let img = monitor.capture_image().map_err(|e| e.to_string())?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, xcap::image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "linux")]
pub async fn capture_png(_app: &AppHandle) -> Result<Vec<u8>, String> {
    let file = std::env::temp_dir().join(format!("docolor-captura-{}.png", std::process::id()));
    let f = file.to_string_lossy().to_string();
    let tools: Vec<(&str, Vec<String>)> = vec![
        ("spectacle", vec!["-b".into(), "-n".into(), "-m".into(), "-o".into(), f.clone()]),
        ("grim", vec![f.clone()]),
        ("gnome-screenshot", vec!["-f".into(), f.clone()]),
        ("scrot", vec!["-o".into(), f.clone()]),
    ];
    for (bin, args) in tools {
        let status = tokio::process::Command::new(bin).args(&args).status().await;
        if let Ok(s) = status {
            if s.success() {
                if let Ok(bytes) = std::fs::read(&file) {
                    let _ = std::fs::remove_file(&file);
                    if bytes.len() > 100 {
                        return Ok(bytes);
                    }
                }
            }
        }
    }
    // Último recurso: portal del escritorio (puede pedir permiso la primera vez)
    use ashpd::desktop::screenshot::Screenshot;
    let shot = Screenshot::request()
        .interactive(false)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .response()
        .map_err(|e| e.to_string())?;
    let path = shot.uri().to_file_path().map_err(|_| "ruta de captura no válida".to_string())?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    Ok(bytes)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub async fn capture_png(_app: &AppHandle) -> Result<Vec<u8>, String> {
    Err("captura de pantalla no disponible en este sistema".into())
}
