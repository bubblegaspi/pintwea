<p align="center"><img src="recursos/icono.svg" width="96" alt=""></p>
<h1 align="center">Lienzo</h1>
<p align="center">A simple, fast image editor for Linux, inspired by the ease of Paint.NET.<br><a href="README.es.md">Español</a></p>

![Main window](recursos/capturas/principal.png)

> The interface is currently in Spanish only.

## Features

- **Layers** with opacity, 14 blend modes and drag-to-reorder.
- **Drawing:** brush, pencil, eraser, blur brush, bucket, gradient, clone stamp, text, curved lines with arrowheads, and 16 shapes that stay adjustable after you draw them.
- **Selection:** rectangle, ellipse, lasso and magic wand with live tolerance; add, subtract and intersect.
- **Move, rotate and scale** with snapping to edges and centres.
- **Adjustments and effects** with live preview: curves, levels, brightness, hue, eight blurs, noise, sharpen and pixelate.
- Full **history**, several images in tabs with thumbnails, paste and drag & drop from other programs.
- **Recovers unsaved work** after a crash or power cut.

## Formats

| | |
|---|---|
| With layers | ORA (open and save), Paint.NET PDN and Photoshop PSD (open) |
| Open and save | PNG, JPG with selectable quality, WebP, BMP, GIF, TIFF, TGA, QOI, ICO |
| Open only | AVIF, JPEG XL, SVG, Krita KRA, PNM, HEIC (needs `libheif`) |

PSD files that use effects or adjustment layers open as the flattened image.

## Install

Download the `.tar.gz` from the [latest release](../../releases/latest), unpack it and run `recursos/instalar.sh`.
It installs for your user only; `--quitar` uninstalls.

To build from source you need [Rust](https://rustup.rs) 1.96 or later and the Wayland and xkbcommon headers
(already there on Arch; `libwayland-dev libxkbcommon-dev` on Debian and Ubuntu):

    cargo run --release -- [image...]
    recursos/instalar.sh

Works on Wayland and X11. Code, comments and commits are in Spanish; the [Spanish README](README.es.md) explains how it is built.

## License

[MIT](LICENSE). The bundled Inter font is under the [SIL OFL](app/assets/Inter-OFL.txt).
Paint.NET is a trademark of dotPDN LLC; this project is not affiliated with it and uses none of its code.
