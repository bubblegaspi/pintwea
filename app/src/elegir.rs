//! Elegir un archivo con el selector del sistema. En Linux se habla directamente con el portal:
//! asi se sabe que tipo se eligio al guardar, y la extension la pone el programa.
use nucleo::archivo;
use std::path::{Path, PathBuf};

pub struct Tipo {
    pub nombre: &'static str,
    /// La primera es la que se pone al guardar.
    pub extensiones: &'static [&'static str],
}

/// En los que se puede guardar, en el orden de la lista del selector.
pub const TIPOS: [Tipo; 10] = [
    Tipo { nombre: "PNG (.png)", extensiones: &["png"] },
    Tipo { nombre: "OpenRaster, conserva las capas (.ora)", extensiones: &["ora"] },
    Tipo { nombre: "JPG (.jpg)", extensiones: &["jpg", "jpeg", "jfif"] },
    Tipo { nombre: "WebP sin pérdida (.webp)", extensiones: &["webp"] },
    Tipo { nombre: "BMP (.bmp)", extensiones: &["bmp"] },
    Tipo { nombre: "GIF (.gif)", extensiones: &["gif"] },
    Tipo { nombre: "TIFF (.tif)", extensiones: &["tif", "tiff"] },
    Tipo { nombre: "TGA (.tga)", extensiones: &["tga"] },
    Tipo { nombre: "QOI (.qoi)", extensiones: &["qoi"] },
    Tipo { nombre: "Icono, hasta 256 × 256 (.ico)", extensiones: &["ico"] },
];

/// Posicion en `TIPOS` de una extension, sin importar las mayusculas.
pub fn tipo_de(extension: &str) -> Option<usize> {
    TIPOS.iter().position(|t| t.extensiones.iter().any(|e| e.eq_ignore_ascii_case(extension)))
}

/// La ruta con la extension del tipo elegido. Si se escribio una en la que se puede guardar, manda
/// esa. Lo que haya tras un punto que no sea de imagen es parte del nombre: «foto v1.2».
pub fn con_extension(ruta: &Path, tipo: usize) -> PathBuf {
    if archivo::se_guarda(ruta) {
        return ruta.to_owned();
    }
    let e = ruta.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let base = if archivo::EXTENSIONES.contains(&e.as_str()) { ruta.with_extension("") } else { ruta.to_owned() };
    let mut nombre = base.into_os_string();
    // «foto.» no acaba en dos puntos.
    if !nombre.to_string_lossy().ends_with('.') {
        nombre.push(".");
    }
    nombre.push(TIPOS[tipo].extensiones[0]);
    nombre.into()
}

pub fn abrir(padre: &str) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    match portal::abrir(padre) {
        Ok(r) => return r,
        Err(e) => eprintln!("El selector del sistema no responde ({e}); se prueba otro"),
    }
    let _ = padre;
    rfd::FileDialog::new()
        .set_title("Abrir imagen")
        .add_filter("Imágenes", &archivo::EXTENSIONES)
        .add_filter("Todos los archivos", &["*"])
        .pick_file()
}

/// Lo elegido tal cual y la posicion del tipo en `TIPOS`. `nombre` va sin extension.
pub fn guardar(padre: &str, nombre: &str, carpeta: Option<&Path>, tipo: usize) -> Option<(PathBuf, usize)> {
    #[cfg(target_os = "linux")]
    match portal::guardar(padre, nombre, carpeta, tipo) {
        Ok(r) => return r,
        Err(e) => eprintln!("El selector del sistema no responde ({e}); se prueba otro"),
    }
    let _ = padre;
    // Aqui no se sabe que tipo se elige: el que se propone va el primero.
    let mut d = rfd::FileDialog::new().set_title("Guardar imagen").set_file_name(nombre);
    let resto = (0..TIPOS.len()).filter(|i| *i != tipo);
    for t in std::iter::once(tipo).chain(resto).map(|i| &TIPOS[i]) {
        d = d.add_filter(t.nombre, t.extensiones);
    }
    if let Some(c) = carpeta {
        d = d.set_directory(c);
    }
    d.save_file().map(|r| (r, tipo))
}

#[cfg(target_os = "linux")]
mod portal {
    use super::*;
    use percent_encoding::percent_decode_str;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    const DESTINO: &str = "org.freedesktop.portal.Desktop";
    type Filtro = (String, Vec<(u32, String)>);
    type Datos = HashMap<String, OwnedValue>;

    /// Los patrones distinguen mayusculas: «*.[pP][nN][gG]» sirve tambien para FOTO.PNG.
    fn filtro(nombre: &str, extensiones: &[&str]) -> Filtro {
        let letra = |c: char| match c.is_ascii_alphabetic() {
            true => format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()),
            false => c.to_string(),
        };
        let patron = |e: &&str| (0, format!("*.{}", e.chars().map(letra).collect::<String>()));
        (nombre.into(), extensiones.iter().map(patron).collect())
    }

    /// Muestra el selector y espera. `None` si se cancela.
    fn pedir(metodo: &str, padre: &str, titulo: &str, mut op: HashMap<&str, Value>) -> zbus::Result<Option<Datos>> {
        static CUENTA: AtomicU32 = AtomicU32::new(0);
        let con = Connection::session()?;
        let ficha = format!("pintwea{}", CUENTA.fetch_add(1, Relaxed));
        let quien = con.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        // Se escucha antes de pedir, para no perder una respuesta muy rapida.
        let camino = format!("/org/freedesktop/portal/desktop/request/{quien}/{ficha}");
        let mut respuestas =
            Proxy::new(&con, DESTINO, camino, "org.freedesktop.portal.Request")?.receive_signal("Response")?;
        op.insert("handle_token", ficha.into());
        let selector =
            Proxy::new(&con, DESTINO, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser")?;
        let _: OwnedObjectPath = selector.call(metodo, &(padre, titulo, op))?;
        let Some(m) = respuestas.next() else { return Ok(None) };
        let (codigo, datos): (u32, Datos) = m.body().deserialize()?;
        Ok((codigo == 0).then_some(datos))
    }

    pub fn ruta(datos: &Datos) -> Option<PathBuf> {
        let v: Vec<String> = datos.get("uris")?.try_clone().ok()?.try_into().ok()?;
        let r = v.first()?.strip_prefix("file://")?;
        Some(OsString::from_vec(percent_decode_str(r).collect()).into())
    }

    pub fn abrir(padre: &str) -> zbus::Result<Option<PathBuf>> {
        let filtros =
            vec![filtro("Imágenes", &archivo::EXTENSIONES), ("Todos los archivos".into(), vec![(0, "*".into())])];
        let op = HashMap::from([("filters", filtros.into())]);
        Ok(pedir("OpenFile", padre, "Abrir imagen", op)?.as_ref().and_then(ruta))
    }

    pub fn guardar(
        padre: &str,
        nombre: &str,
        carpeta: Option<&Path>,
        tipo: usize,
    ) -> zbus::Result<Option<(PathBuf, usize)>> {
        let filtros: Vec<Filtro> = TIPOS.iter().map(|t| filtro(t.nombre, t.extensiones)).collect();
        let mut op: HashMap<&str, Value> = HashMap::from([
            ("current_filter", filtros[tipo].clone().into()),
            ("filters", filtros.into()),
            ("current_name", nombre.into()),
        ]);
        if let Some(c) = carpeta {
            let mut c = c.as_os_str().as_bytes().to_vec();
            c.push(0);
            op.insert("current_folder", c.into());
        }
        let Some(datos) = pedir("SaveFile", padre, "Guardar imagen", op)? else { return Ok(None) };
        let elegido = datos.get("current_filter").and_then(|f| Filtro::try_from(f.try_clone().ok()?).ok());
        let elegido = elegido.and_then(|f| TIPOS.iter().position(|t| t.nombre == f.0));
        Ok(ruta(&datos).map(|r| (r, elegido.unwrap_or(tipo))))
    }

    #[cfg(test)]
    #[test]
    fn filtros_y_rutas_del_portal() {
        assert_eq!(filtro("x", &["jp2"]).1, [(0, "*.[jJ][pP]2".to_string())]);
        let uris = Value::from(vec!["file:///tmp/a%20%C3%B1.png".to_string()]);
        let datos = HashMap::from([("uris".to_string(), OwnedValue::try_from(uris).unwrap())]);
        assert_eq!(ruta(&datos), Some("/tmp/a ñ.png".into()));
    }
}

/// Como llama el sistema a esta ventana, para que el selector se abra flotando encima y no como
/// otra ventana mas. Hay que soltarla antes de que se cierre la ventana.
#[cfg(target_os = "linux")]
pub mod ventana {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_backend::client::{Backend, ObjectId};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
    use wayland_protocols::xdg::foreign::zv2::client::zxdg_exported_v2::{self, ZxdgExportedV2};
    use wayland_protocols::xdg::foreign::zv2::client::zxdg_exporter_v2::ZxdgExporterV2;

    pub struct Ventana {
        pub nombre: String,
        _wayland: Option<Exportada>,
    }

    struct Exportada {
        objeto: ZxdgExportedV2,
        con: Connection,
        _cola: EventQueue<Nombre>,
    }

    impl Drop for Exportada {
        fn drop(&mut self) {
            self.objeto.destroy();
            _ = self.con.flush();
        }
    }

    #[derive(Default)]
    struct Nombre(String);

    pub fn nombrar(cc: &eframe::CreationContext<'_>) -> Option<Ventana> {
        match (cc.window_handle().ok()?.as_raw(), cc.display_handle().ok()?.as_raw()) {
            (RawWindowHandle::Xlib(v), _) => Some(Ventana { nombre: format!("x11:{:x}", v.window), _wayland: None }),
            (RawWindowHandle::Xcb(v), _) => Some(Ventana { nombre: format!("x11:{:x}", v.window), _wayland: None }),
            (RawWindowHandle::Wayland(v), RawDisplayHandle::Wayland(d)) => {
                // SAFETY: son la conexion y la superficie de esta ventana, que siguen abiertas
                // mientras exista la `Ventana`: `on_exit` la suelta antes.
                let (con, id) = unsafe {
                    let con = Connection::from_backend(Backend::from_foreign_display(d.display.as_ptr().cast()));
                    (con, ObjectId::from_ptr(WlSurface::interface(), v.surface.as_ptr().cast()).ok()?)
                };
                let superficie = WlSurface::from_id(&con, id).ok()?;
                let (globales, mut cola) = registry_queue_init::<Nombre>(&con).ok()?;
                let q = cola.handle();
                let exportador: ZxdgExporterV2 = globales.bind(&q, 1..=1, ()).ok()?;
                let objeto = exportador.export_toplevel(&superficie, &q, ());
                let mut nombre = Nombre::default();
                let r = cola.roundtrip(&mut nombre);
                exportador.destroy();
                let exportada = Exportada { objeto, con, _cola: cola };
                (r.is_ok() && !nombre.0.is_empty())
                    .then(|| Ventana { nombre: format!("wayland:{}", nombre.0), _wayland: Some(exportada) })
            }
            _ => None,
        }
    }

    impl Dispatch<ZxdgExportedV2, ()> for Nombre {
        fn event(
            s: &mut Self,
            _: &ZxdgExportedV2,
            e: zxdg_exported_v2::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zxdg_exported_v2::Event::Handle { handle } = e {
                s.0 = handle;
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nombre {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    wayland_client::delegate_noop!(Nombre: ZxdgExporterV2);
}
