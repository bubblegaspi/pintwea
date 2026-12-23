//! JPEG XL, SVG, Krita y HEIC.
use super::{Res, medir, una_capa};
use crate::fallos::danada;
use crate::mezcla::despremultiplicar;
use crate::{Documento, Px};
use jxl_oxide::{EnumColourEncoding, JxlImage, RenderingIntent};
use resvg::{tiny_skia, usvg};
use std::io::{ErrorKind, Read, Seek};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use usvg::{FontdbResolver, fontdb::Database};

pub fn jxl(datos: &[u8]) -> Res<Documento> {
    let mut i = JxlImage::read_with_defaults(datos).map_err(danada)?;
    let (w, h) = medir(i.width(), i.height())?;
    if !i.pixel_format().is_grayscale() {
        i.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative));
    }
    let r = i.render_frame(0).map_err(danada)?;
    let mut s = r.stream();
    let n = s.channels() as usize;
    if i.pixel_format().has_black() || (s.width() as usize, s.height() as usize) != (w, h) {
        return Err("Usa una variante de JPEG XL que no se puede leer.".into());
    }
    let mut v = vec![0u8; w * h * n];
    s.write_to_buffer(&mut v);
    let pix: Vec<Px> = (v.chunks(n))
        .map(|p| match *p {
            [g] => [g, g, g, 255],
            [g, a] => [g, g, g, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a, ..] => [r, g, b, a],
            [] => crate::NADA,
        })
        .collect();
    Ok(una_capa(w, h, &pix))
}

/// Dibuja el SVG al tamano que declara.
pub fn svg(datos: &[u8]) -> Res<Documento> {
    // Las fuentes del sistema solo se buscan si el dibujo tiene texto.
    static LETRAS: OnceLock<FontdbResolver> = OnceLock::new();
    let letras = LETRAS.get_or_init(|| {
        FontdbResolver::new(|| {
            let mut l = Database::new();
            l.load_system_fonts();
            l
        })
    });
    let mut de = usvg::Resolvers { font: letras, ..Default::default() };
    // Uno bajado de internet no debe poder meter archivos del disco en la imagen.
    de.image_href.resolve_string = Box::new(|_, _, _| None);
    let t = usvg::Tree::from_data(datos, &usvg::Options::default(), &de);
    let t = t.map_err(|_| "El dibujo SVG está dañado o no se entiende.")?;
    let (w, h) = medir(t.size().width().ceil() as usize, t.size().height().ceil() as usize)?;
    let mut m = tiny_skia::Pixmap::new(w as u32, h as u32).ok_or("No hay memoria suficiente para abrir la imagen.")?;
    resvg::render(&t, tiny_skia::Transform::identity(), &mut m.as_mut());
    let pix: Vec<Px> = (m.pixels().iter())
        .map(|p| despremultiplicar([p.red(), p.green(), p.blue(), p.alpha()].map(|v| v as f32)))
        .collect();
    Ok(una_capa(w, h, &pix))
}

/// Krita guarda la imagen ya compuesta en un PNG. Sus capas usan un formato propio.
pub fn kra(f: impl Read + Seek) -> Res<Documento> {
    let mut z = zip::ZipArchive::new(f).map_err(danada)?;
    let mut v = vec![];
    let mut png = z
        .by_name("mergedimage.png")
        .map_err(|_| "Krita lo guardó sin la imagen compuesta. Ábrelo en Krita y expórtalo a PNG u ORA.")?;
    png.read_to_end(&mut v).map_err(danada)?;
    crate::archivo::abrir_datos(&v)
}

/// No hay un lector libre que se pueda incluir, asi que se usa el programa de libheif si esta.
pub fn heic(datos: &[u8]) -> Res<Documento> {
    let dir = std::env::temp_dir().join(format!("heic-{}-{:p}", std::process::id(), datos));
    std::fs::create_dir(&dir).map_err(crate::fallos::de_disco)?;
    let r = (|| {
        let (entra, sale) = (dir.join("a.heic"), dir.join("a.png"));
        std::fs::write(&entra, datos).map_err(crate::fallos::de_disco)?;
        for programa in ["heif-dec", "heif-convert"] {
            let c = Command::new(programa).arg(&entra).arg(&sale).stdout(Stdio::null()).stderr(Stdio::null()).status();
            match c {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Ok(s) if s.success() => return crate::archivo::abrir(&sale),
                _ => return Err(danada("")),
            }
        }
        Err("Para abrir fotos HEIC hace falta el paquete «libheif» (en otras distribuciones, «libheif-examples»)."
            .into())
    })();
    _ = std::fs::remove_dir_all(&dir);
    r
}
