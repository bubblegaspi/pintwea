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

pub fn leer(o: Origen) -> Result<Traida, String> {
    match o {
        Origen::Archivo(r) => {
            let nombre = r.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let doc = archivo::abrir(&r).map_err(|e| format!("{}: {e}", r.display()))?;
            Ok(Traida { nombre, ruta: Some(r), doc })
        }
        Origen::Datos(d) => Ok(Traida { nombre: "Imagen".into(), ruta: None, doc: archivo::abrir_datos(&d)? }),
        Origen::Web(u) => {
            let doc = archivo::abrir_datos(&descargar(&u)?).map_err(|_| format!("{u}\nno es una imagen"))?;
            let fin = u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
            Ok(Traida { nombre: if fin.is_empty() { "Imagen".into() } else { fin.into() }, ruta: None, doc })
        }
    }
}

fn descargar(u: &str) -> Result<Vec<u8>, String> {
    let agente: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    let mut r = agente.get(u).header("User-Agent", "Mozilla/5.0").call().map_err(|e| format!("{u}\n{e}"))?;
    let mut v = vec![];
    r.body_mut().as_reader().take(MAX_DESCARGA).read_to_end(&mut v).map_err(|e| e.to_string())?;
    Ok(v)
}

/// Lee todas y se queda con las que salieron bien; si no salio ninguna devuelve el primer error.
pub fn leer_todas(v: Vec<Origen>) -> Result<Vec<Traida>, String> {
    let mut bien = vec![];
    let mut mal = None;
    for r in v.into_iter().map(leer) {
        match r {
            Ok(t) => bien.push(t),
            Err(e) => mal = mal.or(Some(e)),
        }
    }
    match mal {
        Some(e) if bien.is_empty() => Err(e),
        _ => Ok(bien),
    }
}

/// Lo que haya en el portapapeles: imagen, archivos copiados o el texto de una ruta o enlace.
/// Devuelve una lista vacia si no hay nada que sirva.
pub fn portapapeles() -> Result<Vec<Traida>, String> {
    let mut c = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    if let Ok(i) = c.get_image() {
        let pix = i.bytes.as_chunks::<4>().0;
        let capa = nucleo::Capa::desde_pixeles("Imagen", i.width, i.height, pix);
        let doc = Documento::de_capas(i.width, i.height, vec![capa]);
        return Ok(vec![Traida { nombre: "Imagen".into(), ruta: None, doc }]);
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
        let dir = std::env::temp_dir().join(format!("lienzo-traer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = dir.join("foto ñ.png");
        archivo::guardar(&Documento::nuevo(12, 7, Some([1, 2, 3, 255])), &r).unwrap();
        let datos = Origen::Datos(std::fs::read(&r).unwrap());
        let falta = Origen::Archivo(dir.join("no-existe.png"));
        let v = leer_todas(vec![falta.clone(), Origen::Archivo(r.clone()), datos]).unwrap();
        assert_eq!(v.iter().map(|t| (t.doc.w, t.doc.h)).collect::<Vec<_>>(), [(12, 7); 2]);
        assert_eq!((v[0].nombre.as_str(), &v[0].ruta), ("foto ñ.png", &Some(r)));
        assert!(leer_todas(vec![falta]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
