//! Imagenes que llegan de fuera: portapapeles, archivos soltados y paginas web.
//! Todo lo de aqui puede tardar, asi que se llama desde otro hilo.
use base64::Engine;
use nucleo::{Documento, archivo};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

const MAX_DESCARGA: u64 = 200 << 20;

#[derive(Clone, PartialEq, Debug)]
pub enum Origen {
    Archivo(PathBuf),
    Web(String),
    Datos(Vec<u8>),
}

/// Una imagen ya leida. Tiene ruta solo si venia de un archivo.
pub struct Traida {
    pub nombre: String,
    pub ruta: Option<PathBuf>,
    pub doc: Documento,
}

impl Traida {
    pub fn de_pixeles(w: usize, h: usize, pix: &[nucleo::Px]) -> Self {
        let capa = nucleo::Capa::desde_pixeles("Imagen", w, h, pix);
        Self { nombre: "Imagen".into(), ruta: None, doc: Documento::de_capas(w, h, vec![capa]) }
    }
}

/// Algo que no se pudo leer, y por que.
#[derive(Clone, PartialEq, Debug)]
pub struct Fallo {
    /// Nombre del archivo o enlace; vacio si no tiene.
    pub que: String,
    pub motivo: String,
}

/// Resultado de leer varias cosas a la vez.
#[derive(Default)]
pub struct Lote {
    pub imagenes: Vec<Traida>,
    pub fallos: Vec<Fallo>,
}

impl Lote {
    pub fn fallo(que: impl Into<String>, motivo: impl Into<String>) -> Self {
        Self { imagenes: vec![], fallos: vec![Fallo { que: que.into(), motivo: motivo.into() }] }
    }
}

/// Busca imagenes en un texto: rutas, `file://`, enlaces web y `data:`, uno por linea.
pub fn en_texto(texto: &str) -> Vec<Origen> {
    texto.lines().filter_map(una_linea).collect()
}

fn una_linea(l: &str) -> Option<Origen> {
    let l = l.trim().trim_matches(['"', '\'']).trim_end_matches('\0');
    let sin_codigo = |s: &str| percent_encoding::percent_decode_str(s).decode_utf8().ok().map(|s| s.into_owned());
    if let Some(r) = l.strip_prefix("file://") {
        // Entre `file://` y la ruta puede venir el nombre del equipo.
        let ruta = &r[r.find('/')?..];
        return Some(Origen::Archivo(sin_codigo(ruta)?.into()));
    }
    if l.starts_with("http://") || l.starts_with("https://") {
        return (!l.contains(' ')).then(|| Origen::Web(l.into()));
    }
    if let Some(d) = l.strip_prefix("data:image/") {
        let (tipo, datos) = d.split_once(',')?;
        let datos = datos.trim();
        return tipo
            .ends_with(";base64")
            .then(|| base64::prelude::BASE64_STANDARD.decode(datos).ok())?
            .map(Origen::Datos);
    }
    if let Some(r) = l.strip_prefix("~/") {
        return Some(Origen::Archivo(PathBuf::from(std::env::var_os("HOME")?).join(r)));
    }
    l.starts_with('/').then(|| Origen::Archivo(l.into()))
}

/// Direccion de la primera imagen de un trozo de HTML (lo que copian y arrastran los navegadores).
pub fn en_html(html: &str) -> Option<Origen> {
    let img = &html[html.find("<img").or_else(|| html.find("<IMG"))?..];
    let img = &img[..img.find('>').unwrap_or(img.len())];
    let src = &img[img.find("src=")? + 4..];
    let comilla = src.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let src = src[1..].split(comilla).next()?;
    una_linea(&src.replace("&amp;", "&"))
}

pub fn leer(o: Origen) -> Result<Traida, Fallo> {
    let (nombre, ruta, doc) = match o {
        Origen::Archivo(r) => {
            let nombre = r.file_name().unwrap_or(r.as_os_str()).to_string_lossy().into_owned();
            let doc = archivo::abrir(&r);
            (nombre, Some(r), doc)
        }
        Origen::Datos(d) => ("Imagen".into(), None, archivo::abrir_datos(&d)),
        Origen::Web(u) => {
            let fin = u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
            let doc = descargar(&u).and_then(|d| {
                let pista = "\nEn el navegador, prueba con «Copiar imagen» en lugar de copiar el enlace.";
                archivo::abrir_datos(&d).map_err(|e| e + pista)
            });
            (if fin.is_empty() { u } else { fin.into() }, None, doc)
        }
    };
    match doc {
        Ok(doc) => Ok(Traida { nombre, ruta, doc }),
        Err(motivo) => Err(Fallo { que: nombre, motivo }),
    }
}

fn descargar(u: &str) -> Result<Vec<u8>, String> {
    let agente: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    let mut r = agente.get(u).header("User-Agent", "Mozilla/5.0").call().map_err(de_red)?;
    let mut v = vec![];
    let leido = r.body_mut().as_reader().take(MAX_DESCARGA).read_to_end(&mut v);
    leido.map_err(|_| "La descarga se cortó a la mitad.")?;
    Ok(v)
}

fn de_red(e: ureq::Error) -> String {
    use ureq::Error::*;
    match e {
        StatusCode(404 | 410) => "La imagen ya no está en esa dirección.".into(),
        StatusCode(401 | 403) => "La página no deja descargarla desde fuera del navegador.".into(),
        StatusCode(n) => format!("La página respondió con un error ({n})."),
        Timeout(_) => "La página tardó demasiado en responder.".into(),
        HostNotFound | ConnectionFailed | Io(_) => "No se pudo conectar. Revisa tu conexión a internet.".into(),
        e => format!("No se pudo descargar: {e}"),
    }
}

pub fn leer_todas(v: Vec<Origen>) -> Lote {
    let mut l = Lote::default();
    for r in v.into_iter().map(leer) {
        match r {
            Ok(t) => l.imagenes.push(t),
            Err(f) => l.fallos.push(f),
        }
    }
    l
}

/// Lo que haya en el portapapeles: imagen, archivos copiados o el texto de una ruta o enlace.
/// El lote queda vacio si no hay nada que sirva.
pub fn portapapeles() -> Lote {
    let mut c = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(e) => return Lote::fallo("", format!("El sistema no deja leer el portapapeles: {e}")),
    };
    if let Ok(i) = c.get_image() {
        return Lote { imagenes: vec![Traida::de_pixeles(i.width, i.height, i.bytes.as_chunks().0)], fallos: vec![] };
    }
    if let Ok(v) = c.get().file_list()
        && !v.is_empty()
    {
        return leer_todas(v.into_iter().map(Origen::Archivo).collect());
    }
    let mut v = c.get_text().map(|t| en_texto(&t)).unwrap_or_default();
    if v.is_empty() {
        v.extend(c.get().html().ok().and_then(|h| en_html(&h)));
    }
    leer_todas(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_lo_que_copian_otros_programas() {
        let archivo = |r: &str| Origen::Archivo(r.into());
        assert_eq!(en_texto("/tmp/a b.png"), [archivo("/tmp/a b.png")]);
        assert_eq!(en_texto("\"/tmp/a.png\"\n"), [archivo("/tmp/a.png")]);
        // text/uri-list y lo que agregan los gestores de archivos.
        let lista = "# comentario\r\nfile:///home/x/foto%20%C3%B1.png\r\nfile://equipo/tmp/b.jpg\r\n";
        assert_eq!(en_texto(lista), [archivo("/home/x/foto ñ.png"), archivo("/tmp/b.jpg")]);
        assert_eq!(en_texto("copy\nfile:///tmp/a.png"), [archivo("/tmp/a.png")]);
        assert_eq!(en_texto("https://x.org/a.png?b=1"), [Origen::Web("https://x.org/a.png?b=1".into())]);
        assert_eq!(en_texto("data:image/png;base64,AAEC"), [Origen::Datos(vec![0, 1, 2])]);
        assert!(en_texto("hola, esto es un texto cualquiera\nhttps y nada mas").is_empty());
        assert_eq!(
            en_html("<meta charset=utf-8><a href='x'><img alt=\"y\" src=\"https://x.org/i?a=1&amp;b=2\"></a>"),
            Some(Origen::Web("https://x.org/i?a=1&b=2".into()))
        );
        assert_eq!(en_html("<p>nada</p>"), None);
    }

    #[test]
    fn lee_archivos_y_datos() {
        let dir = std::env::temp_dir().join(format!("pintwea-traer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = dir.join("foto ñ.png");
        archivo::guardar(&Documento::nuevo(12, 7, Some([1, 2, 3, 255])), &r).unwrap();
        let datos = Origen::Datos(std::fs::read(&r).unwrap());
        let falta = Origen::Archivo(dir.join("no-existe.png"));
        let video = dir.join("clip.png");
        std::fs::write(&video, b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2").unwrap();
        let l = leer_todas(vec![falta, Origen::Archivo(r.clone()), Origen::Archivo(video), datos]);
        let v = l.imagenes;
        assert_eq!(v.iter().map(|t| (t.doc.w, t.doc.h)).collect::<Vec<_>>(), [(12, 7); 2]);
        assert_eq!((v[0].nombre.as_str(), &v[0].ruta), ("foto ñ.png", &Some(r)));
        let f: Vec<_> = l.fallos.iter().map(|f| (f.que.as_str(), &f.motivo[..9])).collect();
        assert_eq!(f, [("no-existe.png", "No existe"), ("clip.png", "Es un vid")]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
