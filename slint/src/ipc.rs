// Una sola instancia: la segunda copia manda su orden a la primera y termina.
use interprocess::local_socket::{prelude::*, GenericNamespaced, ListenerOptions, Stream};
use std::io::{BufRead, BufReader, Write};

const NOMBRE: &str = "es.doc.docolor.ipc";

/// Intenta mandar una orden a la instancia que ya esté en marcha. Devuelve true si la había.
pub fn enviar(orden: &str) -> bool {
    let Ok(name) = NOMBRE.to_ns_name::<GenericNamespaced>() else { return false };
    match Stream::connect(name) {
        Ok(mut s) => s.write_all(format!("{orden}\n").as_bytes()).is_ok(),
        Err(_) => false,
    }
}

/// Escucha órdenes de otras copias (en un hilo aparte).
pub fn escuchar(handler: impl Fn(String) + Send + 'static) {
    let Ok(name) = NOMBRE.to_ns_name::<GenericNamespaced>() else { return };
    let Ok(listener) = ListenerOptions::new().name(name).create_sync() else {
        eprintln!("no se pudo abrir el canal entre instancias");
        return;
    };
    std::thread::spawn(move || {
        for conn in listener.incoming().filter_map(Result::ok) {
            let mut linea = String::new();
            if BufReader::new(conn).read_line(&mut linea).is_ok() {
                handler(linea.trim().to_string());
            }
        }
    });
}
