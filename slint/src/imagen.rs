// Imágenes de entrada: abrir archivo, pegar del portapapeles, decodificar y reducir.

pub struct Img {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

const LADO_MAX: u32 = 1600;

pub fn decodificar(bytes: &[u8]) -> Result<Img, String> {
    let mut im = image::load_from_memory(bytes).map_err(|e| format!("No se pudo leer la imagen: {e}"))?;
    if im.width().max(im.height()) > LADO_MAX {
        im = im.thumbnail(LADO_MAX, LADO_MAX);
    }
    let r = im.to_rgba8();
    Ok(Img { w: r.width(), h: r.height(), rgba: r.into_raw() })
}

pub fn desde_ruta(p: &std::path::Path) -> Result<Img, String> {
    let b = std::fs::read(p).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    decodificar(&b)
}

/// Imagen del portapapeles, si la hay (captura de pantalla, copiada de un navegador…).
pub fn desde_portapapeles() -> Option<Img> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let d = cb.get_image().ok()?;
    let (w, h) = (d.width as u32, d.height as u32);
    let mut img = Img { w, h, rgba: d.bytes.into_owned() };
    if w.max(h) > LADO_MAX {
        // reducción a través del mismo camino que los archivos
        let buf = image::RgbaImage::from_raw(w, h, img.rgba)?;
        let im = image::DynamicImage::ImageRgba8(buf).thumbnail(LADO_MAX, LADO_MAX).to_rgba8();
        img = Img { w: im.width(), h: im.height(), rgba: im.into_raw() };
    }
    Some(img)
}

/// Diálogo de «Abrir imagen» en otro hilo; el resultado vuelve por `al_terminar` en el hilo de la interfaz.
pub fn elegir_archivo(al_terminar: fn(Option<Result<Img, String>>)) {
    std::thread::spawn(move || {
        let f = rfd::FileDialog::new().set_title("Abrir imagen").add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]).pick_file();
        let r = f.map(|p| desde_ruta(&p));
        let _ = slint::invoke_from_event_loop(move || al_terminar(r));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut im = image::RgbaImage::new(w, h);
        for p in im.pixels_mut() {
            *p = image::Rgba([255, 120, 0, 255]);
        }
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(im).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn decodifica_un_png() {
        let i = decodificar(&png(8, 4)).unwrap();
        assert_eq!((i.w, i.h), (8, 4));
        assert_eq!(&i.rgba[0..4], &[255, 120, 0, 255]);
    }
    #[test]
    fn reduce_las_imagenes_grandes() {
        let i = decodificar(&png(3200, 1600)).unwrap();
        assert_eq!(i.w, 1600);
        assert_eq!(i.h, 800);
    }
    #[test]
    fn rechaza_lo_que_no_es_imagen() {
        assert!(decodificar(b"no soy una imagen").is_err());
    }
}
