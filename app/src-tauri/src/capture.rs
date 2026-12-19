// Captura de TODAS las pantallas conectadas.
// Cada pantalla devuelve su imagen (o un recorte de una imagen común) y su rectángulo físico,
// para abrir una ventana de lupa en cada monitor.
// Windows: crate xcap, un monitor cada vez (píxeles físicos).
// Linux: una captura del escritorio completo (X11 directo, o portal en Wayland; sin programas
//        externos) que luego se recorta por monitor.
use tauri::AppHandle;

/// Una pantalla: imagen donde está, recorte en píxeles de esa imagen y rectángulo físico del monitor.
pub struct Shot {
    pub image: usize,
    pub crop: [u32; 4], // x, y, ancho, alto dentro de la imagen
    pub mon: [i32; 4],  // x, y, ancho, alto del monitor en el escritorio
}

pub struct Capture {
    pub images: Vec<Vec<u8>>,
    pub shots: Vec<Shot>,
}

#[cfg(target_os = "windows")]
pub async fn capture_all(_app: &AppHandle) -> Result<Capture, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
        let (mut images, mut shots) = (Vec::new(), Vec::new());
        for m in monitors {
            let (x, y) = (m.x().map_err(|e| e.to_string())?, m.y().map_err(|e| e.to_string())?);
            let (w, h) = (m.width().map_err(|e| e.to_string())?, m.height().map_err(|e| e.to_string())?);
            let img = m.capture_image().map_err(|e| e.to_string())?;
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, xcap::image::ImageFormat::Png).map_err(|e| e.to_string())?;
            shots.push(Shot { image: images.len(), crop: [0, 0, img.width(), img.height()], mon: [x, y, w as i32, h as i32] });
            images.push(out.into_inner());
        }
        if shots.is_empty() {
            return Err("no se detecta ninguna pantalla".to_string());
        }
        Ok(Capture { images, shots })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ancho y alto de un PNG leyendo su cabecera.
#[cfg(any(target_os = "linux", test))]
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[1..4] != b"PNG" {
        return None;
    }
    let r = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    Some((r(16), r(20)))
}

/// Recorta cada monitor de una captura del escritorio completo.
/// La escala se deduce de la imagen, así que vale también con pantallas escaladas.
#[cfg(any(target_os = "linux", test))]
fn split_by_monitors(iw: u32, ih: u32, mons: &[[i32; 4]]) -> Vec<Shot> {
    if mons.is_empty() {
        return vec![Shot { image: 0, crop: [0, 0, iw, ih], mon: [0, 0, iw as i32, ih as i32] }];
    }
    let minx = mons.iter().map(|m| m[0]).min().unwrap();
    let miny = mons.iter().map(|m| m[1]).min().unwrap();
    let maxx = mons.iter().map(|m| m[0] + m[2]).max().unwrap();
    let maxy = mons.iter().map(|m| m[1] + m[3]).max().unwrap();
    let rx = iw as f64 / (maxx - minx).max(1) as f64;
    let ry = ih as f64 / (maxy - miny).max(1) as f64;
    mons.iter()
        .map(|m| {
            let x = (((m[0] - minx) as f64 * rx).round() as u32).min(iw.saturating_sub(1));
            let y = (((m[1] - miny) as f64 * ry).round() as u32).min(ih.saturating_sub(1));
            let w = ((m[2] as f64 * rx).round() as u32).max(1).min(iw - x);
            let h = ((m[3] as f64 * ry).round() as u32).max(1).min(ih - y);
            Shot { image: 0, crop: [x, y, w, h], mon: *m }
        })
        .collect()
}

/// Captura del escritorio completo en Linux, sin depender de ningún programa externo:
/// - X11: lectura directa de la pantalla raíz (protocolo X, crate x11rb en Rust puro).
/// - Wayland: portal del escritorio (API estándar; la primera vez el sistema puede pedir permiso).
/// - Si ambos fallan, como último recurso, herramientas que haya instaladas (spectacle, grim…).
#[cfg(target_os = "linux")]
async fn capture_linux_png() -> Result<Vec<u8>, String> {
    let mut errores: Vec<String> = Vec::new();
    if !crate::on_wayland() {
        match tauri::async_runtime::spawn_blocking(capture_x11).await {
            Ok(Ok(p)) => return Ok(p),
            Ok(Err(e)) => errores.push(format!("X11: {e}")),
            Err(e) => errores.push(format!("X11: {e}")),
        }
    }
    match capture_portal().await {
        Ok(p) => return Ok(p),
        Err(e) => errores.push(format!("portal: {e}")),
    }
    if let Some(p) = capture_tools().await {
        return Ok(p);
    }
    Err(format!("no se pudo capturar la pantalla ({})", errores.join("; ")))
}

/// X11: GetImage sobre la ventana raíz (abarca todos los monitores) codificado a PNG.
#[cfg(target_os = "linux")]
fn capture_x11() -> Result<Vec<u8>, String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};
    let (conn, n) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let screen = &conn.setup().roots[n];
    let (w, h) = (screen.width_in_pixels as usize, screen.height_in_pixels as usize);
    let reply = conn
        .get_image(ImageFormat::Z_PIXMAP, screen.root, 0, 0, w as u16, h as u16, !0)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    if reply.data.len() < w * h * 4 {
        return Err("formato de imagen no admitido (se esperaban 32 bits por píxel)".into());
    }
    // BGRX → RGB
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in reply.data[..w * h * 4].chunks_exact(4) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        enc.set_filter(png::Filter::NoFilter);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Portal del escritorio (org.freedesktop.portal.Screenshot), sin diálogo propio.
#[cfg(target_os = "linux")]
async fn capture_portal() -> Result<Vec<u8>, String> {
    use ashpd::desktop::screenshot::Screenshot;
    // Registrar la app permite que el sistema recuerde el permiso concedido
    if let Ok(id) = ashpd::AppID::try_from("es.doc.docolor") {
        let _ = ashpd::register_host_app(id).await;
    }
    let work = async {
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
        Ok::<Vec<u8>, String>(bytes)
    };
    tokio::time::timeout(std::time::Duration::from_secs(60), work)
        .await
        .map_err(|_| "el portal no respondió (¿hay un permiso pendiente?)".to_string())?
}

/// Último recurso: programas de captura que puedan estar instalados.
#[cfg(target_os = "linux")]
async fn capture_tools() -> Option<Vec<u8>> {
    let file = std::env::temp_dir().join(format!("docolor-captura-{}.png", std::process::id()));
    let f = file.to_string_lossy().to_string();
    let tools: Vec<(&str, Vec<String>)> = vec![
        ("spectacle", vec!["-b".into(), "-n".into(), "-f".into(), "-o".into(), f.clone()]),
        ("grim", vec![f.clone()]),
        ("gnome-screenshot", vec!["-f".into(), f.clone()]),
        ("scrot", vec!["-o".into(), f.clone()]),
    ];
    for (bin, args) in tools {
        if let Ok(s) = tokio::process::Command::new(bin).args(&args).status().await {
            if s.success() {
                if let Ok(bytes) = std::fs::read(&file) {
                    let _ = std::fs::remove_file(&file);
                    if bytes.len() > 100 {
                        return Some(bytes);
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub async fn capture_all(app: &AppHandle) -> Result<Capture, String> {
    let png = capture_linux_png().await?;
    let (iw, ih) = png_size(&png).ok_or_else(|| "la captura no es un PNG válido".to_string())?;
    let mons: Vec<[i32; 4]> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| [m.position().x, m.position().y, m.size().width as i32, m.size().height as i32])
        .collect();
    Ok(Capture { images: vec![png], shots: split_by_monitors(iw, ih, &mons) })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub async fn capture_all(_app: &AppHandle) -> Result<Capture, String> {
    Err("captura de pantalla no disponible en este sistema".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dos_monitores_lado_a_lado() {
        let s = split_by_monitors(3840, 1080, &[[0, 0, 1920, 1080], [1920, 0, 1920, 1080]]);
        assert_eq!(s[0].crop, [0, 0, 1920, 1080]);
        assert_eq!(s[1].crop, [1920, 0, 1920, 1080]);
    }
    #[test]
    fn escritorio_con_escala() {
        // monitores lógicos 1920x1080 y 1280x1024 (a la derecha, arriba); imagen al doble
        let s = split_by_monitors(6400, 2160, &[[0, 0, 1920, 1080], [1920, 0, 1280, 1024]]);
        assert_eq!(s[0].crop, [0, 0, 3840, 2160]);
        assert_eq!(s[1].crop, [3840, 0, 2560, 2048]);
    }
    #[test]
    fn monitor_con_origen_negativo() {
        let s = split_by_monitors(3840, 1080, &[[-1920, 0, 1920, 1080], [0, 0, 1920, 1080]]);
        assert_eq!(s[0].crop, [0, 0, 1920, 1080]);
        assert_eq!(s[1].crop, [1920, 0, 1920, 1080]);
    }
    #[test]
    fn cabecera_png() {
        let mut b = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        b.extend_from_slice(&1920u32.to_be_bytes());
        b.extend_from_slice(&1080u32.to_be_bytes());
        assert_eq!(png_size(&b), Some((1920, 1080)));
    }
}
