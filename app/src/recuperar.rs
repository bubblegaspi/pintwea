//! Recuperar trabajo sin guardar. Un hilo aparte copia las imagenes con cambios a
//! `estado/recuperacion/<sesion>/`; cada sesion tiene un cerrojo (flock) que el sistema suelta si
//! el programa muere, y al arrancar se ofrecen las copias de las sesiones sin cerrojo.
//!
//! La copia es un formato propio y no `.ora`: comprimir un PNG por capa tarda mucho mas y ocuparia
//! los hilos que dibujan. Aqui los bloques van tal cual, salvo los vacios, los lisos y las
//! repeticiones. La cabecera lleva los datos para listarla, asi no pueden quedar desparejados.
use crate::app::{App, Fin};
use crate::configuracion::Preferencias;
use crate::pestana::miniatura;
use crate::recordar::{AJUSTES, Ajustes, Carpetas};
use crate::suave;
use crate::traer::Fallo;
use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, TextureOptions, Ui, vec2};
use nucleo::documento::MAX_LADO;
use nucleo::{Bloque, Capa, Documento, LADO, Mezcla, Px};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAGIA: &[u8; 8] = b"COPIAv01";
const FINAL: &[u8; 4] = b"FIN!";
const MAX_CAPAS: u32 = 1000;
const PIXELES: usize = LADO * LADO;

#[derive(Clone, Copy)]
pub struct Plazos {
    /// Cuanto sin cambios antes de copiar, y lo minimo entre dos copias de una imagen.
    pub quieto: Duration,
    pub minimo: Duration,
    /// Trabajando sin parar se copia cada tanto.
    pub tope: Duration,
    /// Tope de disco para todas las copias.
    pub maximo: u64,
    pub vejez: Duration,
}

impl Plazos {
    /// Los que se eligieron: trabajando sin parar se pierde como mucho lo de `copia_cada`.
    pub fn de(p: &Preferencias) -> Self {
        let cada = Duration::from_secs(p.copia_cada.into());
        let vejez = Duration::from_secs(p.copia_dias as u64 * 24 * 3600);
        Self { quieto: cada.min(Duration::from_secs(5)), minimo: cada / 2, tope: cada, vejez, ..Self::default() }
    }
}

impl Default for Plazos {
    fn default() -> Self {
        let s = Duration::from_secs;
        Self { quieto: s(5), minimo: s(15), tope: s(30), maximo: 2 << 30, vejez: s(30 * 24 * 3600) }
    }
}

// ---- Formato ----

pub struct Cabecera {
    largo: u64,
    pub hora: u64,
    pub w: usize,
    pub h: usize,
    activa: usize,
    pub capas: usize,
    ppp: f32,
    pub nombre: String,
    pub ruta: Option<PathBuf>,
    pub mini: Option<ColorImage>,
}

fn mal() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "copia dañada")
}

fn poner(w: &mut impl Write, v: u32) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn poner_datos(w: &mut impl Write, v: &[u8]) -> io::Result<()> {
    poner(w, v.len() as u32)?;
    w.write_all(v)
}

fn leer_n<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut v = [0; N];
    r.read_exact(&mut v)?;
    Ok(v)
}

fn leer_u32(r: &mut impl Read) -> io::Result<u32> {
    leer_n(r).map(u32::from_le_bytes)
}

fn leer_datos(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let n = leer_u32(r)? as usize;
    if n > 1 << 16 {
        return Err(mal());
    }
    let mut v = vec![0; n];
    r.read_exact(&mut v)?;
    Ok(v)
}

/// 0 vacio, 1 de un color, 2 repeticiones (cuantos, color), 3 tal cual.
fn escribir_bloque(w: &mut impl Write, b: &Arc<Bloque>, vacio: &Arc<Bloque>, tmp: &mut Vec<u8>) -> io::Result<()> {
    if Arc::ptr_eq(b, vacio) {
        return w.write_all(&[0]);
    }
    let p = &b.0;
    tmp.clear();
    let mut i = 0;
    // Si las repeticiones no ahorran se deja enseguida (una foto).
    while i < PIXELES && tmp.len() < PIXELES * 2 {
        let n = p[i..].iter().take_while(|q| **q == p[i]).count();
        tmp.extend_from_slice(&(n as u16).to_le_bytes());
        tmp.extend_from_slice(&p[i]);
        i += n;
    }
    if i < PIXELES {
        w.write_all(&[3])?;
        w.write_all(p.as_flattened())
    } else if tmp.len() == 6 {
        w.write_all(&[1])?;
        w.write_all(&p[0])
    } else {
        w.write_all(&[2])?;
        w.write_all(&((tmp.len() / 6) as u16).to_le_bytes())?;
        w.write_all(tmp)
    }
}

fn leer_bloque(r: &mut impl Read) -> io::Result<Arc<Bloque>> {
    let mut p: [Px; PIXELES] = [[0; 4]; PIXELES];
    match leer_n::<1>(r)?[0] {
        0 => return Ok(Bloque::vacio()),
        1 => p = [leer_n(r)?; PIXELES],
        2 => {
            let mut i = 0;
            for _ in 0..u16::from_le_bytes(leer_n(r)?) {
                let n = u16::from_le_bytes(leer_n(r)?) as usize;
                p.get_mut(i..i + n).ok_or_else(mal)?.fill(leer_n(r)?);
                i += n;
            }
            if i != PIXELES {
                return Err(mal());
            }
        }
        3 => r.read_exact(p.as_flattened_mut())?,
        _ => return Err(mal()),
    }
    Ok(Arc::new(Bloque(p)))
}

/// Escribe la copia entera; el largo total se anota al final, para notar si quedo cortada.
pub fn escribir(f: &mut (impl Write + Seek), nombre: &str, ruta: Option<&Path>, doc: &Documento) -> io::Result<u64> {
    let mut w = BufWriter::with_capacity(1 << 20, f);
    w.write_all(MAGIA)?;
    w.write_all(&0u64.to_le_bytes())?;
    let hora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    w.write_all(&hora.to_le_bytes())?;
    for v in [doc.w, doc.h, doc.activa, doc.capas.len()] {
        poner(&mut w, v as u32)?;
    }
    w.write_all(&doc.ppp.to_le_bytes())?;
    poner_datos(&mut w, nombre.as_bytes())?;
    poner_datos(&mut w, ruta.map_or(&[], |r| r.as_os_str().as_bytes()))?;
    let mini = miniatura(doc.w, doc.h, [96.0, 64.0], |x, y| doc.color_en(x, y));
    for v in [mini.width(), mini.height()] {
        poner(&mut w, v as u32)?;
    }
    w.write_all(mini.as_raw())?;
    let (vacio, mut tmp) = (Bloque::vacio(), vec![]);
    for c in &doc.capas {
        poner_datos(&mut w, c.nombre.as_bytes())?;
        w.write_all(&[c.visible as u8, c.opacidad])?;
        poner_datos(&mut w, c.mezcla.ora().as_bytes())?;
        for b in &c.bloques {
            escribir_bloque(&mut w, b, &vacio, &mut tmp)?;
        }
    }
    w.write_all(FINAL)?;
    let largo = w.stream_position()?;
    w.seek(SeekFrom::Start(MAGIA.len() as u64))?;
    w.write_all(&largo.to_le_bytes())?;
    w.flush()?;
    Ok(largo)
}

pub fn leer_cabecera(r: &mut impl Read) -> io::Result<Cabecera> {
    if leer_n(r)? != *MAGIA {
        return Err(mal());
    }
    let largo = u64::from_le_bytes(leer_n(r)?);
    let hora = u64::from_le_bytes(leer_n(r)?);
    let [w, h, activa, capas] = [leer_u32(r)?, leer_u32(r)?, leer_u32(r)?, leer_u32(r)?];
    let lado = 1..=MAX_LADO as u32;
    if !lado.contains(&w) || !lado.contains(&h) || !(1..=MAX_CAPAS).contains(&capas) || activa >= capas {
        return Err(mal());
    }
    let ppp = f32::from_le_bytes(leer_n(r)?);
    let nombre = String::from_utf8_lossy(&leer_datos(r)?).into_owned();
    let ruta = Some(leer_datos(r)?).filter(|v| !v.is_empty()).map(|v| std::ffi::OsString::from_vec(v).into());
    let [mw, mh] = [leer_u32(r)? as usize, leer_u32(r)? as usize];
    if mw > 256 || mh > 256 {
        return Err(mal());
    }
    let mut px = vec![0; mw * mh * 4];
    r.read_exact(&mut px)?;
    let mini = (mw > 0 && mh > 0).then(|| ColorImage::from_rgba_premultiplied([mw, mh], &px));
    let [w, h, activa, capas] = [w, h, activa, capas].map(|v| v as usize);
    Ok(Cabecera { largo, hora, w, h, activa, capas, ppp, nombre, ruta, mini })
}

pub fn leer(r: &mut impl Read) -> io::Result<Documento> {
    let c = leer_cabecera(r)?;
    let mut capas = vec![];
    for _ in 0..c.capas {
        let nombre = String::from_utf8_lossy(&leer_datos(r)?).into_owned();
        let [visible, opacidad] = leer_n(r)?;
        let mezcla = Mezcla::desde_ora(&String::from_utf8_lossy(&leer_datos(r)?));
        let mut capa = Capa::nueva(nombre, c.w, c.h);
        (capa.visible, capa.opacidad, capa.mezcla) = (visible != 0, opacidad, mezcla);
        for b in &mut capa.bloques {
            *b = leer_bloque(r)?;
        }
        capas.push(capa);
    }
    if leer_n(r)? != *FINAL {
        return Err(mal());
    }
    let mut d = Documento::de_capas(c.w, c.h, capas);
    (d.activa, d.ppp) = (c.activa, c.ppp);
    Ok(d)
}

// ---- Disco ----

pub fn crear_carpeta(c: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(c)?;
    fs::set_permissions(c, fs::Permissions::from_mode(0o700))
}

/// Temporal y renombrar: si algo falla a medias queda lo de antes.
fn reemplazar(ruta: &Path, f: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let tmp = ruta.with_extension(format!("{}.tmp", std::process::id()));
    _ = fs::remove_file(&tmp);
    let r = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).and_then(|mut a| {
        f(&mut a)?;
        a.sync_all()?;
        fs::rename(&tmp, ruta)
    });
    if r.is_err() {
        _ = fs::remove_file(&tmp);
    } else if let Some(c) = ruta.parent().and_then(|c| File::open(c).ok()) {
        _ = c.sync_all();
    }
    r
}

/// El cerrojo de una sesion, si nadie la esta usando.
fn tomar(sesion: &Path) -> Option<File> {
    let mut op = OpenOptions::new();
    let f = op.read(true).write(true).create(true).truncate(false).mode(0o600);
    let f = f.open(sesion.join("cerrojo")).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

fn crear_sesion(base: &Path) -> io::Result<(PathBuf, File)> {
    crear_carpeta(base)?;
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let nombre = format!("{}-{n}", std::process::id());
    // Se arma con otro nombre para que nadie la vea antes de tener el cerrojo.
    let nueva = base.join(format!(".{nombre}"));
    crear_carpeta(&nueva)?;
    let cerrojo = tomar(&nueva).ok_or_else(|| io::Error::other("no se pudo bloquear"))?;
    fs::rename(&nueva, base.join(&nombre))?;
    Ok((base.join(nombre), cerrojo))
}

fn archivos(c: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(c).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()))
}

fn extension(r: &Path) -> &str {
    r.extension().and_then(|e| e.to_str()).unwrap_or("")
}

/// Borra la carpeta de una sesion si ya no tiene copias (con su cerrojo tomado).
fn limpiar(sesion: &Path) {
    if archivos(sesion).any(|a| matches!(extension(&a), "copia" | "danada")) {
        return;
    }
    for a in archivos(sesion) {
        _ = fs::remove_file(a);
    }
    _ = fs::remove_dir(sesion);
}

/// Una copia que dejo una sesion que ya no existe.
pub struct Abandonada {
    pub archivo: PathBuf,
    /// `None` si ni la cabecera se entiende.
    pub cabecera: Option<Cabecera>,
    pub sana: bool,
    pub bytes: u64,
    pub marcada: bool,
    textura: Option<TextureHandle>,
    /// Mientras se ofrece, otra ventana no la puede tomar.
    cerrojo: Arc<File>,
}

impl Abandonada {
    pub fn nombre(&self) -> &str {
        self.cabecera.as_ref().map_or("Imagen desconocida", |c| &c.nombre)
    }
}

/// Busca copias abandonadas; de paso borra las viejas y lo que sobra del tope de disco.
pub fn buscar(base: &Path, plazos: &Plazos) -> Vec<Abandonada> {
    let mut v = vec![];
    for sesion in archivos(base).filter(|s| s.is_dir()) {
        let oculta = sesion.file_name().is_some_and(|n| n.as_bytes().starts_with(b"."));
        let edad = |r: &Path| fs::metadata(r).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        // Las ocultas se estan creando; solo se limpian si llevan rato asi.
        if oculta && edad(&sesion).is_none_or(|e| e < Duration::from_secs(60)) {
            continue;
        }
        let Some(cerrojo) = tomar(&sesion).map(Arc::new) else { continue };
        for a in archivos(&sesion) {
            if extension(&a) == "tmp" || edad(&a).is_some_and(|e| e > plazos.vejez) && !extension(&a).is_empty() {
                _ = fs::remove_file(&a);
                continue;
            }
            if extension(&a) != "copia" {
                continue;
            }
            let bytes = fs::metadata(&a).map_or(0, |m| m.len());
            let cabecera = File::open(&a).ok().and_then(|f| leer_cabecera(&mut BufReader::new(f)).ok());
            let sana = cabecera.as_ref().is_some_and(|c| c.largo == bytes);
            let (marcada, textura, cerrojo) = (true, None, cerrojo.clone());
            v.push(Abandonada { archivo: a, cabecera, sana, bytes, marcada, textura, cerrojo });
        }
        limpiar(&sesion);
    }
    let hora = |a: &Abandonada| a.cabecera.as_ref().map_or(0, |c| c.hora);
    v.sort_by_key(|a| std::cmp::Reverse(hora(a)));
    let mut total = 0;
    v.retain(|a| {
        total += a.bytes;
        let cabe = total <= plazos.maximo;
        if !cabe {
            borrar(a);
        }
        cabe
    });
    v
}

fn borrar(a: &Abandonada) {
    _ = fs::remove_file(&a.archivo);
    if let Some(s) = a.archivo.parent() {
        limpiar(s);
    }
}

// ---- El hilo que escribe ----

enum Pedido {
    Copiar {
        tab: u64,
        doc: Documento,
        nombre: String,
        ruta: Option<PathBuf>,
    },
    Quitar(u64),
    /// Una copia recuperada pasa a ser de esta sesion.
    Adoptar {
        tab: u64,
        archivo: PathBuf,
        cerrojo: Arc<File>,
    },
    Escribir(PathBuf, String),
    Plazos(Plazos),
    /// Salida normal; `true` borra las copias de esta sesion.
    Terminar(bool),
}

pub enum Noticia {
    Abandonadas(Vec<Abandonada>),
    Recuperada(Box<Abandonada>, Result<Documento, String>),
    Problema(String),
}

pub struct Trabajador {
    tx: Option<Sender<Pedido>>,
    hilo: Option<JoinHandle<()>>,
    /// Hay un trazo o un arrastre en curso: mejor no escribir ahora.
    ocupado: Arc<AtomicBool>,
}

impl Trabajador {
    fn nuevo(estado: PathBuf, plazos: Plazos, avisar: impl Fn(Noticia) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let ocupado = Arc::new(AtomicBool::new(false));
        let o = ocupado.clone();
        let hilo = std::thread::Builder::new().name("copias".into()).spawn(move || {
            let base = estado.join("recuperacion");
            let mut h = Hilo {
                base,
                plazos,
                sesion: None,
                pendientes: HashMap::new(),
                escritos: HashMap::new(),
                textos: vec![],
                avisado: false,
            };
            let v = buscar(&h.base, &h.plazos);
            if !v.is_empty() {
                avisar(Noticia::Abandonadas(v));
            }
            h.correr(rx, &o, &avisar);
        });
        Self { tx: Some(tx), hilo: hilo.ok(), ocupado }
    }

    fn pedir(&self, p: Pedido) {
        if let Some(tx) = &self.tx {
            _ = tx.send(p);
        }
    }

    pub fn cambiar_plazos(&self, p: Plazos) {
        self.pedir(Pedido::Plazos(p));
    }

    pub fn escribir(&self, ruta: PathBuf, texto: String) {
        self.pedir(Pedido::Escribir(ruta, texto));
    }
}

impl Drop for Trabajador {
    /// Sin salida normal (un panico, por ejemplo) se copia lo pendiente y las copias quedan.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(h) = self.hilo.take() {
            _ = h.join();
        }
    }
}

struct Pendiente {
    doc: Documento,
    nombre: String,
    ruta: Option<PathBuf>,
    desde: Instant,
    cambio: Instant,
}

struct Hilo {
    base: PathBuf,
    plazos: Plazos,
    /// Se crea con la primera copia.
    sesion: Option<(PathBuf, File)>,
    pendientes: HashMap<u64, Pendiente>,
    /// Cuando y cuanto ocupa la copia de cada pestana.
    escritos: HashMap<u64, (Option<Instant>, u64)>,
    textos: Vec<(PathBuf, String, Instant)>,
    avisado: bool,
}

const ESPERA_TEXTOS: Duration = Duration::from_millis(500);

impl Hilo {
    fn correr(&mut self, rx: Receiver<Pedido>, ocupado: &AtomicBool, avisar: &impl Fn(Noticia)) {
        loop {
            let ahora = Instant::now();
            let textos = self.textos.iter().map(|t| t.2 + ESPERA_TEXTOS);
            let copias = self.pendientes.iter().map(|(t, p)| self.vence(*t, p));
            let espera = textos.chain(copias).min().map(|v| v.saturating_duration_since(ahora));
            let espera = espera.unwrap_or(Duration::from_secs(3600)).max(Duration::from_millis(5));
            match rx.recv_timeout(espera) {
                Ok(Pedido::Terminar(borrar)) => return self.terminar(borrar),
                Ok(p) => {
                    self.atender(p);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.escribir_textos(Instant::now().checked_sub(ESPERA_TEXTOS));
            let ahora = Instant::now();
            let listas: Vec<u64> =
                self.pendientes.iter().filter(|(t, p)| self.vence(**t, p) <= ahora).map(|(t, _)| *t).collect();
            for t in listas {
                // En medio de un trazo se espera, salvo que ya sea mucho.
                if ocupado.load(Relaxed) && self.pendientes[&t].desde.elapsed() < self.plazos.tope * 2 {
                    std::thread::sleep(Duration::from_millis(100));
                } else {
                    self.copiar(t, avisar);
                }
            }
        }
        for t in self.pendientes.keys().copied().collect::<Vec<_>>() {
            self.copiar(t, avisar);
        }
        self.escribir_textos(None);
    }

    fn vence(&self, tab: u64, p: &Pendiente) -> Instant {
        let antes = self.escritos.get(&tab).and_then(|e| e.0);
        let calma = p.cambio + self.plazos.quieto;
        let calma = antes.map_or(calma, |a| calma.max(a + self.plazos.minimo));
        calma.min(p.desde + self.plazos.tope)
    }

    fn atender(&mut self, p: Pedido) {
        match p {
            Pedido::Copiar { tab, doc, nombre, ruta } => {
                let ahora = Instant::now();
                let desde = self.pendientes.get(&tab).map_or(ahora, |p| p.desde);
                self.pendientes.insert(tab, Pendiente { doc, nombre, ruta, desde, cambio: ahora });
            }
            Pedido::Quitar(tab) => {
                self.pendientes.remove(&tab);
                self.escritos.remove(&tab);
                if let Some((s, _)) = &self.sesion {
                    _ = fs::remove_file(s.join(format!("{tab}.copia")));
                }
            }
            Pedido::Adoptar { tab, archivo, cerrojo } => {
                if let Some(s) = self.sesion() {
                    let nueva = s.join(format!("{tab}.copia"));
                    if fs::rename(&archivo, &nueva).is_ok() {
                        let bytes = fs::metadata(&nueva).map_or(0, |m| m.len());
                        self.escritos.insert(tab, (None, bytes));
                        if let Some(vieja) = archivo.parent() {
                            limpiar(vieja);
                        }
                    }
                }
                drop(cerrojo);
            }
            Pedido::Escribir(ruta, texto) => {
                self.textos.retain(|t| t.0 != ruta);
                self.textos.push((ruta, texto, Instant::now()));
            }
            Pedido::Plazos(p) => self.plazos = p,
            Pedido::Terminar(_) => unreachable!(),
        }
    }

    fn sesion(&mut self) -> Option<PathBuf> {
        if self.sesion.is_none() {
            self.sesion = crear_sesion(&self.base).ok();
        }
        self.sesion.as_ref().map(|s| s.0.clone())
    }

    fn copiar(&mut self, tab: u64, avisar: &impl Fn(Noticia)) {
        let Some(p) = self.pendientes.remove(&tab) else { return };
        let otras: u64 = self.escritos.iter().filter(|e| *e.0 != tab).map(|e| e.1.1).sum();
        let libre = self.plazos.maximo.saturating_sub(otras);
        let mut bytes = 0;
        let r = match self.sesion() {
            Some(s) => reemplazar(&s.join(format!("{tab}.copia")), |f| {
                bytes = escribir(f, &p.nombre, p.ruta.as_deref(), &p.doc)?;
                if bytes > libre {
                    return Err(io::Error::new(io::ErrorKind::QuotaExceeded, "ocupa demasiado"));
                }
                Ok(())
            }),
            None => Err(io::Error::other("no se pudo crear la carpeta")),
        };
        let bytes = match r {
            Ok(()) => bytes,
            Err(e) => {
                if !std::mem::replace(&mut self.avisado, true) {
                    avisar(Noticia::Problema(format!("No se pudo hacer la copia de recuperación: {e}")));
                }
                self.escritos.get(&tab).map_or(0, |e| e.1)
            }
        };
        self.escritos.insert(tab, (Some(Instant::now()), bytes));
    }

    fn escribir_textos(&mut self, hasta: Option<Instant>) {
        self.textos.retain(|(ruta, texto, t)| {
            if hasta.is_some_and(|h| *t > h) {
                return true;
            }
            // Si falla no pasa nada: se pierde una comodidad, no trabajo.
            if let Some(c) = ruta.parent()
                && crear_carpeta(c).is_ok()
            {
                _ = reemplazar(ruta, |f| f.write_all(texto.as_bytes()));
            }
            false
        });
    }

    fn terminar(&mut self, borrar: bool) {
        if !borrar {
            let avisar = |_| {};
            for t in self.pendientes.keys().copied().collect::<Vec<_>>() {
                self.copiar(t, &avisar);
            }
        } else if let Some((s, _)) = &self.sesion {
            for a in archivos(s) {
                _ = fs::remove_file(a);
            }
            _ = fs::remove_dir(s);
        }
        self.escribir_textos(None);
    }
}

// ---- En la aplicacion ----

/// Lo que la ventana lleva de la sesion.
#[derive(Default)]
pub struct Memoria {
    pub carpetas: Option<Carpetas>,
    pub trabajador: Option<Trabajador>,
    pub ajustes: Ajustes,
    enviados: Ajustes,
    pub recientes: Vec<PathBuf>,
    noticias: Option<(Sender<Noticia>, Receiver<Noticia>)>,
    /// Por pestana: paso, nombre y ruta que ya se mandaron a copiar.
    copiados: HashMap<u64, (u64, String, Option<PathBuf>)>,
    /// Copias abandonadas que esperan a que no haya otro dialogo.
    por_ofrecer: Vec<Abandonada>,
    /// Alto o ancho de los paneles en el cuadro anterior.
    medidas: [f32; 3],
}

impl App {
    /// Empieza a recordar y a hacer copias en esas carpetas. Sin ellas no se toca el disco.
    /// Sin `plazos`, los de las preferencias.
    pub fn activar_memoria(&mut self, ctx: &egui::Context, carpetas: Option<Carpetas>, plazos: Option<Plazos>) {
        let Some(c) = carpetas else { return };
        let (tx, rx) = channel();
        let (pantalla, envio) = (ctx.clone(), tx.clone());
        let avisar = move |n| {
            _ = envio.send(n);
            pantalla.request_repaint();
        };
        let m = &mut self.memoria;
        m.ajustes = Ajustes::leer(&c);
        m.enviados = m.ajustes.clone();
        let plazos = plazos.unwrap_or_else(|| Plazos::de(&m.ajustes.pref));
        m.noticias = Some((tx, rx));
        m.trabajador = Some(Trabajador::nuevo(c.estado.clone(), plazos, avisar));
        m.carpetas = Some(c);
        self.color.mas = self.memoria.ajustes.color_mas;
        self.cargar_recientes();
        self.vigilar_tema(ctx, true);
    }

    /// Al principio de cada cuadro: lo que llega del hilo.
    pub fn atender_memoria(&mut self) {
        let noticias: Vec<_> = self.memoria.noticias.iter().flat_map(|n| n.1.try_iter()).collect();
        for n in noticias {
            match n {
                Noticia::Abandonadas(v) => self.memoria.por_ofrecer = v,
                Noticia::Problema(s) => self.avisar(s),
                Noticia::Recuperada(a, Ok(doc)) => self.abrir_recuperada(*a, doc),
                Noticia::Recuperada(a, Err(motivo)) => {
                    // Se aparta para no volver a ofrecerla; caduca como las demas.
                    _ = fs::rename(&a.archivo, a.archivo.with_extension("danada"));
                    self.fallar("recuperar", vec![Fallo { que: a.nombre().into(), motivo }]);
                }
            }
        }
        if self.dialogo.is_none() && !self.memoria.por_ofrecer.is_empty() {
            let v = std::mem::take(&mut self.memoria.por_ofrecer);
            self.dialogo = Some(crate::app::Dialogo::Recuperar(v));
        }
    }

    fn abrir_recuperada(&mut self, a: Abandonada, doc: Documento) {
        self.avisar(format!("Recuperada: {}", a.nombre()));
        let c = a.cabecera.as_ref();
        let (nombre, ruta) = (a.nombre().to_string(), c.and_then(|c| c.ruta.clone()));
        // La imagen en blanco del arranque se reemplaza si no se toco.
        if self.pestanas.len() == 1
            && self.pestanas[0].ruta.is_none()
            && self.pestanas[0].hist.pasos().len() == 1
            && !self.pestanas[0].hist.modificado()
        {
            self.pestanas.clear();
        }
        self.agregar(nombre.clone(), ruta.clone(), doc);
        let p = self.p();
        // Ningun paso es el guardado: queda marcada como modificada.
        p.hist.marcar_guardado(u64::MAX);
        let (tab, paso) = (p.id, p.hist.id());
        self.memoria.copiados.insert(tab, (paso, nombre, ruta));
        if let Some(t) = &self.memoria.trabajador {
            t.pedir(Pedido::Adoptar { tab, archivo: a.archivo, cerrojo: a.cerrojo });
        }
    }

    /// Las lee en otro hilo y las va abriendo.
    pub fn recuperar_marcadas(&mut self, ctx: &egui::Context, v: Vec<Abandonada>) {
        let Some(tx) = self.memoria.noticias.as_ref().map(|n| n.0.clone()) else { return };
        let ctx = ctx.clone();
        self.avisar("Recuperando…");
        std::thread::spawn(move || {
            for a in v.into_iter().filter(|a| a.marcada) {
                let r = File::open(&a.archivo)
                    .and_then(|f| leer(&mut BufReader::new(f)))
                    .map_err(|_| "La copia está dañada o incompleta y no se puede leer.".to_string());
                _ = tx.send(Noticia::Recuperada(Box::new(a), r));
                ctx.request_repaint();
            }
        });
    }

    /// Al final de cada cuadro: manda a copiar lo que cambio y guarda los ajustes.
    pub fn recordar_cambios(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.memoria.trabajador else { return };
        let (apretado, pantalla, v) = ctx.input(|i| (i.pointer.any_down(), i.viewport_rect(), i.viewport().clone()));
        let trazo = self.pestanas.iter().any(|p| p.accion.is_some());
        t.ocupado.store(apretado || trazo, Relaxed);
        let copiados = &mut self.memoria.copiados;
        for p in &self.pestanas {
            if !p.hist.modificado() {
                if copiados.remove(&p.id).is_some() {
                    t.pedir(Pedido::Quitar(p.id));
                }
                continue;
            }
            let paso = p.hist.id();
            if copiados.get(&p.id).is_some_and(|c| c.0 == paso && c.1 == p.nombre && c.2 == p.ruta) {
                continue;
            }
            copiados.insert(p.id, (paso, p.nombre.clone(), p.ruta.clone()));
            let mut doc = p.hist.actual().clone();
            doc.activa = p.doc.activa.min(doc.capas.len() - 1);
            doc.seleccion = None;
            t.pedir(Pedido::Copiar { tab: p.id, doc, nombre: p.nombre.clone(), ruta: p.ruta.clone() });
        }
        copiados.retain(|id, _| {
            let queda = self.pestanas.iter().any(|p| p.id == *id);
            if !queda {
                t.pedir(Pedido::Quitar(*id));
            }
            queda
        });

        let m = &mut self.memoria;
        let a = &mut m.ajustes;
        a.color_mas = self.color.mas;
        let llena = v.fullscreen.unwrap_or(false);
        a.maximizada = v.maximized.unwrap_or(a.maximizada);
        if !a.maximizada && !llena && pantalla.width() >= 100.0 {
            a.ventana = Some([pantalla.width().round(), pantalla.height().round()]);
        }
        if !apretado
            && *a != m.enviados
            && let (Some(c), Some(t)) = (&m.carpetas, &m.trabajador)
        {
            let copias = |a: &Ajustes| (a.pref.copia_cada, a.pref.copia_dias);
            if copias(a) != copias(&m.enviados) {
                t.cambiar_plazos(Plazos::de(&a.pref));
            }
            m.enviados = a.clone();
            t.escribir(c.config.join(AJUSTES), a.texto());
        }
    }

    /// Anota los tamanos de los paneles solo cuando los cambia el mouse: una ventana chica los
    /// recorta y no por eso hay que olvidar los elegidos.
    pub fn medir_paneles(&mut self, ctx: &egui::Context, ancho: f32, color: f32, capas: f32) {
        let apretado = ctx.input(|i| i.pointer.any_down());
        let mas = self.color.ampliado(self.memoria.ajustes.pref.color);
        let m = &mut self.memoria;
        let a = &mut m.ajustes;
        let alto_color = if mas { &mut a.alto_color_mas } else { &mut a.alto_color };
        for (i, (nuevo, guardado)) in
            [(ancho, &mut a.ancho_paneles), (color, alto_color), (capas, &mut a.alto_capas)].into_iter().enumerate()
        {
            if apretado && m.medidas[i] > 0.0 && (nuevo - m.medidas[i]).abs() > 0.5 {
                *guardado = Some(nuevo);
            }
            m.medidas[i] = nuevo;
        }
    }

    /// Salida normal. Las copias se borran salvo que quede algo sin guardar que nadie descarto.
    pub fn terminar_memoria(&mut self) {
        let borrar = self.salir || !self.pestanas.iter().any(|p| p.hist.modificado());
        if let Some(t) = self.memoria.trabajador.take() {
            t.pedir(Pedido::Terminar(borrar));
        }
    }
}

// ---- Dialogo ----

fn hace(hora: u64) -> String {
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = ahora.saturating_sub(hora);
    let (n, uno, varios) = match s {
        0..60 => return "hace un momento".into(),
        60..3600 => (s / 60, "minuto", "minutos"),
        3600..86400 => (s / 3600, "hora", "horas"),
        _ => (s / 86400, "día", "días"),
    };
    format!("hace {n} {}", if n == 1 { uno } else { varios })
}

fn tamano(b: u64) -> String {
    if b < 1 << 20 {
        format!("{} KB", b.div_ceil(1 << 10))
    } else {
        format!("{:.1} MB", b as f64 / (1 << 20) as f64).replace('.', ",")
    }
}

pub fn cuerpo(ui: &mut Ui, v: &mut Vec<Abandonada>, cuadros: egui::TextureId) -> Fin {
    ui.heading("Recuperar trabajo sin guardar");
    ui.label("Estas imágenes quedaron sin guardar la última vez. Elige cuáles quieres recuperar.");
    egui::ScrollArea::vertical().max_height(330.0).min_scrolled_height(330.0).show(ui, |ui| {
        for a in v.iter_mut() {
            ui.horizontal(|ui| {
                ui.set_min_height(64.0);
                let nombre = a.nombre().to_string();
                ui.checkbox(&mut a.marcada, "").widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, a.marcada, format!("Elegir {nombre}"))
                });
                let (hueco, _) = ui.allocate_exact_size(vec2(96.0, 64.0), egui::Sense::hover());
                if a.textura.is_none()
                    && let Some(m) = a.cabecera.as_ref().and_then(|c| c.mini.clone())
                {
                    a.textura = Some(ui.ctx().load_texture("copia", m, TextureOptions::LINEAR));
                }
                if let Some(t) = &a.textura {
                    let q = egui::Rect::from_center_size(hueco.center(), t.resolution_vec2());
                    let mut m = egui::Mesh::with_texture(cuadros);
                    m.add_rect_with_uv(q, egui::Rect::from_min_size(egui::Pos2::ZERO, q.size() / 10.0), Color32::WHITE);
                    ui.painter().add(egui::Shape::mesh(m));
                    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                    ui.painter().image(t.id(), q, uv, Color32::WHITE);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let r = ui.add(egui::Label::new(RichText::new(&nombre).strong()).truncate());
                    if let Some(c) = &a.cabecera {
                        if let Some(ruta) = &c.ruta {
                            r.on_hover_text(ruta.display().to_string());
                        }
                        let capas = if c.capas == 1 { "1 capa".into() } else { format!("{} capas", c.capas) };
                        ui.label(format!("{} · {} × {} px · {capas}", hace(c.hora), c.w, c.h));
                    }
                    let estado = if a.sana { "" } else { " · dañada, no se podrá leer" };
                    ui.label(RichText::new(format!("{}{estado}", tamano(a.bytes))).weak());
                });
            });
        }
    });
    ui.label(RichText::new("Con «Más tarde» se conservan y se vuelven a ofrecer al abrir.").weak());
    let alguna = v.iter().any(|a| a.marcada);
    let mut fin = Fin::Seguir;
    ui.horizontal(|ui| {
        if ui.add_enabled(alguna, suave::principal("Recuperar")).clicked()
            || alguna && ui.input(|i| i.key_pressed(egui::Key::Enter))
        {
            fin = Fin::Aceptar;
        }
        let d = ui.add_enabled(alguna, egui::Button::new("Descartar"));
        if d.on_hover_text("Borra para siempre las copias elegidas").clicked() {
            v.retain(|a| {
                if a.marcada {
                    borrar(a);
                }
                !a.marcada
            });
            if v.is_empty() {
                fin = Fin::Cancelar;
            }
        }
        if ui.button("Más tarde").clicked() {
            fin = Fin::Cancelar;
        }
    });
    fin
}
