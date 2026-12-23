//! Mensajes de error que dicen que paso y que hacer, en lugar de los de cada libreria.
use image::ImageError;
use std::io::{self, ErrorKind};

pub const FORMATOS: &str = "PNG, JPG, WebP, GIF, BMP, TIFF, AVIF, SVG, PSD, PDN y ORA, entre otros";

enum Clase {
    /// Es una imagen, pero de un formato que no se sabe leer.
    Imagen(&'static str),
    Otra(&'static str),
}

/// Reconoce el tipo de archivo por su comienzo; el nombre puede mentir.
fn reconocer(b: &[u8]) -> Option<Clase> {
    use Clase::*;
    let tiene = |s: &str| b.windows(s.len()).any(|v| v == s.as_bytes());
    let en = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    if en(4, b"ftyp") {
        // Todos comparten envoltorio: la marca dice que hay dentro.
        return Some(match b.get(8..12).unwrap_or_default() {
            b"avif" | b"avis" => Imagen("AVIF"),
            b"mif1" | b"msf1" if tiene("avif") => Imagen("AVIF"),
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" => Imagen("HEIC"),
            b"crx " => Imagen("RAW de cámara"),
            b"M4A " | b"M4B " => Otra("un archivo de audio"),
            _ => Otra("un video"),
        });
    }
    let inicios: [(&[u8], Clase); 29] = [
        (b"PDN3", Imagen("PDN (Paint.NET)")),
        (b"\x1A\x45\xDF\xA3", Otra("un video")),
        (b"\x30\x26\xB2\x75", Otra("un video")),
        (b"FLV\x01", Otra("un video")),
        (b"\0\0\x01\xBA", Otra("un video")),
        (b"\0\0\x01\xB3", Otra("un video")),
        (b"ID3", Otra("un archivo de audio")),
        (b"\xFF\xFB", Otra("un archivo de audio")),
        (b"\xFF\xF3", Otra("un archivo de audio")),
        (b"\xFF\xF1", Otra("un archivo de audio")),
        (b"fLaC", Otra("un archivo de audio")),
        (b"OggS", Otra("un archivo de audio o video")),
        (b"%PDF", Otra("un documento PDF")),
        (b"8BPS", Imagen("PSD (Photoshop)")),
        (b"gimp xcf", Imagen("XCF (GIMP)")),
        (b"II*\0", Imagen("TIFF")),
        (b"MM\0*", Imagen("TIFF")),
        (b"\0\0\x01\0", Imagen("ICO")),
        (b"\xFF\x0A", Imagen("JPEG XL")),
        (b"\0\0\0\x0CJXL ", Imagen("JPEG XL")),
        (b"\0\0\0\x0CjP  ", Imagen("JPEG 2000")),
        (b"qoif", Imagen("QOI")),
        (b"BLENDER", Otra("un archivo de Blender")),
        (b"7z\xBC\xAF", Otra("un archivo comprimido")),
        (b"Rar!", Otra("un archivo comprimido")),
        (b"\x1F\x8B", Otra("un archivo comprimido")),
        (b"\xFD7zXZ", Otra("un archivo comprimido")),
        (b"\x28\xB5\x2F\xFD", Otra("un archivo comprimido")),
        (b"\x7FELF", Otra("un programa")),
    ];
    if let Some((_, c)) = inicios.into_iter().find(|(s, _)| b.starts_with(s)) {
        return Some(c);
    }
    if b.starts_with(b"RIFF") {
        return Some(Otra(if en(8, b"WAVE") { "un archivo de audio" } else { "un video" }));
    }
    if b.starts_with(b"PK") {
        return Some(if tiene("application/x-krita") {
            Imagen("KRA (Krita)")
        } else {
            Otra("un archivo comprimido o un documento")
        });
    }
    if en(0, b"\x47") && en(188, b"\x47") {
        return Some(Otra("un video"));
    }
    // Puede quedar una letra cortada al final.
    let texto = match std::str::from_utf8(b) {
        Ok(t) => t,
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&b[..e.valid_up_to()]).unwrap_or(""),
        Err(_) => return None,
    };
    if texto.contains('\0') {
        return None;
    }
    let texto = texto.to_lowercase();
    Some(if texto.contains("<!doctype html") || texto.contains("<html") {
        Otra("una página web")
    } else if texto.contains("<svg") {
        Imagen("SVG (vectorial)")
    } else {
        Otra("un archivo de texto")
    })
}

/// Nombre del formato si es una imagen conocida, o vacio.
pub(crate) fn tipo(inicio: &[u8]) -> &'static str {
    match reconocer(inicio) {
        Some(Clase::Imagen(f)) => f,
        _ => "",
    }
}

/// Por que no se puede abrir un archivo que empieza con `inicio`.
pub(crate) fn no_es_imagen(inicio: &[u8]) -> String {
    if inicio.is_empty() {
        return "El archivo está vacío.".into();
    }
    match reconocer(inicio) {
        Some(Clase::Imagen(f)) => {
            format!("Es una imagen {f}, un formato que todavía no se puede abrir. Prueba a convertirla a PNG.")
        }
        Some(Clase::Otra(q)) => format!("Es {q}, no una imagen. Se pueden abrir {FORMATOS}."),
        None => format!("No se reconoce como imagen. Se pueden abrir {FORMATOS}."),
    }
}

pub(crate) fn danada(_: impl std::fmt::Display) -> String {
    "El archivo está dañado o incompleto.".into()
}

pub(crate) fn de_imagen(e: ImageError) -> String {
    match e {
        ImageError::IoError(e) if e.kind() != ErrorKind::UnexpectedEof => de_disco(e),
        ImageError::Limits(_) => "La imagen es demasiado grande para abrirla.".into(),
        ImageError::Unsupported(_) => "Usa una variante de su formato que no se puede leer.".into(),
        e => danada(e),
    }
}

pub fn de_disco(e: io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "No existe: puede que se haya movido o borrado.".into(),
        ErrorKind::PermissionDenied => "No tienes permiso para acceder a ese archivo o carpeta.".into(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "No queda espacio en el disco.".into(),
        ErrorKind::ReadOnlyFilesystem => "Ese disco es de solo lectura.".into(),
        ErrorKind::IsADirectory => "Es una carpeta, no una imagen.".into(),
        ErrorKind::UnexpectedEof => danada(e),
        _ => format!("Falló el disco: {e}"),
    }
}
