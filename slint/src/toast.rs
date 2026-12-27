// Aviso breve (colores copiados, errores…) en una ventanita sin marco.
use crate::ToastWindow;
use slint::{Color, ComponentHandle};
use slint::winit_030::WinitWindowAccessor;
use std::cell::RefCell;
use std::time::Duration;

thread_local! {
    static AVISO: RefCell<Option<ToastWindow>> = const { RefCell::new(None) };
    static TEMPORIZADOR: slint::Timer = slint::Timer::default();
}

pub fn mostrar(titulo: &str, detalle: &str, color: Color, ms: u64) {
    let w = ToastWindow::new().expect("ventana de aviso");
    w.set_title_text(titulo.into());
    w.set_sub_text(detalle.into());
    w.set_swatch(color);
    let _ = w.show();
    // En X11 y Windows se puede colocar: esquina inferior derecha del monitor principal
    w.window().with_winit_window(|ww| {
        if let Some(m) = ww.primary_monitor().or_else(|| ww.current_monitor()) {
            let (p, s) = (m.position(), m.size());
            let k = ww.scale_factor();
            let x = p.x + s.width as i32 - ((300.0 + 24.0) * k) as i32;
            let y = p.y + s.height as i32 - ((64.0 + 64.0) * k) as i32;
            ww.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(x, y));
        }
    });
    AVISO.with(|a| *a.borrow_mut() = Some(w));
    TEMPORIZADOR.with(|t| {
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(ms), || {
            AVISO.with(|a| {
                if let Some(w) = a.borrow_mut().take() {
                    let _ = w.hide();
                }
            });
        });
    });
}
