<p align="center"><img src="recursos/icono.svg" width="96" alt=""></p>
<h1 align="center">Pintwea</h1>
<p align="center">Editor de imágenes sencillo y rápido para Linux, inspirado en la comodidad de Paint.NET.</p>

![Ventana principal](recursos/capturas/principal.png)

## Qué trae

- **Capas** con opacidad, 14 modos de mezcla y orden arrastrando.
- **Dibujo:** pincel, lápiz, borrador, difuminar, bote, degradado, tampón de clonar, texto, líneas con curva y flechas, y 16 figuras que se ajustan después de dibujarlas.
- **Selección:** rectángulo, elipse, lazo y varita mágica con tolerancia en vivo; sumar, restar y cruzar.
- **Mover, girar y escalar** con imán a bordes y centros.
- **Ajustes y efectos** con vista previa: curvas, niveles, brillo, tono, ocho desenfoques, ruido, enfocar y pixelar.
- **Historial** completo, varias imágenes en pestañas con vista previa, pegar y arrastrar desde otros programas.
- **Tres temas:** claro, oscuro y muy oscuro, o el que tenga el sistema.
- **Preferencias** (Ctrl+,): cuadrícula de píxeles, qué muestra el panel de color, con qué se empieza, formato y calidad
  propuestos y cada cuánto se hacen las copias de recuperación.
- **Recupera el trabajo** sin guardar si el programa o el equipo se apagan de golpe.

## Formatos

| | |
|---|---|
| Con capas | ORA (abrir y guardar), PDN de Paint.NET y PSD de Photoshop (abrir) |
| Abrir y guardar | PNG, JPG con calidad a elegir, WebP, BMP, GIF, TIFF, TGA, QOI, ICO |
| Solo abrir | AVIF, JPEG XL, SVG, KRA de Krita, PNM, HEIC (necesita `libheif`) |

De un PSD con efectos o capas de ajuste se abre la imagen ya compuesta.

## Instalar

Descarga el `.tar.gz` de la [última versión](../../releases/latest), descomprímelo y ejecuta `recursos/instalar.sh`.
Copia el programa a `~/.local/bin` y lo pone en el menú de aplicaciones con su icono, sin pedir contraseña. Con
`--quitar` lo desinstala.

Desde el código hace falta [Rust](https://rustup.rs) 1.96 o posterior y las cabeceras de Wayland y xkbcommon
(en Arch ya vienen; en Debian y Ubuntu, `libwayland-dev libxkbcommon-dev`):

    cargo run --release -- [imagen...]
    recursos/instalar.sh

La interfaz está en español. Funciona en Wayland y X11.

## Cómo está hecho

- `nucleo/`: capas, selección, pinceles, filtros, historial y archivos. No sabe nada de la interfaz.
- `app/`: la ventana, con [egui](https://github.com/emilk/egui) sobre wgpu.

Cada capa son bloques de 64×64 en `Arc`. Copiar el documento copia punteros, así que un paso del historial solo ocupa
lo que cambió, y la vista sabe qué redibujar comparando punteros (`Documento::mismo_bloque`). Los trazos pintan siempre
sobre la capa original con la cobertura acumulada: repasar una zona no suma opacidad. Las figuras y el texto se guardan
como geometría mientras no se fijan y se vuelven a dibujar desde ella en cada cambio.

winit no admite arrastrar archivos en Wayland, así que `app/src/soltar.rs` escucha al compositor con su propia cola de
eventos. El portapapeles lo maneja la app (`app/src/traer.rs`), porque egui no entiende archivos copiados.

Los colores de cada tema están en `app/src/tema.rs` y las transiciones al pasar el mouse en `app/src/suave.rs`, que usa el
sistema de estilos experimental de egui: al subir de versión de egui, es lo primero que hay que mirar.

Las preferencias están en `app/src/configuracion.rs`: para agregar una hacen falta el campo, su línea en `lineas` y `leer`, y su
fila en la sección que le toque. Cuando no hay ninguna imagen abierta queda una pestaña vacía que no se muestra
(`App::sin_imagen`, en `app/src/inicio.rs`), así el resto del código siempre tiene una.

Las copias de recuperación van a `~/.local/state/pintwea/` y los ajustes a `~/.config/pintwea/`.

    cargo test --release
    CAPTURAS=/tmp/capturas cargo test --release -p pintwea     # guarda imágenes de la interfaz (la carpeta debe existir)
    cargo run --release -p nucleo --example velocidad         # tiempos con una imagen 4K

## Licencia

[MIT](LICENSE). La fuente Inter (`app/assets/`) tiene licencia [SIL OFL](app/assets/Inter-OFL.txt).
Paint.NET es una marca de dotPDN LLC; este proyecto no tiene relación con ella ni usa su código.
