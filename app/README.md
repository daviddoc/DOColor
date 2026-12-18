# DOColor · app de escritorio (Tauri 2)

El front es `dist/index.html`, el mismo `DOColor.html` de un solo archivo. Se regenera con `python3 build.py` desde la carpeta superior.

## Cuentagotas con lupa propia

No se usa ningún selector nativo. El flujo es:

1. Se ocultan las ventanas de DOColor y se espera 350 ms a que el sistema las retire.
2. Se captura el monitor donde está el cursor (`src/capture.rs`).
3. Se abre una ventana sin bordes a pantalla completa (`picker`) con esa imagen congelada y la lupa.
4. El HEX elegido se copia al portapapeles si lo pediste desde la ventana pequeña, se emite el evento `picked` a las demás ventanas y vuelven a mostrarse.

Controles de la lupa: clic o Intro eligen; flechas mueven 1 píxel (Mayús, 10); rueda o `+`/`-` cambian el zoom (de 5×5 a 45×45 píxeles); Esc o clic derecho cancelan.

| Sistema | Captura |
|---|---|
| Windows | crate `xcap` (píxeles físicos del monitor bajo el cursor) |
| Linux | `spectacle`, `grim`, `gnome-screenshot` o `scrot` (el primero que exista); si ninguno, el portal del escritorio |

## Ventana pequeña y atajos

- La ventana `quick` (380×600, siempre visible) es la vista Cuentagotas. Al tomar un color copia el HEX.
- Atajo global `Ctrl+Alt+C`: funciona en Windows y en X11.
- En Wayland no existen atajos globales de aplicación. En Plasma: Preferencias del sistema → Atajos → Añadir orden → `docolor --pick`.
- `docolor --quick` abre la ventana pequeña sin capturar. Sin argumentos se abre el editor completo.
- Hay una sola instancia: si ya está abierta, los argumentos se envían a la que corre.

## Estado de la verificación

- Linux, X11 (servidor virtual): compilado y probado de extremo a extremo. Con un fondo conocido, el clic en la lupa dejó el color exacto en el portapapeles.
- Linux, Wayland/Plasma con `spectacle`: sin probar.
- Windows: sin compilar ni probar (no había objetivo de Windows en el entorno de desarrollo). La captura usa la API documentada de `xcap 0.7.1`.
- En varios monitores con escalas distintas, el posicionamiento de la ventana de la lupa puede necesitar ajuste.

## Requisitos para compilar (no se ha empaquetado nada)

- Rust estable y `cargo install tauri-cli --version "^2"`.
- Linux: `libwebkit2gtk-4.1-dev build-essential libssl-dev libxdo-dev librsvg2-dev`.
- Windows: WebView2 (ya viene en Windows 11) y las Build Tools de Visual Studio.

```
cd app/src-tauri
cargo tauri dev        # prueba en caliente
cargo tauri build      # solo cuando quieras generar los instaladores
```
