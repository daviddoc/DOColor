// Portapapeles. En Linux el contenido lo sirve quien lo puso, así que se conserva el objeto mientras la app vive.
use std::sync::Mutex;

static CB: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

pub fn copiar(texto: &str) {
    let Ok(mut g) = CB.lock() else { return };
    if g.is_none() {
        *g = arboard::Clipboard::new().ok();
    }
    if let Some(c) = g.as_mut() {
        if let Err(e) = c.set_text(texto.to_string()) {
            eprintln!("no se pudo copiar: {e}");
        }
    }
}

pub fn leer() -> Option<String> {
    let Ok(mut g) = CB.lock() else { return None };
    if g.is_none() {
        *g = arboard::Clipboard::new().ok();
    }
    g.as_mut()?.get_text().ok()
}

pub fn copiar_imagen(w: usize, h: usize, rgba: &[u8]) {
    let Ok(mut g) = CB.lock() else { return };
    if g.is_none() {
        *g = arboard::Clipboard::new().ok();
    }
    if let Some(c) = g.as_mut() {
        let _ = c.set_image(arboard::ImageData { width: w, height: h, bytes: std::borrow::Cow::Borrowed(rgba) });
    }
}
