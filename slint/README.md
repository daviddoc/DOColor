# DOColor nativo (Rust + Slint)

Reescritura de DOColor sin HTML ni WebView, para gastar mucha menos RAM y arrancar al instante.
La versión de Tauri (carpeta `app/`) sigue siendo la completa hasta que esta iguale sus funciones.

## Estado (fase 1)
- Cuentagotas con lupa en **todos los monitores** (una ventana a pantalla completa por monitor; solo se ve la lupa de la pantalla del puntero).
- Captura en bruto sin PNG: X11 directo, KWin (Plasma/Wayland), portal del escritorio, herramientas como último recurso; Windows con `xcap`.
- Bandeja (Linux: StatusNotifierItem por D-Bus, sin GTK; Windows: `tray-icon`), una sola instancia, atajo global Ctrl+Alt+C (Windows y X11).
- El color elegido se copia como `#rrggbb` y sale un aviso.
- Pendiente: editor (campo OKLCH, armonías, degradados, paletas, accesibilidad), formatos de copia, historial, Android.

## Uso
`docolor` (queda en la bandeja) · `docolor --pick` (toma un color y lo copia; si ya hay una copia en marcha, se lo pide a ella).
En Wayland no hay atajos globales para apps: usa el icono de la bandeja o asigna `docolor --pick` a un atajo de tu escritorio.

## Compilar
`cargo build --release` en esta carpeta, o el flujo manual «Compilar DOColor (Rust + Slint)» de GitHub Actions.
Licencia de Slint: *Royalty-free* (hay que citar a Slint; ver más abajo); el código de DOColor puede seguir en MIT.
