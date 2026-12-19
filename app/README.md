# DOColor · app de escritorio (Tauri 2)

El front es `dist/index.html`, el mismo `DOColor.html` de un solo archivo. Se regenera con `python3 build.py` desde la carpeta superior.

## Cuentagotas con lupa propia

No se usa ningún selector nativo. El flujo es:

1. Se ocultan las ventanas de DOColor y se espera 350 ms a que el sistema las retire.
2. Se capturan **todas** las pantallas conectadas (`src/capture.rs`).
3. Se abre una ventana sin bordes a pantalla completa en cada monitor (`picker0`, `picker1`…) con su imagen congelada y la lupa. Vale el primer clic en cualquiera; el puntero que entra en una ventana le da el foco.
4. El HEX elegido se copia al portapapeles si lo pediste desde la ventana pequeña, se emite el evento `picked` a las demás ventanas y vuelven a mostrarse.

Controles de la lupa: clic o Intro eligen; flechas mueven 1 píxel (Mayús, 10); rueda o `+`/`-` cambian el zoom (de 5×5 a 45×45 píxeles); Esc o clic derecho cancelan.

| Sistema | Captura |
|---|---|
| Windows | crate `xcap`, un monitor cada vez (píxeles físicos) |
| Linux, X11 | lectura directa de la pantalla (protocolo X, Rust puro), sin programas externos |
| Linux, Plasma (Wayland) | interfaz de capturas de KWin (`org.kde.KWin.ScreenShot2`, píxeles por una tubería), como hace DOCapture. KWin solo la concede si el `.desktop` de la app declara `X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2`; la app lo escribe al arrancar |
| Linux, otros Wayland (o si KWin la rechaza) | portal del escritorio (`org.freedesktop.portal.Screenshot`); la app se registra con su identificador (`es.doc.docolor`) para que el sistema recuerde el permiso. Escritorio completo recortado por monitor |
| Último recurso | `spectacle`, `grim`, `gnome-screenshot` o `scrot` si existieran; no son necesarios |

## Ventana pequeña y atajos

- La ventana `quick` (380×600, siempre visible) es la vista Cuentagotas. Al tomar un color copia el HEX.
- Atajo global `Ctrl+Alt+C`: funciona en Windows y en X11.
- En Wayland no existen atajos globales de aplicación. En Plasma: Preferencias del sistema → Atajos → Añadir orden → `docolor --pick`.
- `docolor --quick` abre la ventana pequeña sin capturar. Sin argumentos se abre el editor completo.
- Hay una sola instancia: si ya está abierta, los argumentos se envían a la que corre.

## Bandeja del sistema, icono y menú de aplicaciones

- Icono en la bandeja (solo el cuentagotas, trazo blanco) con menú: abrir el editor, tomar color de la pantalla, cuentagotas rápido y salir. Con la bandeja activa, cerrar una ventana solo la oculta.
- En Linux la bandeja necesita `libayatana-appindicator3-1`. Si falta, la app arranca igual sin bandeja y lo avisa por la terminal; cerrar la ventana entonces la cierra.
- En Linux, al arrancar crea `~/.local/share/applications/es.doc.docolor.desktop` (acciones «Tomar color» y «Cuentagotas rápido») y el icono en `~/.local/share/icons`. Si mueves el binario, se reescribe con la nueva ruta. En Wayland el panel y la barra de tareas muestran el icono gracias a ese archivo.

## Estado de la verificación

- Linux, X11 (servidor virtual): compilado y probado de extremo a extremo. Con un fondo conocido, el clic en la lupa dejó el color exacto en el portapapeles.
- Linux, X11 (servidor virtual): la captura funciona con `PATH` vacío, es decir, sin ninguna herramienta externa; clic en la lupa → color exacto.
- Linux, Wayland (weston con dos salidas y un portal simulado por D-Bus, sin herramientas en el `PATH`): una lupa a pantalla completa en cada salida (`xdg_toplevel.set_fullscreen` a cada `wl_output`), y el clic en cada una devuelve el color de su pantalla. La bandeja se crea y el `.desktop` se escribe.
- Linux, Wayland con un KWin simulado por D-Bus (misma interfaz y formato de píxeles que usa DOCapture): la captura por tubería se decodifica bien y el clic devuelve el color de la segunda pantalla.
- Linux, Plasma real (autorización de KWin y portal de KDE): sin probar (la primera vez el sistema puede pedir permiso; el recorte por monitor tiene pruebas unitarias).
- Windows: sin compilar ni probar (no había objetivo de Windows en el entorno de desarrollo). La captura usa la API documentada de `xcap 0.7.1`.
- Con monitores de escalas distintas, el recorte de la captura asume una escala común: puede necesitar ajuste.

## Requisitos para compilar (no se ha empaquetado nada)

- Rust estable y `cargo install tauri-cli --version "^2"`.
- Linux: `libwebkit2gtk-4.1-dev build-essential libssl-dev libxdo-dev librsvg2-dev`.
- Windows: WebView2 (ya viene en Windows 11) y las Build Tools de Visual Studio.

```
cd app/src-tauri
cargo tauri dev        # prueba en caliente
cargo tauri build      # solo cuando quieras generar los instaladores
```
