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
