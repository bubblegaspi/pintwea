use crate::fallos::{danada, de_disco, de_imagen, no_es_imagen, tipo};
use crate::formatos::{self, Res, medir};
use crate::{Capa, Documento, Mezcla, Px};
use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use rayon::prelude::*;
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read, Seek, Write};
use std::path::Path;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Los que se detectan por el contenido y lee la libreria `image`.
const FORMATOS: [ImageFormat; 9] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::WebP,
    ImageFormat::Bmp,
    ImageFormat::Gif,
    ImageFormat::Tiff,
    ImageFormat::Ico,
    ImageFormat::Qoi,
    ImageFormat::Pnm,
];

/// Extensiones que se ofrecen al abrir.
pub const EXTENSIONES: [&str; 26] = [
    "png", "jpg", "jpeg", "ora", "webp", "bmp", "gif", "pdn", "psd", "kra", "avif", "heic", "heif", "jxl", "svg",
    "svgz", "tif", "tiff", "ico", "tga", "qoi", "ppm", "pgm", "pbm", "pam", "jfif",
];

fn txt(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn extension(ruta: &Path) -> String {
    ruta.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// `true` si el formato guarda las capas.
pub fn guarda_capas(ruta: &Path) -> bool {
    extension(ruta) == "ora"
}

pub fn abrir(ruta: &Path) -> Res<Documento> {
    leer(BufReader::new(File::open(ruta).map_err(de_disco)?), &extension(ruta))
}

/// Lee una imagen que ya esta en memoria (portapapeles, descargas).
pub fn abrir_datos(datos: &[u8]) -> Res<Documento> {
    leer(Cursor::new(datos), "")
}

/// El formato se detecta por el contenido. La extension solo decide en TGA, que no tiene marca.
fn leer(mut f: impl BufRead + Seek, ext: &str) -> Res<Documento> {
    let mut inicio = vec![];
    f.by_ref().take(1024).read_to_end(&mut inicio).map_err(de_disco)?;
    f.rewind().map_err(de_disco)?;
    if inicio.starts_with(b"PK") && inicio.windows(16).any(|v| v == b"image/openraster") {
        return leer_ora(f);
    }
    let lector = match tipo(&inicio) {
        "KRA (Krita)" => return formatos::kra(f),
        "AVIF" => formatos::avif,
        "HEIC" => formatos::heic,
        "JPEG XL" => formatos::jxl,
        "PDN (Paint.NET)" => formatos::pdn,
        "PSD (Photoshop)" => formatos::psd,
        "SVG (vectorial)" => formatos::svg,
        _ if ext == "svgz" => formatos::svg,
        _ => {
            let f0 = image::guess_format(&inicio).ok().filter(|f| FORMATOS.contains(f));
            let tga = || (ext == "tga" && !inicio.is_empty()).then_some(ImageFormat::Tga);
            return leer_imagen(f, f0.or_else(tga).ok_or_else(|| no_es_imagen(&inicio))?);
        }
    };
    let mut todo = vec![];
    f.read_to_end(&mut todo).map_err(de_disco)?;
    lector(&todo)
}

/// Ancho y alto de un archivo de imagen, leyendo solo la cabecera.
pub fn medidas(ruta: &Path) -> Option<(usize, usize)> {
    let (w, h) = image::image_dimensions(ruta).ok()?;
    Some((w as usize, h as usize))
}

/// Pixeles por pulgada que declara la cabecera de un PNG o JPG (JFIF).
fn resolucion(mut f: impl BufRead + Seek) -> Option<f32> {
    let mut c = [0; 16];
    f.read_exact(&mut c).ok()?;
    if c.starts_with(b"\x89PNG") {
        f.rewind().ok()?;
        let lector = png::Decoder::new(f).read_info().ok()?;
        let d = lector.info().pixel_dims?;
        return matches!(d.unit, png::Unit::Meter).then(|| ppp_valida(d.xppu as f32 * 0.0254))?;
    }
    if c.starts_with(&[0xFF, 0xD8, 0xFF, 0xE0]) && &c[6..11] == b"JFIF\0" {
        let x = u16::from_be_bytes([c[14], c[15]]) as f32;
        return match c[13] {
            1 => ppp_valida(x),
            2 => ppp_valida(x * 2.54),
            _ => None,
        };
    }
    None
}

fn ppp_valida(v: f32) -> Option<f32> {
    // En PNG va en pixeles por metro: 96 vuelve como 96,012.
    let v = if (v - v.round()).abs() < 0.02 { v.round() } else { v };
    (1.0..=10000.0).contains(&v).then_some(v)
}

fn leer_imagen(mut f: impl BufRead + Seek, formato: ImageFormat) -> Res<Documento> {
    let ppp = resolucion(&mut f);
    f.rewind().map_err(de_disco)?;
    let mut dec = ImageReader::with_format(f, formato).into_decoder().map_err(de_imagen)?;
    let (w, h) = dec.dimensions();
    medir(w, h)?;
    // Las fotos de movil vienen giradas y lo indican aparte.
    let giro = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(de_imagen)?;
    img.apply_orientation(giro);
    let (w, h, pix) = a_pixeles(img);
    let mut d = Documento::de_capas(w, h, vec![Capa::desde_pixeles("Fondo", w, h, &pix)]);
    d.ppp = ppp.unwrap_or(d.ppp);
    Ok(d)
}

/// Calidad de JPG mientras no se elija otra.
pub const CALIDAD: u8 = 95;

/// Extensiones en las que se puede guardar.
const GUARDABLES: [&str; 12] = ["png", "ora", "jpg", "jpeg", "jfif", "webp", "bmp", "gif", "tif", "tiff", "tga", "qoi"];

/// `false` si es de un formato que solo se puede abrir.
pub fn se_guarda(ruta: &Path) -> bool {
    let e = extension(ruta);
    e == "ico" || GUARDABLES.contains(&e.as_str())
}

pub fn es_jpg(ruta: &Path) -> bool {
    matches!(extension(ruta).as_str(), "jpg" | "jpeg" | "jfif")
}

/// Los colores sobre blanco, para los formatos sin transparencia.
pub fn sobre_blanco(doc: &Documento) -> Vec<u8> {
    let v = doc.componer().pixeles();
    let blanco = |p: &Px| {
        let q = crate::mezcla::sobre([255; 4], *p, Mezcla::Normal);
        [q[0], q[1], q[2]]
    };
    v.par_iter().map(blanco).collect::<Vec<_>>().into_flattened()
}

/// Comprime a JPG lo que da `sobre_blanco`.
pub fn jpg(rgb: &[u8], w: usize, h: usize, ppp: f32, calidad: u8) -> Res<Vec<u8>> {
    let mut v = vec![];
    let mut e = JpegEncoder::new_with_quality(&mut v, calidad);
    e.set_pixel_density(PixelDensity::dpi(ppp.round() as u16));
    e.encode(rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).map_err(txt)?;
    Ok(v)
}

/// Guarda segun la extension.
pub fn guardar(doc: &Documento, ruta: &Path) -> Res<()> {
    guardar_con(doc, ruta, CALIDAD)
}

/// `calidad` solo cuenta en JPG, de 1 a 100. Escribe primero a un archivo temporal para no
/// estropear el original si algo falla a medias.
pub fn guardar_con(doc: &Documento, ruta: &Path, calidad: u8) -> Res<()> {
    let mut datos = Cursor::new(vec![]);
    match extension(ruta).as_str() {
        "ora" => escribir_ora(doc, &mut datos)?,
        _ if es_jpg(ruta) => datos = Cursor::new(jpg(&sobre_blanco(doc), doc.w, doc.h, doc.ppp, calidad)?),
        "png" => escribir_png(doc, &mut datos)?,
        "ico" if doc.w > 256 || doc.h > 256 => {
            return Err("Un icono ICO puede medir como mucho 256 × 256 píxeles. Cambia antes el tamaño.".into());
        }
        e => {
            let f = ImageFormat::from_extension(e).filter(|_| se_guarda(ruta)).ok_or_else(|| {
                format!("No se puede guardar como «.{e}». Usa PNG, JPG, WebP, BMP, GIF, TIFF, TGA, QOI, ICO u ORA.")
            })?;
            a_imagen(&doc.componer()).write_to(&mut datos, f).map_err(txt)?;
        }
    }
    let carpeta = ruta.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let nombre = ruta.file_name().ok_or("Falta el nombre del archivo")?.to_string_lossy();
    // Si es un enlace simbolico se respeta el destino.
    let final_ = std::fs::canonicalize(ruta).unwrap_or_else(|_| ruta.to_owned());
    let tmp = final_.parent().unwrap_or(carpeta).join(format!(".{nombre}.{}.tmp", std::process::id()));
    let r = std::fs::write(&tmp, datos.get_ref()).and_then(|()| {
        if let Ok(m) = std::fs::metadata(&final_) {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        std::fs::rename(&tmp, &final_)
    });
    if r.is_err() {
        _ = std::fs::remove_file(&tmp);
    }
    r.map_err(de_disco)
}

fn a_pixeles(img: DynamicImage) -> (usize, usize, Vec<Px>) {
    let img = img.into_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    (w, h, img.pixels().map(|p| p.0).collect())
}

fn a_imagen(c: &Capa) -> RgbaImage {
    RgbaImage::from_raw(c.w as u32, c.h as u32, c.pixeles().as_flattened().to_vec()).unwrap()
}

fn png(img: &RgbaImage) -> Res<Vec<u8>> {
    let mut v = Cursor::new(vec![]);
    img.write_to(&mut v, ImageFormat::Png).map_err(txt)?;
    Ok(v.into_inner())
}

/// La imagen compuesta, con su resolucion (bloque pHYs).
fn escribir_png(doc: &Documento, salida: impl Write) -> Res<()> {
    let mut e = png::Encoder::new(salida, doc.w as u32, doc.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let n = (doc.ppp / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions { xppu: n, yppu: n, unit: png::Unit::Meter }));
    let mut w = e.write_header().map_err(txt)?;
    w.write_image_data(doc.componer().pixeles().as_flattened()).map_err(txt)?;
    w.finish().map_err(txt)
}

fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

fn escribir_ora(doc: &Documento, salida: impl Write + Seek) -> Res<()> {
    let mut z = ZipWriter::new(salida);
    // Los PNG ya van comprimidos.
    let op = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut poner = |nombre: &str, datos: &[u8]| -> Res<()> {
        z.start_file(nombre, op).map_err(txt)?;
        z.write_all(datos).map_err(txt)
    };
    poner("mimetype", b"image/openraster")?;
    let pngs: Vec<Vec<u8>> = doc.capas.par_iter().map(|c| png(&a_imagen(c))).collect::<Res<_>>()?;
    let mut pila = String::new();
    for (i, (c, datos)) in doc.capas.iter().zip(&pngs).enumerate().rev() {
        poner(&format!("data/capa{i}.png"), datos)?;
        pila += &format!(
            "  <layer name=\"{}\" src=\"data/capa{i}.png\" x=\"0\" y=\"0\" opacity=\"{:.4}\" visibility=\"{}\" composite-op=\"{}\"{}/>\n",
            xml(&c.nombre),
            c.opacidad as f32 / 255.0,
            if c.visible { "visible" } else { "hidden" },
            c.mezcla.ora(),
            if i == doc.activa { " selected=\"true\"" } else { "" },
        );
    }
    let stack = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<image version=\"0.0.3\" w=\"{}\" h=\"{}\" xres=\"{res}\" yres=\"{res}\">\n <stack>\n{pila} </stack>\n</image>\n",
        doc.w,
        doc.h,
        res = doc.ppp.round()
    );
    poner("stack.xml", stack.as_bytes())?;
    let todo = a_imagen(&doc.componer());
    poner("mergedimage.png", &png(&todo)?)?;
    let k = (256.0 / doc.w.max(doc.h) as f32).min(1.0);
    let lado = |n: usize| ((n as f32 * k) as u32).max(1);
    poner("Thumbnails/thumbnail.png", &png(&image::imageops::thumbnail(&todo, lado(doc.w), lado(doc.h)))?)?;
    z.finish().map_err(txt)?;
    Ok(())
}

fn leer_ora(f: impl Read + Seek) -> Res<Documento> {
    let mut z = ZipArchive::new(f).map_err(danada)?;
    let mut s = String::new();
    z.by_name("stack.xml").map_err(danada)?.read_to_string(&mut s).map_err(danada)?;
    let x = roxmltree::Document::parse(&s).map_err(danada)?;
    let raiz = x.root_element();
    let lado = |a: &str| raiz.attribute(a).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let (w, h) = medir(lado("w"), lado("h"))?;
    let mut capas = vec![];
    let mut activa = None;
    // En el archivo la primera capa es la de arriba. Los grupos se deshacen.
    for n in raiz.descendants().filter(|n| n.has_tag_name("layer")) {
        let atr = |a: &str| n.attribute(a);
        let entero = |a: &str| atr(a).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let mut datos = vec![];
        let src = atr("src").ok_or("El archivo está dañado: una capa no indica su imagen.")?;
        z.by_name(src).map_err(danada)?.read_to_end(&mut datos).map_err(danada)?;
        let img = image::load_from_memory_with_format(&datos, ImageFormat::Png).map_err(danada)?;
        let (cw, ch, pix) = a_pixeles(img);
        let mut c = Capa::desde_pixeles(atr("name").unwrap_or("Capa"), cw, ch, &pix);
        let (dx, dy) = (entero("x"), entero("y"));
        if (cw, ch, dx, dy) != (w, h, 0, 0) {
            let a = crate::Area::new(-dx, -dy, w as i32 - dx, h as i32 - dy);
            c = c.con_pixeles(w, h, &c.extraer(a));
        }
        c.opacidad = (atr("opacity").and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0) * 255.0).round() as u8;
        c.visible = atr("visibility") != Some("hidden");
        c.mezcla = Mezcla::desde_ora(atr("composite-op").unwrap_or(""));
        if atr("selected") == Some("true") {
            activa = Some(capas.len());
        }
        capas.push(c);
    }
    if capas.is_empty() {
        return Err("El archivo no tiene ninguna capa.".into());
    }
    capas.reverse();
    let n = capas.len();
    let mut d = Documento::de_capas(w, h, capas);
    if let Some(i) = activa {
        d.activa = n - 1 - i;
    }
    d.ppp = raiz.attribute("xres").and_then(|v| v.parse().ok()).and_then(ppp_valida).unwrap_or(d.ppp);
    Ok(d)
}

/// Los colores de un JPG recien comprimido, para la vista previa.
pub fn leer_jpg(datos: &[u8]) -> Option<Vec<u8>> {
    Some(image::load_from_memory_with_format(datos, ImageFormat::Jpeg).ok()?.into_rgb8().into_raw())
}
