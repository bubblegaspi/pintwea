//! Arrastrar y soltar en Wayland. La libreria de ventanas (winit) no lo soporta ahi, asi que se
//! escucha al compositor con una cola de eventos propia sobre la misma conexion.
use crate::traer::{self, Fallo, Lote, Origen};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::ffi::c_void;
use std::io::Read;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use wayland_backend::client::Backend;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};

pub enum Aviso {
    /// Hay algo que podemos abrir encima de la ventana (`true`) o ya no.
    Encima(bool),
    Leyendo,
    Soltado(Lote),
}

/// Mantiene vivo el hilo. Al soltarlo, el hilo termina antes de que se cierre la conexion.
pub struct Escucha {
    fin: Option<OwnedFd>,
    hilo: Option<JoinHandle<()>>,
}

impl Drop for Escucha {
    fn drop(&mut self) {
        drop(self.fin.take());
        if let Some(h) = self.hilo.take() {
            _ = h.join();
        }
    }
}

type Tipos = Mutex<Vec<String>>;

struct Estado {
    avisar: Arc<dyn Fn(Aviso) + Send + Sync>,
    actual: Option<WlDataOffer>,
}

/// # Safety
/// `display` debe ser el `wl_display` de la ventana y seguir abierto mientras exista la `Escucha`.
pub unsafe fn escuchar(display: *mut c_void, avisar: impl Fn(Aviso) + Send + Sync + 'static) -> Option<Escucha> {
    // SAFETY: lo garantiza quien llama.
    let con = Connection::from_backend(unsafe { Backend::from_foreign_display(display.cast()) });
    let (globales, cola) = registry_queue_init::<Estado>(&con).ok()?;
    let q = cola.handle();
    let seat: WlSeat = globales.bind(&q, 1..=1, ()).ok()?;
    let gestor: WlDataDeviceManager = globales.bind(&q, 3..=3, ()).ok()?;
    let _ = gestor.get_data_device(&seat, &q, ());
    let (leer, fin) = tuberia().ok()?;
    let estado = Estado { avisar: Arc::new(avisar), actual: None };
    let hilo =
        std::thread::Builder::new().name("soltar".into()).spawn(move || atender(con, cola, estado, leer)).ok()?;
    Some(Escucha { fin: Some(fin), hilo: Some(hilo) })
}

fn atender(con: Connection, mut cola: EventQueue<Estado>, mut estado: Estado, fin: OwnedFd) {
    loop {
        if cola.dispatch_pending(&mut estado).is_err() || con.flush().is_err() {
            return;
        }
        let Some(lectura) = cola.prepare_read() else { continue };
        let fd = lectura.connection_fd();
        let mut v = [PollFd::new(&fd, PollFlags::IN), PollFd::new(&fin, PollFlags::IN)];
        if poll(&mut v, None).is_err() {
            continue;
        }
        if !v[1].revents().is_empty() {
            return;
        }
        if !v[0].revents().is_empty() && lectura.read().is_err() {
            return;
        }
    }
}

/// Formatos que sirven, del mejor al peor. Un enlace es lo ultimo: al arrastrar una imagen que
/// es a la vez un enlace, la direccion suele ser la de la pagina y no la de la imagen.
fn prioridad(tipo: &str) -> Option<u8> {
    Some(match tipo {
        "text/uri-list" => 0,
        "image/png" => 1,
        "image/webp" => 2,
        "image/jpeg" | "image/jpg" => 3,
        "image/bmp" | "image/gif" => 4,
        t if t.starts_with("application/octet-stream;name=") => 5,
        "text/html" => 6,
        "text/x-moz-url" => 7,
        "text/plain;charset=utf-8" => 8,
        "UTF8_STRING" | "text/plain" => 9,
        _ => return None,
    })
}

fn utiles(tipos: &[String]) -> Vec<String> {
    let mut v: Vec<_> = tipos.iter().filter(|t| prioridad(t).is_some()).cloned().collect();
    v.sort_by_key(|t| prioridad(t));
    v
}

/// Algunos programas mandan el texto en UTF-16.
fn a_texto(d: &[u8]) -> String {
    let d = d.strip_prefix(&[0xFF, 0xFE]).unwrap_or(d);
    if d.len() >= 4 && d[1] == 0 && d[3] == 0 {
        let v: Vec<u16> = d.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        String::from_utf16_lossy(&v)
    } else {
        String::from_utf8_lossy(d).into_owned()
    }
}

fn interpretar(tipo: &str, datos: Vec<u8>) -> Vec<Origen> {
    match tipo {
        "text/html" => traer::en_html(&a_texto(&datos)).into_iter().collect(),
        // La segunda linea es el titulo.
        "text/x-moz-url" => traer::en_texto(a_texto(&datos).lines().next().unwrap_or("")),
        t if t.starts_with("text/") || t == "UTF8_STRING" => traer::en_texto(&a_texto(&datos)),
        _ if datos.is_empty() => vec![],
        _ => vec![Origen::Datos(datos)],
    }
}

/// Que no la hereden los programas que se abran: mientras vivieran no se cerraria, y al salir el hilo
/// esperaria con ellos.
fn tuberia() -> rustix::io::Result<(OwnedFd, OwnedFd)> {
    rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)
}

fn recibir(con: &Connection, oferta: &WlDataOffer, tipo: &str) -> Option<Vec<u8>> {
    let (leer, escribir) = tuberia().ok()?;
    oferta.receive(tipo.into(), escribir.as_fd());
    con.flush().ok()?;
    drop(escribir);
    let mut f = std::fs::File::from(leer);
    let mut v = vec![];
    let mut trozo = vec![0; 1 << 16];
    loop {
        // Si el otro programa se cuelga no se espera para siempre.
        let espera = Timespec { tv_sec: 10, tv_nsec: 0 };
        if poll(&mut [PollFd::new(&f, PollFlags::IN)], Some(&espera)).ok()? == 0 {
            return None;
        }
        match f.read(&mut trozo).ok()? {
            0 => return Some(v),
            n => v.extend(&trozo[..n]),
        }
    }
}

fn leer_oferta(con: &Connection, oferta: &WlDataOffer) -> Lote {
    let tipos = utiles(&oferta.data::<Tipos>().unwrap().lock().unwrap());
    let mut enlaces = vec![];
    // Si nada sirve se cuenta lo primero que fallo, que es lo mas cercano a lo que se arrastro.
    let mut fallos: Vec<Fallo> = vec![];
    let mut probar = |v: Vec<Origen>| {
        let l = traer::leer_todas(v);
        if l.imagenes.is_empty() {
            if fallos.is_empty() {
                fallos = l.fallos;
            }
            return None;
        }
        Some(l)
    };
    for t in &tipos {
        let Some(d) = recibir(con, oferta, t) else { continue };
        let (web, local): (Vec<_>, Vec<_>) = interpretar(t, d).into_iter().partition(|o| matches!(o, Origen::Web(_)));
        if let Some(mut l) = probar(local) {
            if let ([una], Some(n)) = (&mut l.imagenes[..], tipos.iter().find_map(|t| t.split_once(";name="))) {
                una.nombre = n.1.trim_matches('"').into();
            }
            return l;
        }
        // Descargar es el ultimo recurso. El de `text/html` es el de la imagen: va primero.
        if t == "text/html" {
            enlaces.splice(0..0, web);
        } else {
            enlaces.extend(web);
        }
    }
    enlaces.dedup();
    for o in enlaces {
        if let Some(l) = probar(vec![o]) {
            return l;
        }
    }
    if fallos.is_empty() {
        Lote::fallo("", "Lo que soltaste no contiene ninguna imagen.")
    } else {
        Lote { imagenes: vec![], fallos }
    }
}

impl Dispatch<WlDataDevice, ()> for Estado {
    fn event(
        s: &mut Self,
        _: &WlDataDevice,
        e: wl_data_device::Event,
        _: &(),
        con: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            wl_data_device::Event::Enter { serial, id: Some(oferta), .. } => {
                let tipos = utiles(&oferta.data::<Tipos>().unwrap().lock().unwrap());
                oferta.accept(serial, tipos.first().cloned());
                if tipos.is_empty() {
                    oferta.set_actions(DndAction::None, DndAction::None);
                } else {
                    oferta.set_actions(DndAction::Copy, DndAction::Copy);
                    (s.avisar)(Aviso::Encima(true));
                }
                if let Some(vieja) = s.actual.replace(oferta) {
                    vieja.destroy();
                }
            }
            wl_data_device::Event::Leave => {
                if let Some(o) = s.actual.take() {
                    o.destroy();
                }
                (s.avisar)(Aviso::Encima(false));
            }
            wl_data_device::Event::Drop => {
                (s.avisar)(Aviso::Encima(false));
                let Some(oferta) = s.actual.take() else { return };
                (s.avisar)(Aviso::Leyendo);
                let (con, avisar) = (con.clone(), s.avisar.clone());
                // En otro hilo: hay que esperar a que el otro programa mande los datos.
                std::thread::spawn(move || {
                    let r = leer_oferta(&con, &oferta);
                    oferta.finish();
                    oferta.destroy();
                    _ = con.flush();
                    avisar(Aviso::Soltado(r));
                });
            }
            // El portapapeles se lee por otro lado (traer.rs).
            wl_data_device::Event::Selection { id: Some(o) } => o.destroy(),
            _ => {}
        }
    }

    event_created_child!(Estado, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Tipos::default()),
    ]);
}

impl Dispatch<WlDataOffer, Tipos> for Estado {
    fn event(
        _: &mut Self,
        _: &WlDataOffer,
        e: wl_data_offer::Event,
        tipos: &Tipos,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = e {
            tipos.lock().unwrap().push(mime_type);
        }
    }
}

macro_rules! sin_eventos {
    ($($t:ty, $d:ty);*) => {$(
        impl Dispatch<$t, $d> for Estado {
            fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &$d, _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
sin_eventos!(wl_registry::WlRegistry, GlobalListContents; WlSeat, (); WlDataDeviceManager, ());

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elige_el_mejor_formato() {
        let v = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let firefox = v(&["text/x-moz-url", "_NETSCAPE_URL", "text/html", "image/jpeg", "image/png", "text/plain"]);
        assert_eq!(utiles(&firefox), v(&["image/png", "image/jpeg", "text/html", "text/x-moz-url", "text/plain"]));
        assert_eq!(utiles(&v(&["x-special/algo", "text/plain", "text/uri-list"])), v(&["text/uri-list", "text/plain"]));
        assert!(utiles(&v(&["application/x-color"])).is_empty());
    }

    #[test]
    fn interpreta_cada_formato() {
        let utf16: Vec<u8> = "https://x.org/a.png\nTítulo".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(interpretar("text/x-moz-url", utf16), [Origen::Web("https://x.org/a.png".into())]);
        let html: Vec<u8> = "<img src='https://x.org/b.png'>".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(interpretar("text/html", html), [Origen::Web("https://x.org/b.png".into())]);
        assert_eq!(
            interpretar("text/uri-list", b"file:///a%20b.png\r\n".to_vec()),
            [Origen::Archivo("/a b.png".into())]
        );
        assert_eq!(interpretar("image/png", vec![1, 2]), [Origen::Datos(vec![1, 2])]);
        assert!(interpretar("image/png", vec![]).is_empty());
    }

    #[test]
    fn los_programas_que_se_abren_no_heredan_la_tuberia() {
        use std::io::Read;
        let (leer, escribir) = tuberia().unwrap();
        let mut otro = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        drop(escribir);
        // Si la tuviera el otro, esto no acabaria hasta que acabase el.
        let antes = std::time::Instant::now();
        assert_eq!(std::fs::File::from(leer).read(&mut [0]).unwrap(), 0);
        assert!(antes.elapsed().as_secs() < 3);
        otro.kill().unwrap();
        otro.wait().unwrap();
    }
}
