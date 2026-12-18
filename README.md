# DOColor

Cuentagotas con lupa propia y editor de color: conversiones (HEX, RGB, HSL, HSV, HWB, CMYK, Lab, LCH, OKLab, OKLCH, Display P3), armonías, escalas, gradientes, accesibilidad (WCAG y APCA, daltonismo), vista previa, paleta desde una imagen y exportación.

- `src/` — la interfaz (HTML, CSS y JS por separado). `python3 build.py` los une en `DOColor.html`, un solo archivo con la fuente incrustada, y lo copia a `app/dist/index.html`.
- `app/` — la app de escritorio con Tauri 2 (ver `app/README.md`).
- `icons/` — iconos de escritorio y de Android.
- `.github/workflows/compilar.yml` — compilación a mano del `.exe` de Windows y del ejecutable de Linux.

Se puede usar sin instalar nada abriendo `DOColor.html` en el navegador.

La fuente Archivo (`assets/`) tiene licencia SIL OFL.
