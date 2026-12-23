# Lienzo

Editor de imágenes sencillo para Linux, al estilo de Paint.NET. Rust + egui.

    cargo run --release -- [imagen...]

- `nucleo/`: capas, selección, pinceles, filtros, historial y archivos. No sabe nada de la interfaz.
- `app/`: la ventana (egui sobre wgpu).

Las capas se guardan en `.ora` (OpenRaster, lo abren GIMP y Krita). PNG, JPG, WebP, BMP y GIF guardan la imagen aplanada.

## Pruebas

    cargo test --release
    CAPTURAS=/tmp/capturas cargo test --release -p lienzo     # además guarda imágenes de la interfaz (la carpeta debe existir)
    cargo run --release -p nucleo --example velocidad         # tiempos con una imagen 4K

## Cómo funciona

Cada capa son bloques de 64×64 en `Arc`. Copiar el documento copia punteros, así que un paso del
historial solo ocupa lo que cambió, y la vista sabe qué redibujar comparando punteros (`Documento::mismo_bloque`).
Los trazos pintan siempre sobre la capa original con la cobertura acumulada: repasar una zona no suma opacidad.

Las figuras y líneas se guardan como geometría mientras no se fijan (`app/src/trazado.rs`) y se vuelven a dibujar
desde ella en cada cambio (`nucleo/src/formas.rs`). El tampón de clonar copia de la capa como estaba antes del trazo
y la distancia al origen se mantiene hasta elegir otro, como en Paint.NET.

Arrastrar desde otros programas: winit no lo soporta en Wayland, así que `app/src/soltar.rs` escucha al compositor con
su propia cola de eventos sobre la misma conexión. El portapapeles también lo maneja la app (`app/src/traer.rs`), porque
egui solo entiende texto e imágenes, no archivos copiados.

Las imágenes con cambios sin guardar se copian solas (unos segundos después de cada cambio) a
`~/.local/state/lienzo/recuperacion/`; si el programa muere o se corta la luz, al volver a abrirlo ofrece recuperarlas.
El tamaño de la ventana y de los paneles y las imágenes recientes quedan en `~/.config/lienzo/`.

La fuente es Inter (`app/assets/`, licencia SIL OFL).
