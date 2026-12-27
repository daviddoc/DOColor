// Captura de TODAS las pantallas conectadas, en píxeles en bruto (RGBA), sin pasar por PNG.
// Windows: crate xcap, un monitor cada vez.
// Linux: una captura del escritorio completo (X11 directo; en Wayland, KWin o el portal del
//        escritorio; sin programas externos salvo como último recurso) que luego se recorta.

/// Una pantalla ya recortada: rectángulo físico en el escritorio y sus píxeles RGBA.
pub struct Mon {
    pub nombre: Option<String>, // nombre de la salida (p. ej. DP-1), si se conoce
    pub rect: [i32; 4], // x, y, ancho, alto del monitor en el escritorio
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// Escritorio completo en una sola imagen (Linux).
pub struct Desktop {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub enum Captured {
    /// Una imagen con todas las pantallas; hay que recortarla con las posiciones de los monitores.
    Desktop(Desktop),
    /// Una imagen por monitor, con su posición.
    Monitors(Vec<Mon>),
}

pub fn on_wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("XDG_SESSION_TYPE").map(|v| v != "x11").unwrap_or(true)
}

/// Rectángulo de recorte (x, y, ancho, alto) de cada monitor dentro de la captura del escritorio.
/// La escala se deduce de la imagen, así que vale también con pantallas escaladas.
pub fn split_by_monitors(iw: u32, ih: u32, mons: &[[i32; 4]]) -> Vec<[u32; 4]> {
    if mons.is_empty() {
        return vec![[0, 0, iw, ih]];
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
            [x, y, w, h]
        })
        .collect()
}

/// Copia un rectángulo de la captura del escritorio.
pub fn crop(d: &Desktop, r: [u32; 4]) -> Vec<u8> {
    let [x, y, w, h] = r;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let a = ((row * d.w + x) * 4) as usize;
        out.extend_from_slice(&d.rgba[a..a + (w * 4) as usize]);
    }
    out
}

/// Decodifica un PNG a RGBA de 8 bits.
pub fn decode_png(bytes: &[u8]) -> Result<Desktop, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut rd = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; rd.output_buffer_size().ok_or("PNG demasiado grande")?];
    let info = rd.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let mut rgba = Vec::with_capacity(n * 4);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(&buf[..n * 4]),
        png::ColorType::Rgb => buf[..n * 3].chunks_exact(3).for_each(|p| rgba.extend_from_slice(&[p[0], p[1], p[2], 255])),
        png::ColorType::GrayscaleAlpha => buf[..n * 2].chunks_exact(2).for_each(|p| rgba.extend_from_slice(&[p[0], p[0], p[0], 255])),
        png::ColorType::Grayscale => buf[..n].iter().for_each(|&g| rgba.extend_from_slice(&[g, g, g, 255])),
        png::ColorType::Indexed => return Err("PNG indexado no admitido".into()),
    }
    Ok(Desktop { w, h, rgba })
}

#[cfg(target_os = "windows")]
pub fn capture() -> Result<Captured, String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for m in monitors {
        let (x, y) = (m.x().map_err(|e| e.to_string())?, m.y().map_err(|e| e.to_string())?);
        let img = m.capture_image().map_err(|e| e.to_string())?;
        let (w, h) = (img.width(), img.height());
        out.push(Mon { nombre: None, rect: [x, y, w as i32, h as i32], w, h, rgba: img.into_raw() });
    }
    if out.is_empty() {
        return Err("no se detecta ninguna pantalla".into());
    }
    Ok(Captured::Monitors(out))
}

#[cfg(target_os = "linux")]
pub fn capture() -> Result<Captured, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    // Plasma/Wayland: una captura por pantalla a su resolución real (las escalas distintas deformaban el recorte)
    if on_wayland() {
        if let Ok(v) = rt.block_on(capture_kwin_pantallas()) {
            return Ok(Captured::Monitors(v));
        }
    }
    rt.block_on(capture_linux()).map(Captured::Desktop)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn capture() -> Result<Captured, String> {
    Err("captura de pantalla no disponible en este sistema".into())
}

/// Orden: X11 directo → KWin (Plasma, Wayland) → portal del escritorio → herramientas instaladas.
#[cfg(target_os = "linux")]
async fn capture_linux() -> Result<Desktop, String> {
    let mut errores: Vec<String> = Vec::new();
    if !on_wayland() {
        match capture_x11() {
            Ok(d) => return Ok(d),
            Err(e) => errores.push(format!("X11: {e}")),
        }
    } else {
        match capture_kwin().await {
            Ok(d) => return Ok(d),
            Err(e) => errores.push(format!("KWin: {e}")),
        }
    }
    match capture_portal().await {
        Ok(png) => match decode_png(&png) {
            Ok(d) => return Ok(d),
            Err(e) => errores.push(format!("portal: {e}")),
        },
        Err(e) => errores.push(format!("portal: {e}")),
    }
    if let Some(png) = capture_tools().await {
        if let Ok(d) = decode_png(&png) {
            return Ok(d);
        }
    }
    Err(format!("no se pudo capturar la pantalla ({})", errores.join("; ")))
}

/// X11: GetImage sobre la ventana raíz (abarca todos los monitores).
#[cfg(target_os = "linux")]
fn capture_x11() -> Result<Desktop, String> {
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
    let mut rgba = reply.data;
    rgba.truncate(w * h * 4);
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2); // BGRX → RGBX
        p[3] = 255;
    }
    Ok(Desktop { w: w as u32, h: h as u32, rgba })
}

/// KWin (Plasma): interfaz org.kde.KWin.ScreenShot2. Devuelve los píxeles en bruto por una tubería.
/// KWin solo la concede a las aplicaciones cuyo archivo .desktop declare
/// X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2 (lo crea la propia app al arrancar).
#[cfg(target_os = "linux")]
async fn capture_kwin() -> Result<Desktop, String> {
    kwin_llamar(None).await
}

/// Salidas conectadas según el kernel (nombres de conector, los mismos que usa KWin).
#[cfg(target_os = "linux")]
fn salidas_conectadas() -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some((_, c)) = n.split_once('-') else { continue };
            if !n.starts_with("card") { continue; }
            let st = std::fs::read_to_string(e.path().join("status")).unwrap_or_default();
            let en = std::fs::read_to_string(e.path().join("enabled")).unwrap_or_default();
            if st.trim() == "connected" && en.trim() == "enabled" && !v.contains(&c.to_string()) {
                v.push(c.to_string());
            }
        }
    }
    v.sort();
    v
}

/// Una captura por pantalla, a su resolución real (sin recortes ni escalas compartidas).
#[cfg(target_os = "linux")]
async fn capture_kwin_pantallas() -> Result<Vec<Mon>, String> {
    let mut out = Vec::new();
    let salidas = salidas_conectadas();
    for n in &salidas {
        match kwin_llamar(Some(n)).await {
            Ok(d) => out.push(Mon { nombre: Some(n.clone()), rect: [0, 0, d.w as i32, d.h as i32], w: d.w, h: d.h, rgba: d.rgba }),
            Err(e) => return Err(format!("KWin no capturó {n}: {e}")),
        }
    }
    // si no se sabe cuántas pantallas hay o falta alguna, se usa la captura del escritorio entero
    if out.len() < 2 { Err("una sola pantalla o ninguna: se usa el escritorio completo".into()) } else { Ok(out) }
}

#[cfg(target_os = "linux")]
async fn kwin_llamar(pantalla: Option<&str>) -> Result<Desktop, String> {
    use std::collections::HashMap;
    use std::io::Read;
    use std::os::fd::AsFd;
    use std::os::unix::net::UnixStream;
    use zbus::zvariant::{Fd, OwnedValue, Value};

    fn num(m: &HashMap<String, OwnedValue>, k: &str) -> Option<u32> {
        let v = m.get(k)?.try_clone().ok()?;
        u32::try_from(&*v).ok().or_else(|| i32::try_from(&*v).ok().and_then(|n| u32::try_from(n).ok()))
    }

    let (rd, wr) = UnixStream::pair().map_err(|e| e.to_string())?;
    let reader = std::thread::spawn(move || {
        let mut rd = rd;
        let mut v = Vec::new();
        rd.read_to_end(&mut v).map(|_| v)
    });
    let conn = zbus::Connection::session().await.map_err(|e| e.to_string())?;
    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("include-cursor", Value::from(false));
    opts.insert("native-resolution", Value::from(true));
    let body_ws = (opts.clone(), Fd::from(wr.as_fd()));
    let body_sc = (pantalla.unwrap_or(""), opts, Fd::from(wr.as_fd()));
    let call: std::pin::Pin<Box<dyn std::future::Future<Output = zbus::Result<zbus::Message>> + '_>> = match pantalla {
        None => Box::pin(conn.call_method(
            Some("org.kde.KWin.ScreenShot2"),
            "/org/kde/KWin/ScreenShot2",
            Some("org.kde.KWin.ScreenShot2"),
            "CaptureWorkspace",
            &body_ws,
        )),
        Some(_) => Box::pin(conn.call_method(
            Some("org.kde.KWin.ScreenShot2"),
            "/org/kde/KWin/ScreenShot2",
            Some("org.kde.KWin.ScreenShot2"),
            "CaptureScreen",
            &body_sc,
        )),
    };
    let reply = tokio::time::timeout(std::time::Duration::from_secs(15), call)
        .await
        .map_err(|_| "KWin no respondió".to_string())?
        .map_err(|e| e.to_string())?;
    drop(wr); // cerrar nuestro extremo para que la lectura termine cuando KWin acabe
    let info: HashMap<String, OwnedValue> = reply.body().deserialize().map_err(|e| e.to_string())?;
    let (w, h, stride, fmt) = (
        num(&info, "width").unwrap_or(0) as usize,
        num(&info, "height").unwrap_or(0) as usize,
        num(&info, "stride").unwrap_or(0) as usize,
        num(&info, "format").unwrap_or(0),
    );
    let tipo_ok = info.get("type").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).as_deref() == Some("raw");
    if !tipo_ok || w == 0 || h == 0 || w > 32768 || h > 32768 || stride < w * 3 || stride * h > 256 << 20 {
        return Err("formato de pantalla no compatible".into());
    }
    let data = tokio::task::spawn_blocking(move || reader.join())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| "fallo al leer la captura".to_string())?
        .map_err(|e| e.to_string())?;
    if data.len() < stride * h {
        return Err("respuesta incompleta de KWin".into());
    }
    // Formatos de QImage: 4 RGB32, 5 ARGB32, 6 ARGB32_Premultiplied (bytes B,G,R,A);
    // 16/17/18 RGBX/RGBA8888 (R,G,B,A); 13 RGB888; 29 BGR888
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in data[..stride * h].chunks_exact(stride) {
        match fmt {
            4 | 5 | 6 => row[..w * 4].chunks_exact(4).for_each(|p| rgba.extend_from_slice(&[p[2], p[1], p[0], 255])),
            16 | 17 | 18 => row[..w * 4].chunks_exact(4).for_each(|p| rgba.extend_from_slice(&[p[0], p[1], p[2], 255])),
            13 => row[..w * 3].chunks_exact(3).for_each(|p| rgba.extend_from_slice(&[p[0], p[1], p[2], 255])),
            29 => row[..w * 3].chunks_exact(3).for_each(|p| rgba.extend_from_slice(&[p[2], p[1], p[0], 255])),
            _ => return Err(format!("formato de píxel {fmt} no admitido")),
        }
    }
    Ok(Desktop { w: w as u32, h: h as u32, rgba })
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
        let st = std::process::Command::new(bin).args(&args).status();
        if let Ok(s) = st {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dos_monitores_lado_a_lado() {
        let s = split_by_monitors(3840, 1080, &[[0, 0, 1920, 1080], [1920, 0, 1920, 1080]]);
        assert_eq!(s[0], [0, 0, 1920, 1080]);
        assert_eq!(s[1], [1920, 0, 1920, 1080]);
    }
    #[test]
    fn escritorio_con_escala() {
        let s = split_by_monitors(6400, 2160, &[[0, 0, 1920, 1080], [1920, 0, 1280, 1024]]);
        assert_eq!(s[0], [0, 0, 3840, 2160]);
        assert_eq!(s[1], [3840, 0, 2560, 2048]);
    }
    #[test]
    fn monitor_con_origen_negativo() {
        let s = split_by_monitors(3840, 1080, &[[-1920, 0, 1920, 1080], [0, 0, 1920, 1080]]);
        assert_eq!(s[0], [0, 0, 1920, 1080]);
        assert_eq!(s[1], [1920, 0, 1920, 1080]);
    }
    #[test]
    fn recorte() {
        let d = Desktop { w: 2, h: 2, rgba: (0..16).collect() };
        assert_eq!(crop(&d, [1, 0, 1, 2]), vec![4, 5, 6, 7, 12, 13, 14, 15]);
    }
    #[test]
    fn png_ida_y_vuelta() {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, 2, 1);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            let mut w = e.write_header().unwrap();
            w.write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
        }
        let d = decode_png(&out).unwrap();
        assert_eq!((d.w, d.h), (2, 1));
        assert_eq!(d.rgba, vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }
}
