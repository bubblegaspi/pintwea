//! Ventana: menus, barra de opciones, paneles, dialogos y archivos.
use crate::ajustes;
use crate::color::{self, Tono};
use crate::elegir;
use crate::graficas;
use crate::herramientas::{Herramienta, Opciones};
use crate::iconos;
use crate::iconos_menu::{self, Dibujo, icono, preparar};
use crate::jpg::Jpg;
use crate::nueva::Nueva;
use crate::numero::{self, MAX_PX};
use crate::pestana::{Entorno, Pestana, miniatura};
use crate::recordar::Carpetas;
use crate::recuperar::{self, Abandonada, Memoria, Plazos};
use crate::traer::{self, Fallo, Lote, Origen, Traida};
use crate::vista::Texturas;
use eframe::egui::{
    self, Align, Align2, Color32, Key, KeyboardShortcut as Atajo, Layout, Modifiers, Panel, Rect, RichText, Sense,
    Slider, Stroke, TextureHandle, TextureOptions, Ui, vec2,
};
use nucleo::filtros::Ajuste;
use nucleo::{Bloque, Capa, Combinar, Documento, Mezcla, archivo};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub(crate) const ACENTO: Color32 = Color32::from_rgb(0, 103, 192);
/// Resultados que llegan de los hilos de archivos, para no congelar la ventana.
/// Todo lo que hace falta para guardar una imagen desde un hilo.
pub struct Escritura {
    pub id: u64,
    pub paso: u64,
    pub doc: Documento,
    pub ruta: PathBuf,
    /// La que ya se eligio para esta imagen, y la ultima que se uso en cualquiera.
    pub calidad: Option<u8>,
    pub ultima: u8,
    pub como: bool,
}

impl Escritura {
    fn escribir(self) -> Mensaje {
        let Self { id, paso, doc, ruta, calidad, ultima, como } = self;
        // La primera vez que se guarda un JPG se pregunta la calidad.
        if archivo::es_jpg(&ruta) && (como || calidad.is_none()) {
            return Mensaje::Jpg(Box::new(Jpg::nuevo(id, paso, doc, ruta, calidad.unwrap_or(ultima))));
        }
        let r = archivo::guardar_con(&doc, &ruta, calidad.unwrap_or(ultima));
        Mensaje::Guardada { id, paso, ruta, calidad, r }
    }
}

enum Mensaje {
    Abierta(PathBuf, Result<Documento, String>),
    Guardada {
        id: u64,
        paso: u64,
        ruta: PathBuf,
        calidad: Option<u8>,
        r: Result<(), String>,
    },
    /// Al poner la extension resulta que ya hay un archivo asi.
    Existe(Box<Escritura>),
    /// Falta elegir la calidad.
    Jpg(Box<Jpg>),
    SinGuardar,
    /// Lo que habia en el portapapeles, o un archivo elegido para pegarlo.
    Pegar(Lote),
    /// Algo arrastrado desde otro programa paso por encima, o se solto.
    Encima(bool),
    Leyendo,
    Soltado(Lote),
    /// Vista previa lista; `None` si se cancelo.
    Ajustado {
        numero: u64,
        bloques: Option<Vec<Arc<Bloque>>>,
    },
}

pub enum Dialogo {
    Nuevo(Box<Nueva>),
    Redimensionar {
        w: usize,
        h: usize,
        proporcion: bool,
        suave: bool,
    },
    Lienzo {
        w: usize,
        h: usize,
        ancla: (i32, i32),
    },
    Ajuste {
        ajuste: Ajuste,
        base: Capa,
        pendiente: bool,
    },
    Suavizar {
        radio: f32,
    },
    Soltar(Vec<Traida>),
    /// Lo que se va a pegar no entra en el lienzo.
    Agrandar {
        v: Vec<Traida>,
        fondo_opaco: bool,
    },
    Jpg(Box<Jpg>),
    Reemplazar(Box<Escritura>),
    Cerrar(u64),
    Salir,
    /// No se pudo «accion» (abrir, pegar, guardar) una o varias cosas.
    Error {
        accion: &'static str,
        fallos: Vec<Fallo>,
    },
    Atajos,
    /// Copias de una sesion que se cerro sin guardar.
    Recuperar(Vec<Abandonada>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Orden {
    Nuevo,
    Abrir,
    Guardar,
    GuardarComo,
    Cerrar,
    Salir,
    Deshacer,
    Rehacer,
    Cortar,
    Copiar,
    CopiarTodo,
    Pegar,
    Borrar,
    Rellenar,
    Todo,
    Nada,
    Invertir,
    SuavizarSel,
    Recortar,
    Redimensionar,
    TamanoLienzo,
    GirarDer,
    GirarIzq,
    VoltearH,
    VoltearV,
    Aplanar,
    CapaNueva,
    CapaDuplicar,
    CapaBorrar,
    CapaFusionar,
    CapaSubir,
    CapaBajar,
    CapaVoltearH,
    CapaVoltearV,
    Ajustar(Ajuste),
    ZoomMas,
    ZoomMenos,
    ZoomReal,
    ZoomAjustar,
    PantallaCompleta,
    Atajos,
}

const C: Modifiers = Modifiers::COMMAND;
const CS: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// Los que llevan Mayus van antes: el que es igual pero sin Mayus tambien aceptaria la tecla.
const ATAJOS: [(Orden, Modifiers, Key); 36] = [
    (Orden::GuardarComo, CS, Key::S),
    (Orden::Ajustar(ajustes::CURVAS), CS, Key::M),
    (Orden::Ajustar(ajustes::NIVELES), C, Key::L),
    (Orden::Rehacer, CS, Key::Z),
    (Orden::Recortar, CS, Key::X),
    (Orden::TamanoLienzo, CS, Key::R),
    (Orden::Aplanar, CS, Key::F),
    (Orden::CapaNueva, CS, Key::N),
    (Orden::CapaDuplicar, CS, Key::D),
    (Orden::CapaBorrar, CS, Key::Delete),
    (Orden::CopiarTodo, CS, Key::C),
    (Orden::Nuevo, C, Key::N),
    (Orden::Abrir, C, Key::O),
    (Orden::Guardar, C, Key::S),
    (Orden::Cerrar, C, Key::W),
    (Orden::Salir, C, Key::Q),
    (Orden::Deshacer, C, Key::Z),
    (Orden::Rehacer, C, Key::Y),
    (Orden::Todo, C, Key::A),
    (Orden::Nada, C, Key::D),
    (Orden::Invertir, C, Key::I),
    (Orden::Redimensionar, C, Key::R),
    (Orden::GirarDer, C, Key::H),
    (Orden::GirarIzq, C, Key::G),
    (Orden::CapaFusionar, C, Key::M),
    (Orden::ZoomMas, C, Key::Plus),
    (Orden::ZoomMas, C, Key::Equals),
    (Orden::ZoomMenos, C, Key::Minus),
    (Orden::ZoomReal, C, Key::Num0),
    (Orden::ZoomAjustar, C, Key::B),
    (Orden::CapaSubir, Modifiers::ALT, Key::PageUp),
    (Orden::CapaBajar, Modifiers::ALT, Key::PageDown),
    (Orden::Borrar, Modifiers::NONE, Key::Delete),
    (Orden::Rellenar, Modifiers::NONE, Key::Backspace),
    (Orden::Atajos, Modifiers::NONE, Key::F1),
    (Orden::PantallaCompleta, Modifiers::NONE, Key::F11),
];

/// Ajuste que se esta calculando en otro hilo.
struct Calculo {
    numero: u64,
    cancelar: Arc<AtomicBool>,
}

pub struct App {
    pub pestanas: Vec<Pestana>,
    pub actual: usize,
    siguiente_id: u64,
    pub herramienta: Herramienta,
    pub op: Opciones,
    pub primario: Tono,
    pub secundario: Tono,
    pub color: color::EstadoColor,
    pub graficas: graficas::Estado,
    texturas: Texturas,
    miniaturas: Vec<(Capa, TextureHandle)>,
    pub dialogo: Option<Dialogo>,
    renombrando: Option<(usize, String)>,
    /// La ultima calidad de JPG elegida.
    calidad: u8,
    /// La ultima pestana que se desplazo hasta quedar a la vista.
    pestana_vista: u64,
    capa_arrastrada: Option<usize>,
    calculo: Option<Calculo>,
    calculos: u64,
    /// Se pulso «Aplicar» antes de que terminara el calculo.
    aceptando: bool,
    /// Hay algo arrastrado encima de la ventana.
    encima: bool,
    #[cfg(target_os = "linux")]
    escucha: Option<crate::soltar::Escucha>,
    #[cfg(target_os = "linux")]
    ventana: Option<elegir::ventana::Ventana>,
    aviso: Option<(String, Instant)>,
    tx: Sender<Mensaje>,
    rx: Receiver<Mensaje>,
    esperando: usize,
    /// Se cierra cuando termina el ultimo guardado que se pidio.
    turno: Option<Receiver<()>>,
    cerrar_al_guardar: Option<u64>,
    pub salir: bool,
    pub memoria: Memoria,
    portapapeles: Option<arboard::Clipboard>,
    pub copiado: Option<(usize, usize, Vec<nucleo::Px>)>,
    lista_fuentes: crate::texto::Lista,
}

impl App {
    pub fn nueva(ctx: &egui::Context, rutas: Vec<PathBuf>) -> Self {
        estilo(ctx);
        let (tx, rx) = channel();
        let mut a = Self {
            pestanas: vec![],
            actual: 0,
            siguiente_id: 0,
            herramienta: Herramienta::Pincel,
            op: Opciones::default(),
            primario: Tono::de([0, 0, 0, 255]),
            secundario: Tono::de([255; 4]),
            color: Default::default(),
            graficas: Default::default(),
            texturas: Texturas::nuevas(ctx),
            miniaturas: vec![],
            dialogo: None,
            renombrando: None,
            calidad: archivo::CALIDAD,
            pestana_vista: 0,
            capa_arrastrada: None,
            calculo: None,
            calculos: 0,
            aceptando: false,
            encima: false,
            #[cfg(target_os = "linux")]
            escucha: None,
            #[cfg(target_os = "linux")]
            ventana: None,
            aviso: None,
            tx,
            rx,
            esperando: 0,
            turno: None,
            cerrar_al_guardar: None,
            salir: false,
            memoria: Default::default(),
            portapapeles: None,
            copiado: None,
            lista_fuentes: Default::default(),
        };
        a.agregar("Sin título".into(), None, Documento::nuevo(1280, 720, Some([255; 4])));
        a.activar_memoria(ctx, Carpetas::del_usuario(), Plazos::default());
        for r in rutas {
            a.abrir(ctx, r);
        }
        a
    }

    pub fn agregar(&mut self, nombre: String, ruta: Option<PathBuf>, doc: Documento) {
        // La imagen en blanco del arranque se reemplaza si no se toco.
        if ruta.is_some()
            && self.pestanas.len() == 1
            && self.pestanas[0].ruta.is_none()
            && self.pestanas[0].hist.pasos().len() == 1
        {
            self.pestanas.clear();
        }
        if let Some(r) = &ruta {
            self.anotar_reciente(r);
        }
        self.siguiente_id += 1;
        self.pestanas.push(Pestana::nueva(self.siguiente_id, nombre, ruta, doc));
        self.actual = self.pestanas.len() - 1;
    }

    pub fn p(&mut self) -> &mut Pestana {
        let i = self.actual;
        &mut self.pestanas[i]
    }

    pub fn avisar(&mut self, s: impl Into<String>) {
        self.aviso = Some((s.into(), Instant::now()));
    }

    // ---- Archivos ----

    fn en_hilo(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Mensaje + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.esperando += 1;
        std::thread::spawn(move || {
            _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    /// Como `en_hilo`, pero despues del anterior: si se guarda dos veces seguidas, en el disco tiene
    /// que quedar lo ultimo.
    fn en_turno(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Mensaje + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let (fin, espera) = channel::<()>();
        let anterior = self.turno.replace(espera);
        self.esperando += 1;
        std::thread::spawn(move || {
            // Nadie manda nada: deja de esperar cuando el otro hilo suelta su punta.
            _ = anterior.map(|a| a.recv());
            _ = tx.send(f());
            drop(fin);
            ctx.request_repaint();
        });
    }

    pub fn abrir(&mut self, ctx: &egui::Context, ruta: PathBuf) {
        if let Some(i) = self.pestanas.iter().position(|p| p.ruta.as_ref() == Some(&ruta)) {
            self.actual = i;
            self.anotar_reciente(&ruta);
            return;
        }
        self.en_hilo(ctx, move || {
            let r = archivo::abrir(&ruta);
            Mensaje::Abierta(ruta, r)
        });
    }

    fn dialogo_abrir(&mut self, ctx: &egui::Context, pegar: bool) {
        let padre = self.nombre_ventana();
        self.en_hilo(ctx, move || match elegir::abrir(&padre) {
            Some(r) if pegar => Mensaje::Pegar(traer::leer_todas(vec![Origen::Archivo(r)])),
            Some(r) => {
                let d = archivo::abrir(&r);
                Mensaje::Abierta(r, d)
            }
            None => Mensaje::SinGuardar,
        });
    }

    pub fn guardar(&mut self, ctx: &egui::Context, como: bool) {
        let p = self.p();
        p.fijar_figura();
        p.cancelar();
        let (id, paso, doc, calidad) = (p.id, p.hist.id(), p.doc.clone(), p.calidad);
        let ultima = self.calidad;
        let p = self.p();
        let con_capas = doc.capas.len() > 1;
        // Con capas nuevas en un PNG se pregunta, para no aplanar sin avisar.
        let directa =
            p.ruta.clone().filter(|r| !como && archivo::se_guarda(r) && (!con_capas || archivo::guarda_capas(r)));
        let base = Path::new(&p.nombre).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let carpeta = p.ruta.as_ref().and_then(|r| r.parent()).map(Path::to_owned);
        // Se propone el formato que ya tiene o, si no sirve, el ultimo que se uso.
        let extension = p.ruta.as_ref().and_then(|r| r.extension()).unwrap_or_default().to_string_lossy();
        let propio = elegir::tipo_de(&extension)
            .filter(|_| !con_capas || p.ruta.as_ref().is_some_and(|r| archivo::guarda_capas(r)));
        let a = &self.memoria.ajustes;
        let (ultimo, normal) = if con_capas { (&a.formato_capas, "ora") } else { (&a.formato, "png") };
        let tipo =
            propio.or_else(|| elegir::tipo_de(ultimo.as_ref()?)).or_else(|| elegir::tipo_de(normal)).unwrap_or(0);
        if directa.is_none() && con_capas && !como {
            self.avisar("La imagen tiene capas: OpenRaster (.ora) las conserva, los demás formatos las juntan");
        }
        let padre = self.nombre_ventana();
        let elegida = directa.is_some();
        let tarea = move || {
            let (ruta, existe) = match directa {
                Some(r) => (r, false),
                None => {
                    let Some((elegida, tipo)) = elegir::guardar(&padre, &base, carpeta.as_deref(), tipo) else {
                        return Mensaje::SinGuardar;
                    };
                    let r = elegir::con_extension(&elegida, tipo);
                    // El selector solo pregunto por el nombre que se escribio.
                    let existe = r != elegida && r.exists();
                    (r, existe)
                }
            };
            let e = Escritura { id, paso, doc, ruta, calidad, ultima, como };
            if existe { Mensaje::Existe(Box::new(e)) } else { e.escribir() }
        };
        if elegida { self.en_turno(ctx, tarea) } else { self.en_hilo(ctx, tarea) }
    }

    fn nombre_ventana(&self) -> String {
        #[cfg(target_os = "linux")]
        if let Some(v) = &self.ventana {
            return v.nombre.clone();
        }
        String::new()
    }

    /// Para que los selectores de archivo se abran encima de esta ventana.
    pub fn nombrar_ventana(&mut self, cc: &eframe::CreationContext<'_>) {
        #[cfg(target_os = "linux")]
        {
            self.ventana = elegir::ventana::nombrar(cc);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = cc;
    }

    fn recibir(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            if let Mensaje::Ajustado { numero, bloques } = m {
                if self.calculo.take_if(|c| c.numero == numero).is_some()
                    && let Some(b) = bloques
                {
                    self.p().doc.capa_mut().bloques = b;
                }
                continue;
            }
            match m {
                Mensaje::Encima(e) => {
                    self.encima = e;
                    continue;
                }
                Mensaje::Leyendo => {
                    self.esperando += 1;
                    continue;
                }
                _ => {}
            }
            self.esperando -= 1;
            match m {
                Mensaje::Ajustado { .. } | Mensaje::Encima(_) | Mensaje::Leyendo => unreachable!(),
                Mensaje::Soltado(l) => {
                    if !l.imagenes.is_empty() {
                        self.soltadas(l.imagenes);
                    }
                    self.fallar("abrir", l.fallos);
                }
                Mensaje::Abierta(ruta, Ok(doc)) => {
                    let nombre = nombre_de(&ruta);
                    self.agregar(nombre, Some(ruta), doc);
                }
                Mensaje::Abierta(ruta, Err(motivo)) => {
                    self.fallar("abrir", vec![Fallo { que: nombre_de(&ruta), motivo }]);
                }
                Mensaje::Pegar(l) if l.imagenes.is_empty() && l.fallos.is_empty() => self.pegar_interno(),
                Mensaje::Pegar(l) => {
                    if !l.imagenes.is_empty() {
                        self.pegar_o_preguntar(l.imagenes);
                    }
                    self.fallar("pegar", l.fallos);
                }
                Mensaje::Jpg(j) if self.dialogo.is_none() => self.dialogo = Some(Dialogo::Jpg(j)),
                Mensaje::Existe(e) if self.dialogo.is_none() => self.dialogo = Some(Dialogo::Reemplazar(e)),
                Mensaje::Jpg(_) | Mensaje::Existe(_) => {
                    self.cerrar_al_guardar = None;
                    self.avisar("No se guardó: cierra primero la ventana que tienes abierta");
                }
                Mensaje::Guardada { id, paso, ruta, calidad, r: Ok(()) } => {
                    self.avisar(format!("Guardado en {}", ruta.display()));
                    self.anotar_reciente(&ruta);
                    if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
                        p.hist.marcar_guardado(paso);
                        // Solo cuenta el formato que se eligio, no volver a guardar una abierta.
                        if p.ruta.as_ref() != Some(&ruta) {
                            let formato = ruta.extension().map(|e| e.to_string_lossy().to_lowercase());
                            let a = &mut self.memoria.ajustes;
                            *(if p.doc.capas.len() > 1 { &mut a.formato_capas } else { &mut a.formato }) = formato;
                        }
                        p.nombre = nombre_de(&ruta);
                        p.ruta = Some(ruta);
                        p.calidad = calidad;
                    }
                    if self.cerrar_al_guardar.take_if(|c| *c == id).is_some() {
                        self.cerrar(id);
                    }
                }
                Mensaje::Guardada { r: Err(motivo), ruta, .. } => {
                    self.cerrar_al_guardar = None;
                    self.fallar("guardar", vec![Fallo { que: nombre_de(&ruta), motivo }]);
                }
                Mensaje::SinGuardar => self.cerrar_al_guardar = None,
            }
        }
    }

    /// Muestra lo que salio mal. Si ya hay otro dialogo no lo pisa: avisa abajo.
    pub fn fallar(&mut self, accion: &'static str, mut nuevos: Vec<Fallo>) {
        match &mut self.dialogo {
            _ if nuevos.is_empty() => {}
            None => self.dialogo = Some(Dialogo::Error { accion, fallos: nuevos }),
            Some(Dialogo::Error { accion: a, fallos }) if *a == accion => fallos.append(&mut nuevos),
            Some(_) => {
                let f = &nuevos[0];
                self.avisar(format!("{}: {}", titulo_fallo(accion, &nuevos), f.motivo.replace('\n', " ")));
            }
        }
    }

    /// Deja de calcular la vista previa; si algo llega tarde se ignora.
    fn olvidar_calculo(&mut self) {
        if let Some(c) = self.calculo.take() {
            c.cancelar.store(true, Relaxed);
        }
        self.aceptando = false;
    }

    /// Lanza el calculo pendiente del dialogo de ajuste, de a uno por vez.
    fn calcular_ajuste(&mut self, ctx: &egui::Context, d: &mut Dialogo) {
        let Dialogo::Ajuste { ajuste, base, pendiente } = d else { return };
        if !*pendiente {
            return;
        }
        if let Some(c) = &self.calculo {
            // Mientras se arrastra se dejan ver los pasos intermedios; al soltar, el viejo ya no sirve.
            if !ctx.input(|i| i.pointer.any_down()) {
                c.cancelar.store(true, Relaxed);
            }
            return;
        }
        *pendiente = false;
        self.calculos += 1;
        let (numero, cancelar) = (self.calculos, Arc::new(AtomicBool::new(false)));
        self.calculo = Some(Calculo { numero, cancelar: cancelar.clone() });
        let (ajuste, base, sel) = (*ajuste, base.clone(), self.p().doc.seleccion.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut c = base.clone();
            ajuste.aplicar_cancelable(&mut c, &base, sel.as_deref(), &cancelar);
            let bloques = (!cancelar.load(Relaxed)).then_some(c.bloques);
            _ = tx.send(Mensaje::Ajustado { numero, bloques });
            ctx.request_repaint();
        });
    }

    #[cfg(test)]
    pub fn calculando(&self) -> bool {
        self.calculo.is_some() || matches!(self.dialogo, Some(Dialogo::Ajuste { pendiente: true, .. }))
    }

    fn cerrar(&mut self, id: u64) {
        self.pestanas.retain(|p| p.id != id);
        if self.pestanas.is_empty() {
            self.agregar("Sin título".into(), None, Documento::nuevo(1280, 720, Some([255; 4])));
        }
        self.actual = self.actual.min(self.pestanas.len() - 1);
    }

    fn pedir_cerrar(&mut self, id: u64) {
        self.pestanas.iter_mut().filter(|p| p.id == id).for_each(Pestana::terminar_texto);
        self.pestanas.iter_mut().filter(|p| p.id == id).for_each(Pestana::fijar_figura);
        if self.pestanas.iter().any(|p| p.id == id && p.hist.modificado()) {
            self.dialogo = Some(Dialogo::Cerrar(id));
        } else {
            self.cerrar(id);
        }
    }

    // ---- Portapapeles ----

    fn clip(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.portapapeles.is_none() {
            self.portapapeles = arboard::Clipboard::new().ok();
        }
        self.portapapeles.as_mut()
    }

    fn copiar(&mut self, todo: bool) -> bool {
        let d = &self.pestanas[self.actual].doc;
        let c = if todo {
            let mut plano = d.clone();
            plano.aplanar();
            plano.copiar()
        } else {
            d.copiar()
        };
        let Some((w, h, pix)) = c else { return false };
        if !cfg!(test)
            && let Some(c) = self.clip()
        {
            let bytes = pix.as_flattened().to_vec();
            _ = c.set_image(arboard::ImageData { width: w, height: h, bytes: bytes.into() });
        }
        self.copiado = Some((w, h, pix));
        true
    }

    fn pegar(&mut self, ctx: &egui::Context) {
        if cfg!(test) {
            return self.pegar_interno();
        }
        self.en_hilo(ctx, || Mensaje::Pegar(traer::portapapeles()));
    }

    /// Lo ultimo que se copio aqui, por si el sistema no deja leer el portapapeles.
    fn pegar_interno(&mut self) {
        let Some((w, h, pix)) = self.copiado.clone() else {
            return self.avisar("El portapapeles no tiene ninguna imagen");
        };
        self.pegar_o_preguntar(vec![Traida::de_pixeles(w, h, &pix)]);
    }

    /// Si algo no entra en el lienzo se ofrece agrandarlo.
    pub fn pegar_o_preguntar(&mut self, v: Vec<Traida>) {
        if self.dialogo.is_some() {
            return self.avisar("Cierra primero la ventana que tienes abierta y vuelve a pegar");
        }
        let d = &self.p().doc;
        if medida_con(d, &v) == [d.w, d.h] {
            self.pegar_traidas(v);
        } else {
            let fondo_opaco = d.fondo_opaco();
            self.dialogo = Some(Dialogo::Agrandar { v, fondo_opaco });
        }
    }

    /// Cada imagen queda en su propia capa.
    pub fn pegar_traidas(&mut self, v: Vec<Traida>) {
        self.herramienta = Herramienta::Mover;
        for t in v {
            let pix = t.doc.componer().pixeles();
            self.p().pegar(t.doc.w, t.doc.h, pix);
        }
    }

    /// Escucha lo que se arrastra desde otros programas. En X11 lo hace winit: ver `ui`.
    pub fn aceptar_soltados(&mut self, cc: &eframe::CreationContext<'_>) {
        #[cfg(target_os = "linux")]
        {
            use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
            let Ok(RawDisplayHandle::Wayland(h)) = cc.display_handle().map(|h| h.as_raw()) else { return };
            let (tx, ctx) = (self.tx.clone(), cc.egui_ctx.clone());
            let avisar = move |a| {
                use crate::soltar::Aviso;
                _ = tx.send(match a {
                    Aviso::Encima(e) => Mensaje::Encima(e),
                    Aviso::Leyendo => Mensaje::Leyendo,
                    Aviso::Soltado(r) => Mensaje::Soltado(r),
                });
                ctx.request_repaint();
            };
            // SAFETY: es la conexion de esta ventana y `on_exit` cierra la escucha antes que ella.
            self.escucha = unsafe { crate::soltar::escuchar(h.display.as_ptr(), avisar) };
        }
        #[cfg(not(target_os = "linux"))]
        let _ = cc;
    }

    /// Como en Paint.NET, se pregunta que hacer; salvo que solo este la imagen vacia del principio.
    pub fn soltadas(&mut self, v: Vec<Traida>) {
        let vacia = self.pestanas.len() == 1 && self.p().ruta.is_none() && self.p().hist.pasos().len() == 1;
        if let Some(Dialogo::Ajuste { .. }) = self.dialogo {
            return self.avisar("Termina primero el ajuste que tienes abierto");
        }
        if vacia {
            self.abrir_traidas(v);
        } else {
            self.dialogo = Some(Dialogo::Soltar(v));
        }
    }

    fn abrir_traidas(&mut self, v: Vec<Traida>) {
        for t in v {
            match self.pestanas.iter().position(|p| t.ruta.is_some() && p.ruta == t.ruta) {
                Some(i) => self.actual = i,
                None => self.agregar(t.nombre, t.ruta, t.doc),
            }
        }
    }

    /// Convierte Ctrl+C, X y V. Escribiendo en un campo son de texto; si no, de imagen.
    pub fn teclas_portapapeles(&mut self, eventos: &mut [egui::Event], escribiendo: bool) {
        for e in eventos {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { continue };
            if !modifiers.command_only() {
                continue;
            }
            *e = match key {
                Key::C => egui::Event::Copy,
                Key::X => egui::Event::Cut,
                Key::V if escribiendo => {
                    let texto = self.clip().and_then(|c| c.get_text().ok()).unwrap_or_default();
                    egui::Event::Paste(texto.replace("\r\n", "\n"))
                }
                Key::V => egui::Event::Paste(String::new()),
                _ => continue,
            };
        }
    }

    // ---- Ordenes ----

    pub fn ejecutar(&mut self, ctx: &egui::Context, o: Orden) {
        let (w, h) = (self.p().doc.w, self.p().doc.h);
        let color = self.primario.px();
        if self.orden_en_texto(ctx, o) {
            return;
        }
        match o {
            Orden::Nuevo => {
                let copiado = self.copiado.as_ref().map(|c| [c.0, c.1]);
                let n = Nueva::abrir(ctx, &self.pestanas[self.actual].doc, copiado);
                self.dialogo = Some(Dialogo::Nuevo(n.into()));
            }
            Orden::Abrir => self.dialogo_abrir(ctx, false),
            Orden::Guardar => self.guardar(ctx, false),
            Orden::GuardarComo => self.guardar(ctx, true),
            Orden::Cerrar => {
                let id = self.p().id;
                self.pedir_cerrar(id);
            }
            Orden::Salir => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Orden::Deshacer => {
                if !self.p().cancelar() {
                    self.p().viajar(|h| h.deshacer());
                }
            }
            Orden::Rehacer => self.p().viajar(|h| h.rehacer()),
            Orden::Copiar => _ = self.copiar(false),
            Orden::CopiarTodo => _ = self.copiar(true),
            Orden::Cortar => {
                if self.copiar(false) {
                    self.p().editar("Cortar", borrar);
                }
            }
            Orden::Pegar => self.pegar(ctx),
            Orden::Borrar => self.p().editar("Borrar selección", borrar),
            Orden::Rellenar => self.p().editar("Rellenar", |d| {
                let sel = d.seleccion.clone();
                let todo = nucleo::Mascara::nueva(d.w, d.h, 255);
                nucleo::figuras::rellenar(d.capa_mut(), &todo, sel.as_deref(), color);
                true
            }),
            Orden::Todo => self.p().seleccionar_todo(),
            Orden::Nada => self.p().deseleccionar(),
            Orden::Invertir => self.p().editar("Invertir selección", |d| {
                let habia = d.seleccion.is_some();
                d.invertir_seleccion();
                habia
            }),
            Orden::SuavizarSel => {
                if self.p().doc.seleccion.is_some() {
                    self.dialogo = Some(Dialogo::Suavizar { radio: 5.0 });
                } else {
                    self.avisar("Primero selecciona algo");
                }
            }
            Orden::Recortar => {
                if self.p().doc.seleccion.is_none() {
                    self.avisar("Primero selecciona la zona que quieres conservar");
                }
                self.p().editar("Recortar", |d| d.recortar_a_seleccion());
            }
            Orden::Redimensionar => self.dialogo = Some(Dialogo::Redimensionar { w, h, proporcion: true, suave: true }),
            Orden::TamanoLienzo => self.dialogo = Some(Dialogo::Lienzo { w, h, ancla: (0, 0) }),
            Orden::GirarDer => self.p().editar("Girar 90° a la derecha", |d| hecho(d.girar_derecha())),
            Orden::GirarIzq => self.p().editar("Girar 90° a la izquierda", |d| hecho(d.girar_izquierda())),
            Orden::VoltearH => self.p().editar("Voltear horizontal", |d| hecho(d.voltear(true))),
            Orden::VoltearV => self.p().editar("Voltear vertical", |d| hecho(d.voltear(false))),
            Orden::Aplanar => self.p().editar("Aplanar", |d| d.capas.len() > 1 && hecho(d.aplanar())),
            Orden::CapaNueva => self.p().editar("Capa nueva", |d| hecho(d.agregar_capa())),
            Orden::CapaDuplicar => self.p().editar("Duplicar capa", |d| hecho(d.duplicar_capa())),
            Orden::CapaBorrar => {
                if self.p().doc.capas.len() == 1 {
                    self.avisar("La imagen necesita al menos una capa");
                }
                self.p().editar("Eliminar capa", |d| d.borrar_capa());
            }
            Orden::CapaFusionar => self.p().editar("Fusionar hacia abajo", |d| d.fusionar_abajo()),
            Orden::CapaSubir => self.p().editar("Subir capa", |d| d.mover_capa(d.activa, d.activa + 1)),
            Orden::CapaBajar => self.p().editar("Bajar capa", |d| d.activa > 0 && d.mover_capa(d.activa, d.activa - 1)),
            Orden::CapaVoltearH => self.p().editar("Voltear capa horizontal", |d| voltear_capa(d, true)),
            Orden::CapaVoltearV => self.p().editar("Voltear capa vertical", |d| voltear_capa(d, false)),
            Orden::Ajustar(a @ (Ajuste::Invertir | Ajuste::Grises | Ajuste::Sepia)) => {
                self.p().editar(a.nombre(), |d| {
                    let (base, sel) = (d.capa().clone(), d.seleccion.clone());
                    a.aplicar(d.capa_mut(), &base, sel.as_deref());
                    true
                });
            }
            Orden::Ajustar(ajuste) => {
                self.p().soltar();
                let base = self.p().doc.capa().clone();
                self.graficas = graficas::Estado::abrir(ctx, &ajuste, &base, self.p().doc.seleccion.clone());
                self.dialogo = Some(Dialogo::Ajuste { ajuste, base, pendiente: true });
            }
            Orden::ZoomMas => self.p().vista.saltar_zoom(1, None),
            Orden::ZoomMenos => self.p().vista.saltar_zoom(-1, None),
            Orden::ZoomReal => self.p().vista.poner_zoom(1.0, None),
            Orden::ZoomAjustar => self.p().vista.ajustar = true,
            Orden::PantallaCompleta => {
                let llena = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!llena));
            }
            Orden::Atajos => self.dialogo = Some(Dialogo::Atajos),
        }
    }

    fn teclado(&mut self, ctx: &egui::Context) {
        // F11 vale siempre, tambien con un dialogo abierto o escribiendo.
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
            self.ejecutar(ctx, Orden::PantallaCompleta);
        }
        if self.dialogo.is_some() || self.capa_arrastrada.is_some() || ctx.text_edit_focused() {
            return;
        }
        let escribiendo = self.p().texto.is_some();
        if escribiendo {
            self.teclas_texto(ctx);
        }
        let mut ordenes = vec![];
        ctx.input_mut(|i| {
            for (o, m, k) in ATAJOS {
                if i.consume_shortcut(&Atajo::new(m, k)) {
                    ordenes.push(o);
                }
            }
            for e in &i.events {
                match e {
                    egui::Event::Copy => ordenes.push(Orden::Copiar),
                    egui::Event::Cut => ordenes.push(Orden::Cortar),
                    egui::Event::Paste(_) | egui::Event::PasteImage(_) => ordenes.push(Orden::Pegar),
                    _ => {}
                }
            }
        });
        for o in ordenes {
            self.ejecutar(ctx, o);
        }
        // Escribiendo en la imagen, las letras no cambian de herramienta.
        if escribiendo {
            return;
        }
        let pulsada = |k| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(k));
        use Herramienta::*;
        let rueda = |actual: Herramienta, v: &[Herramienta]| {
            v.iter().position(|h| *h == actual).map_or(v[0], |i| v[(i + 1) % v.len()])
        };
        for (k, v) in [
            (Key::S, &[SelRect, Lazo, SelElipse, Varita][..]),
            (Key::M, &[Mover]),
            (Key::H, &[Mano]),
            (Key::B, &[Pincel]),
            (Key::P, &[Lapiz]),
            (Key::E, &[Borrador]),
            (Key::U, &[Difuminar]),
            (Key::F, &[Bote]),
            (Key::G, &[Degradado]),
            (Key::K, &[Cuentagotas]),
            (Key::T, &[Texto]),
            (Key::L, &[Clonar]),
            (Key::O, &[Linea, Figuras]),
        ] {
            if pulsada(k) {
                self.cambiar_herramienta(rueda(self.herramienta, v));
            }
        }
        if pulsada(Key::X) {
            std::mem::swap(&mut self.primario, &mut self.secundario);
        }
        let paso = (self.op.diametro * 0.15).max(1.0).round();
        if pulsada(Key::OpenBracket) {
            self.op.diametro = (self.op.diametro - paso).max(1.0);
        }
        if pulsada(Key::CloseBracket) {
            self.op.diametro = (self.op.diametro + paso).min(MAX_PX);
        }
        if pulsada(Key::Enter) {
            self.p().fijar_figura();
        }
        if pulsada(Key::Escape) && !self.p().cancelar() {
            if self.herramienta == Mover && self.p().flotante.is_some() {
                self.p().soltar();
            }
            self.p().deseleccionar();
        }
    }

    fn cambiar_herramienta(&mut self, h: Herramienta) {
        if self.herramienta != h {
            self.p().soltar();
            self.herramienta = h;
        }
    }

    // ---- Interfaz ----

    fn menus(&mut self, ui: &mut Ui) {
        let mut orden = None;
        let mut pegar_archivo = false;
        egui::MenuBar::new().ui(ui, |ui| {
            let mut op = |ui: &mut Ui, texto: &str, o: Orden| {
                let mut b = egui::Button::new((icono(iconos_menu::de_orden(o)), texto));
                let atajo = match o {
                    Orden::Copiar => Some("Ctrl+C".to_string()),
                    Orden::Cortar => Some("Ctrl+X".to_string()),
                    Orden::Pegar => Some("Ctrl+V".to_string()),
                    _ => ATAJOS.iter().find(|a| a.0 == o).map(|a| atajo_texto(a.1, a.2)),
                };
                if let Some(a) = atajo {
                    b = b.shortcut_text(a);
                }
                if ui.add(b).clicked() {
                    orden = Some(o);
                }
            };
            ui.menu_button("Archivo", |ui| {
                preparar(ui, 254.0);
                op(ui, "Nueva…", Orden::Nuevo);
                op(ui, "Abrir…", Orden::Abrir);
                self.menu_recientes(ui);
                let importar = icono(iconos::Glifo::Menu(Dibujo::Importar));
                if ui.button((importar, "Importar como capa…")).clicked() {
                    pegar_archivo = true;
                }
                ui.separator();
                op(ui, "Guardar", Orden::Guardar);
                op(ui, "Guardar como…", Orden::GuardarComo);
                ui.separator();
                op(ui, "Cerrar imagen", Orden::Cerrar);
                op(ui, "Salir", Orden::Salir);
            });
            ui.menu_button("Editar", |ui| {
                preparar(ui, 274.0);
                op(ui, "Deshacer", Orden::Deshacer);
                op(ui, "Rehacer", Orden::Rehacer);
                ui.separator();
                op(ui, "Cortar", Orden::Cortar);
                op(ui, "Copiar", Orden::Copiar);
                op(ui, "Copiar todas las capas", Orden::CopiarTodo);
                op(ui, "Pegar en capa nueva", Orden::Pegar);
                ui.separator();
                op(ui, "Seleccionar todo", Orden::Todo);
                op(ui, "Deseleccionar", Orden::Nada);
                op(ui, "Invertir selección", Orden::Invertir);
                op(ui, "Difuminar borde de la selección…", Orden::SuavizarSel);
                ui.separator();
                op(ui, "Rellenar con el color primario", Orden::Rellenar);
                op(ui, "Borrar selección", Orden::Borrar);
            });
            ui.menu_button("Imagen", |ui| {
                preparar(ui, 254.0);
                op(ui, "Recortar a la selección", Orden::Recortar);
                op(ui, "Cambiar tamaño…", Orden::Redimensionar);
                op(ui, "Tamaño del lienzo…", Orden::TamanoLienzo);
                ui.separator();
                op(ui, "Girar a la derecha", Orden::GirarDer);
                op(ui, "Girar a la izquierda", Orden::GirarIzq);
                op(ui, "Voltear horizontal", Orden::VoltearH);
                op(ui, "Voltear vertical", Orden::VoltearV);
                ui.separator();
                op(ui, "Aplanar", Orden::Aplanar);
            });
            ui.menu_button("Capas", |ui| {
                preparar(ui, 254.0);
                op(ui, "Capa nueva", Orden::CapaNueva);
                op(ui, "Duplicar capa", Orden::CapaDuplicar);
                op(ui, "Eliminar capa", Orden::CapaBorrar);
                op(ui, "Fusionar hacia abajo", Orden::CapaFusionar);
                ui.separator();
                op(ui, "Subir", Orden::CapaSubir);
                op(ui, "Bajar", Orden::CapaBajar);
                ui.separator();
                op(ui, "Voltear capa horizontal", Orden::CapaVoltearH);
                op(ui, "Voltear capa vertical", Orden::CapaVoltearV);
            });
            ui.menu_button("Ajustes", |ui| {
                preparar(ui, 214.0);
                op(ui, "Brillo y contraste…", Orden::Ajustar(Ajuste::BrilloContraste { brillo: 0.0, contraste: 0.0 }));
                op(
                    ui,
                    "Tono y saturación…",
                    Orden::Ajustar(Ajuste::TonoSaturacion { tono: 0.0, saturacion: 0.0, luz: 0.0 }),
                );
                op(ui, "Curvas…", Orden::Ajustar(ajustes::CURVAS));
                op(ui, "Niveles…", Orden::Ajustar(ajustes::NIVELES));
                ui.separator();
                op(ui, "Blanco y negro", Orden::Ajustar(Ajuste::Grises));
                op(ui, "Sepia", Orden::Ajustar(Ajuste::Sepia));
                op(ui, "Invertir colores", Orden::Ajustar(Ajuste::Invertir));
            });
            ui.menu_button("Efectos", |ui| {
                preparar(ui, 214.0);
                let gota = icono(iconos::Glifo::De(Herramienta::Difuminar));
                ui.menu_button((gota, "Desenfoques"), |ui| {
                    preparar(ui, 244.0);
                    for a in ajustes::DESENFOQUES {
                        op(ui, &format!("{}…", a.nombre()), Orden::Ajustar(a));
                    }
                });
                ui.menu_button((icono(iconos::Glifo::Ruido { menos: false }), "Ruido"), |ui| {
                    preparar(ui, 204.0);
                    for a in ajustes::RUIDOS {
                        op(ui, &format!("{}…", a.nombre()), Orden::Ajustar(a));
                    }
                });
                ui.separator();
                op(ui, "Enfocar…", Orden::Ajustar(Ajuste::Enfocar { radio: 3.0, cantidad: 80.0 }));
                op(ui, "Pixelar…", Orden::Ajustar(Ajuste::Pixelar { lado: 10 }));
            });
            ui.menu_button("Ver", |ui| {
                preparar(ui, 214.0);
                op(ui, "Acercar", Orden::ZoomMas);
                op(ui, "Alejar", Orden::ZoomMenos);
                op(ui, "Tamaño real", Orden::ZoomReal);
                op(ui, "Ajustar a la ventana", Orden::ZoomAjustar);
                ui.separator();
                iconos_menu::casilla(ui, &mut self.op.iman, "Ajustar a los bordes");
                op(ui, "Pantalla completa", Orden::PantallaCompleta);
            });
            ui.menu_button("Ayuda", |ui| {
                preparar(ui, 190.0);
                op(ui, "Atajos de teclado", Orden::Atajos);
            });
        });
        if pegar_archivo {
            self.dialogo_abrir(ui.ctx(), true);
        }
        if let Some(o) = orden {
            self.ejecutar(ui.ctx(), o);
        }
    }

    fn opciones(&mut self, ui: &mut Ui) {
        let h = self.herramienta;
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.label(RichText::new(h.nombre()).strong());
            ui.separator();
            let op = &mut self.op;
            if h.es_pincel() {
                let l = ui.label("Tamaño");
                numero::px(ui, &mut op.diametro, 1.0..=MAX_PX).labelled_by(l.id);
            }
            if matches!(h, Herramienta::Pincel | Herramienta::Borrador | Herramienta::Clonar) {
                let l = ui.label("Dureza");
                ui.add_enabled(op.suavizado, Slider::new(&mut op.dureza, 0.0..=100.0).fixed_decimals(0).suffix(" %"))
                    .labelled_by(l.id);
                let l = ui.label("Opacidad");
                ui.add(Slider::new(&mut op.opacidad, 1.0..=100.0).fixed_decimals(0).suffix(" %")).labelled_by(l.id);
                ui.checkbox(&mut op.suavizado, "Suavizar borde");
            }
            let mut cambio = false;
            match h {
                Herramienta::Clonar => {
                    ui.separator();
                    ui.label("Tomar de");
                    ui.selectable_value(&mut op.clonar_todo, false, "Capa del origen");
                    ui.selectable_value(&mut op.clonar_todo, true, "Toda la imagen");
                }
                Herramienta::Difuminar => {
                    let l = ui.label("Fuerza");
                    ui.add(Slider::new(&mut op.fuerza, 0.5..=20.0).fixed_decimals(1)).labelled_by(l.id);
                }
                Herramienta::Varita | Herramienta::Bote => {
                    let l = ui.label("Tolerancia");
                    let s = Slider::new(&mut op.tolerancia, 0.0..=100.0).fixed_decimals(0).suffix(" %");
                    cambio |= ui.add(s).labelled_by(l.id).changed();
                    cambio |= ui.checkbox(&mut op.contigua, "Solo zona contigua").changed();
                    cambio |= ui.checkbox(&mut op.toda_la_imagen, "Mirar todas las capas").changed();
                }
                Herramienta::Degradado => {
                    ui.selectable_value(&mut op.radial, false, "Lineal");
                    ui.selectable_value(&mut op.radial, true, "Radial");
                    ui.separator();
                    ui.selectable_value(&mut op.a_transparente, false, "Primario a secundario");
                    ui.selectable_value(&mut op.a_transparente, true, "Primario a transparente");
                }
                Herramienta::Figuras => crate::trazado::opciones(ui, op),
                Herramienta::Linea => crate::trazado::opciones_linea(ui, op),
                Herramienta::Mover => {
                    if let Some(f) = &self.pestanas[self.actual].flotante {
                        let t = |i: usize, n: usize| (f.escala[i].abs() * n as f32).round();
                        ui.label(format!("{} × {} px", t(0, f.w), t(1, f.h)));
                        ui.label(format!("{:.1}°", f.angulo.to_degrees().rem_euclid(360.0)));
                    }
                }
                Herramienta::Texto => crate::texto::opciones(ui, &mut self.lista_fuentes, op),
                _ => {}
            }
            if h.es_seleccion() {
                if h == Herramienta::Varita {
                    ui.separator();
                }
                for (n, m) in [
                    ("Nueva", Combinar::Reemplazar),
                    ("Sumar", Combinar::Sumar),
                    ("Restar", Combinar::Restar),
                    ("Cruzar", Combinar::Cruzar),
                ] {
                    ui.selectable_value(&mut op.modo_sel, m, n);
                }
            }
            if cambio && h == Herramienta::Varita {
                self.pestanas[self.actual].repetir_varita(&self.op);
            }
        });
    }

    fn barra_pestanas(&mut self, ui: &mut Ui) {
        let (mut ir, mut cerrar) = (None, None);
        // La rueda del mouse recorre las pestanas.
        ui.style_mut().always_scroll_the_only_direction = true;
        let (actual, cuadros) = (self.actual, self.texturas.cuadros.id());
        let nueva = std::mem::replace(&mut self.pestana_vista, self.pestanas[actual].id) != self.pestana_vista;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, p) in self.pestanas.iter_mut().enumerate() {
                    let (r, clic, cierra) = pestana(ui, p, i == actual, cuadros);
                    if clic {
                        ir = Some(i);
                    }
                    if cierra {
                        cerrar = Some(p.id);
                    }
                    if i == actual && nueva {
                        ui.scroll_to_rect(r, None);
                    }
                }
            });
        });
        if let Some(i) = ir {
            self.p().fijar_figura();
            self.p().cancelar();
            self.actual = i;
            self.renombrando = None;
        }
        if let Some(id) = cerrar {
            self.pedir_cerrar(id);
        }
    }

    fn caja_herramientas(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let mut nueva = None;
        for par in Herramienta::TODAS.chunks(2) {
            ui.horizontal(|ui| {
                for &h in par {
                    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
                    let elegida = h == self.herramienta;
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, elegida, h.nombre()));
                    let v = ui.style().interact_selectable(&resp, elegida);
                    if elegida || resp.hovered() {
                        ui.painter().rect_filled(r, 6.0, if elegida { ACENTO } else { v.weak_bg_fill });
                    }
                    let c = if elegida { Color32::WHITE } else { v.fg_stroke.color };
                    iconos::herramienta(ui.painter(), r.shrink(6.0), h, c);
                    let resp = resp.on_hover_ui(|ui| {
                        ui.label(RichText::new(format!("{} ({})", h.nombre(), h.tecla())).strong());
                        ui.label(h.ayuda());
                    });
                    if resp.clicked() {
                        nueva = Some(h);
                    }
                }
            });
        }
        if let Some(h) = nueva {
            self.cambiar_herramienta(h);
        }
        ui.add_space(8.0);
        let c = self.texturas.cuadros.id();
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if color::muestras(ui, self.primario.px(), self.secundario.px(), c) {
                std::mem::swap(&mut self.primario, &mut self.secundario);
            }
        });
    }

    fn panel_color(&mut self, ui: &mut Ui) {
        titulo(ui, "Color");
        let zona = egui::ScrollArea::vertical().id_salt("color").auto_shrink([false, false]);
        zona.show(ui, |ui| {
            let cuadros = self.texturas.cuadros.id();
            color::panel(ui, &mut self.primario, &mut self.secundario, &mut self.color, cuadros);
        });
    }

    fn panel_capas(&mut self, ui: &mut Ui) {
        titulo(ui, "Capas");
        let i = self.actual;
        let dibujando = self.pestanas[i].accion.is_some() || self.dialogo.is_some();
        self.refrescar_miniaturas(ui.ctx(), dibujando);
        let p = &mut self.pestanas[i];
        if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect()) {
            p.fijar_figura();
        }
        let activa = p.doc.activa;
        let mut registrar = None;
        ui.horizontal(|ui| {
            let c = p.doc.capa_mut();
            let l = ui.add_sized([62.0, 18.0], egui::Label::new("Opacidad"));
            let mut v = c.opacidad as f32 / 2.55;
            // Con `fixed_decimals` redondearia la opacidad aunque nadie la toque.
            let s = Slider::new(&mut v, 0.0..=100.0).custom_formatter(|v, _| format!("{v:.0}")).suffix(" %");
            let r = ui.add(s).labelled_by(l.id);
            if r.changed() {
                c.opacidad = (v * 2.55).round() as u8;
            }
            if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus()) {
                registrar = Some("Opacidad de capa");
            }
        });
        ui.horizontal(|ui| {
            let c = p.doc.capa_mut();
            let l = ui.add_sized([62.0, 18.0], egui::Label::new("Mezcla"));
            let lista = egui::ComboBox::from_id_salt("mezcla").selected_text(c.mezcla.nombre()).width(130.0);
            let r = lista.show_ui(ui, |ui| {
                for m in Mezcla::TODAS {
                    if ui.selectable_value(&mut c.mezcla, m, m.nombre()).changed() {
                        registrar = Some("Modo de mezcla");
                    }
                }
            });
            r.response.labelled_by(l.id);
        });
        ui.add_space(2.0);

        let mut orden = None;
        let marco = egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 4));
        Panel::bottom("botones-capas").frame(marco).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (t, ayuda, o) in [
                    ("+", "Capa nueva", Orden::CapaNueva),
                    ("−", "Eliminar capa", Orden::CapaBorrar),
                    ("", "Subir capa", Orden::CapaSubir),
                    ("", "Bajar capa", Orden::CapaBajar),
                ] {
                    let r =
                        ui.add_sized([28.0, 24.0], egui::Button::new(t)).on_hover_text(ayuda).accessible_name(ayuda);
                    if t.is_empty() {
                        let k = if o == Orden::CapaSubir { 1.0 } else { -1.0 };
                        let v = [(-5.0, 2.5), (0.0, -3.0), (5.0, 2.5)].map(|(x, y)| r.rect.center() + vec2(x, y * k));
                        ui.painter().add(egui::Shape::line(v.to_vec(), Stroke::new(1.6, ui.visuals().text_color())));
                    }
                    if r.clicked() {
                        orden = Some(o);
                    }
                }
                if ui.button("Duplicar").clicked() {
                    orden = Some(Orden::CapaDuplicar);
                }
                if ui.button("Fusionar").on_hover_text("Juntar con la capa de abajo").clicked() {
                    orden = Some(Orden::CapaFusionar);
                }
            })
        });

        let mut elegir = None;
        let mut nombre_nuevo = None;
        let mut reordenar = None;
        // Se puede encoger hasta que quede a la vista una sola fila.
        let lista = egui::ScrollArea::vertical().id_salt("capas").min_scrolled_height(38.0);
        lista.auto_shrink([false, false]).show(ui, |ui| {
            let mut filas = vec![];
            for k in (0..p.doc.capas.len()).rev() {
                let ancho = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(vec2(ancho, 38.0), Sense::click_and_drag());
                filas.push(r);
                let nombre = p.doc.capas[k].nombre.clone();
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, k == activa, &nombre));
                let fondo = if k == activa {
                    ACENTO.gamma_multiply(0.55)
                } else if resp.hovered() {
                    ui.visuals().widgets.hovered.weak_bg_fill
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(r, 5.0, fondo);
                let ojo = Rect::from_center_size(r.left_center() + vec2(16.0, 0.0), vec2(26.0, 30.0));
                let ro = ui.interact(ojo, resp.id.with("ojo"), Sense::click()).on_hover_text("Mostrar u ocultar");
                let visible = p.doc.capas[k].visible;
                ro.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, visible, format!("Ver {nombre}"))
                });
                let texto = ui.visuals().text_color();
                let c = if visible { texto } else { texto.gamma_multiply(0.45) };
                iconos::ojo(ui.painter(), Rect::from_center_size(ojo.center(), vec2(17.0, 17.0)), visible, c);
                if ro.clicked() {
                    p.doc.capas[k].visible = !visible;
                    registrar = Some(if visible { "Ocultar capa" } else { "Mostrar capa" });
                }
                if let Some((_, t)) = self.miniaturas.get(k) {
                    let hueco = Rect::from_center_size(r.left_center() + vec2(54.0, 0.0), vec2(42.0, 30.0));
                    let s = t.resolution_vec2();
                    let q = Rect::from_center_size(hueco.center(), s * (hueco.width() / s.x).min(hueco.height() / s.y));
                    let mut m = egui::Mesh::with_texture(self.texturas.cuadros.id());
                    m.add_rect_with_uv(q, Rect::from_min_size(egui::Pos2::ZERO, q.size() / 8.0), Color32::WHITE);
                    ui.painter().add(egui::Shape::mesh(m));
                    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(t.id(), q, uv, Color32::WHITE);
                }
                let zona = Rect::from_min_max(r.min + vec2(82.0, 0.0), r.max - vec2(4.0, 0.0));
                match &mut self.renombrando {
                    Some((j, texto)) if *j == k => {
                        let e = ui
                            .put(zona.shrink2(vec2(0.0, 8.0)), egui::TextEdit::singleline(texto))
                            .accessible_name("Nombre de la capa");
                        if e.lost_focus() {
                            nombre_nuevo = Some((k, texto.clone(), ui.input(|i| i.key_pressed(Key::Escape))));
                        } else {
                            e.request_focus();
                        }
                    }
                    _ => {
                        let g = ui.painter().layout(nombre, egui::FontId::proportional(13.5), c, f32::INFINITY);
                        let pos = egui::pos2(zona.left(), zona.center().y - g.size().y / 2.0);
                        ui.painter().with_clip_rect(zona.intersect(ui.clip_rect())).galley(pos, g, c);
                    }
                }
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    self.capa_arrastrada = Some(k);
                }
                if self.capa_arrastrada == Some(k) {
                    ui.painter().rect_filled(r, 5.0, ui.visuals().panel_fill.gamma_multiply(0.6));
                }
                if resp.double_clicked() {
                    self.renombrando = Some((k, p.doc.capas[k].nombre.clone()));
                } else if resp.clicked() {
                    elegir = Some(k);
                }
            }
            if let (Some(de), Some(m)) = (self.capa_arrastrada, ui.input(|i| i.pointer.latest_pos())) {
                // Hueco donde caeria: cuantas filas quedan por encima del mouse.
                let hueco = filas.iter().filter(|r| r.center().y < m.y).count();
                let n = filas.len();
                let fila = n - 1 - de;
                let destino = n - 1 - if hueco > fila { hueco - 1 } else { hueco };
                let encima =
                    ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("fantasma")));
                let r = Rect::from_center_size(egui::pos2(filas[0].center().x, m.y), filas[0].size());
                encima.rect(r, 4.0, Color32::from_black_alpha(170), Stroke::new(1.0, ACENTO), egui::StrokeKind::Inside);
                if let Some((_, t)) = self.miniaturas.get(de) {
                    let s = t.resolution_vec2();
                    let q = Rect::from_center_size(r.left_center() + vec2(54.0, 0.0), s * (42.0 / s.x).min(30.0 / s.y));
                    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    encima.image(t.id(), q, uv, Color32::WHITE);
                }
                let (lugar, fuente) = (r.left_center() + vec2(82.0, 0.0), egui::FontId::proportional(13.5));
                encima.text(lugar, egui::Align2::LEFT_CENTER, &p.doc.capas[de].nombre, fuente, Color32::WHITE);
                if destino != de {
                    let y = if hueco < n { filas[hueco].top() } else { filas[n - 1].bottom() } - 2.5;
                    let y = y.max(ui.clip_rect().top() + 1.0);
                    encima.hline(filas[0].x_range(), y, Stroke::new(3.0, ACENTO));
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                // Cerca del borde la lista avanza sola.
                let z = ui.clip_rect();
                let empuje = (z.top() + 12.0 - m.y).max(0.0) - (m.y - z.bottom() + 12.0).max(0.0);
                if empuje != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, empuje.clamp(-8.0, 8.0)));
                    ui.ctx().request_repaint();
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.capa_arrastrada = None;
                } else if !ui.input(|i| i.pointer.primary_down()) {
                    self.capa_arrastrada = None;
                    reordenar = Some((de, destino));
                }
            }
        });
        if let Some((de, a)) = reordenar.filter(|(de, a)| de != a) {
            p.editar("Mover capa", |d| d.mover_capa(de, a));
        }
        if let Some((k, texto, escape)) = nombre_nuevo {
            self.renombrando = None;
            let texto = texto.trim();
            if !escape && !texto.is_empty() && k < p.doc.capas.len() && p.doc.capas[k].nombre != texto {
                p.doc.capas[k].nombre = texto.into();
                registrar = Some("Renombrar capa");
            }
        }
        if let Some(n) = registrar {
            p.registrar(n);
        }
        if let Some(k) = elegir {
            p.elegir_capa(k);
        }
        if let Some(o) = orden {
            self.ejecutar(ui.ctx(), o);
        }
    }

    fn refrescar_miniaturas(&mut self, ctx: &egui::Context, dibujando: bool) {
        let doc = &self.pestanas[self.actual].doc;
        self.miniaturas.truncate(doc.capas.len());
        for (k, c) in doc.capas.iter().enumerate() {
            let igual = self.miniaturas.get(k).is_some_and(|(v, _)| {
                (v.w, v.h) == (c.w, c.h) && v.bloques.iter().zip(&c.bloques).all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
            });
            if igual || (dibujando && k < self.miniaturas.len()) {
                continue;
            }
            let img = miniatura(c.w, c.h, [84.0, 60.0], |x, y| c.px(x, y));
            match self.miniaturas.get_mut(k) {
                Some(m) => {
                    m.1.set(img, TextureOptions::LINEAR);
                    m.0 = c.clone();
                }
                None => self.miniaturas.push((c.clone(), ctx.load_texture("miniatura", img, TextureOptions::LINEAR))),
            }
        }
    }

    fn panel_historial(&mut self, ui: &mut Ui) {
        titulo(ui, "Historial");
        let p = &mut self.pestanas[self.actual];
        let mut ir = None;
        let pos = p.hist.pos();
        let lista = egui::ScrollArea::vertical().id_salt("historial").auto_shrink([false, false]).stick_to_bottom(true);
        lista.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, paso) in p.hist.pasos().iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == pos, &paso.nombre));
                let v = ui.style().interact_selectable(&resp, i == pos);
                if i == pos || resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, v.weak_bg_fill);
                }
                // Lo que quedo por delante al deshacer se ve apagado.
                let c = if i > pos { v.text_color().gamma_multiply(0.45) } else { v.text_color() };
                let icono = Rect::from_center_size(r.left_center() + vec2(14.0, 0.0), vec2(16.0, 16.0));
                let g = iconos::de_paso(&paso.nombre).unwrap_or(iconos::Glifo::Efecto);
                iconos::glifo(ui.painter(), icono, g, c);
                let lapiz = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                let (lugar, fuente) = (r.left_center() + vec2(30.0, 0.0), egui::FontId::proportional(13.5));
                lapiz.text(lugar, egui::Align2::LEFT_CENTER, &paso.nombre, fuente, c);
                if resp.clicked() {
                    ir = Some(i);
                }
            }
        });
        if let Some(i) = ir {
            p.viajar(|h| Some(h.ir_a(i)));
        }
    }

    fn barra_estado(&mut self, ui: &mut Ui) {
        if self.aviso.as_ref().is_some_and(|a| a.1.elapsed() > Duration::from_secs(5)) {
            self.aviso = None;
        }
        ui.horizontal(|ui| {
            let i = self.actual;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let p = &mut self.pestanas[i];
                let mut z = p.vista.zoom * 100.0;
                let s = Slider::new(&mut z, 2.0..=6400.0).logarithmic(true).suffix(" %");
                // Con `fixed_decimals` redondearia el zoom aunque nadie lo toque.
                let s = s.custom_formatter(|v, _| format!("{v:.0}"));
                if ui.add(s).accessible_name("Zoom").changed() {
                    p.vista.poner_zoom(z / 100.0, None);
                }
                if ui.button("Ajustar").clicked() {
                    p.vista.ajustar = true;
                }
                ui.separator();
                ui.label(format!("{} × {} px", p.doc.w, p.doc.h));
                if p.accion.is_none()
                    && let Some(a) = p.caja_seleccion()
                {
                    ui.separator();
                    ui.label(format!("Selección {} × {}", a.ancho(), a.alto()));
                }
                if let Some(c) = p.cursor {
                    ui.separator();
                    ui.label(format!("{}, {}", c[0].floor(), c[1].floor()));
                }
                if self.esperando > 0 {
                    ui.spinner();
                }
                // El texto va al final para que ocupe solo lo que sobra.
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let texto = match &self.aviso {
                        Some((s, _)) => {
                            ui.ctx().request_repaint_after(Duration::from_secs(1));
                            RichText::new(s).color(Color32::from_rgb(250, 200, 110))
                        }
                        None if self.pestanas[i].ajustando() => RichText::new(
                            "Ajusta con los tiradores. Enter la fija, Esc la quita; otra figura también la fija.",
                        )
                        .weak(),
                        None => RichText::new(self.herramienta.ayuda()).weak(),
                    };
                    ui.add(egui::Label::new(texto).truncate());
                });
            });
        });
    }

    fn dialogos(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialogo.take() else { return };
        let mut fin = Fin::Seguir;
        let ajuste = matches!(d, Dialogo::Ajuste { .. });
        let tonos = matches!(d, Dialogo::Ajuste { ajuste: Ajuste::Curvas(_) | Ajuste::Niveles(_), .. });
        let mut contenido = |ui: &mut Ui| {
            ui.set_width(match d {
                Dialogo::Atajos => 430.0,
                Dialogo::Jpg(_) => crate::jpg::CAJA.x,
                Dialogo::Error { .. } | Dialogo::Agrandar { .. } => 370.0,
                Dialogo::Recuperar(_) => 460.0,
                _ => 320.0,
            });
            ui.spacing_mut().item_spacing.y = 8.0;
            fin = self.cuerpo_dialogo(ui, &mut d);
        };
        if ajuste {
            // Ventana suelta para poder ver la imagen mientras se mueven los controles.
            // Las graficas ocupan mas: empiezan sobre los paneles de la derecha.
            let derecha = ctx.content_rect().right() - 10.0;
            let (id, pivote, pos) = if tonos {
                ("tonos", Align2::RIGHT_TOP, [derecha, 80.0])
            } else {
                ("ajuste", Align2::LEFT_TOP, [90.0, 110.0])
            };
            egui::Window::new(id).title_bar(false).resizable(false).pivot(pivote).default_pos(pos).show(ctx, contenido);
        } else {
            egui::Modal::new(egui::Id::unique("dialogo")).show(ctx, &mut contenido);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            fin = Fin::Cancelar;
            if let Dialogo::Reemplazar(_) = d {
                self.cerrar_al_guardar = None;
            }
        }
        if matches!((&d, &fin), (Dialogo::Jpg(_), Fin::Cancelar)) {
            self.cerrar_al_guardar = None;
        }
        self.calcular_ajuste(ctx, &mut d);
        if let Dialogo::Ajuste { pendiente, .. } = &d {
            let listo = !*pendiente && self.calculo.is_none();
            self.aceptando |= matches!(fin, Fin::Aceptar);
            if !matches!(fin, Fin::Cancelar) {
                fin = if self.aceptando && listo { Fin::Aceptar } else { Fin::Seguir };
            }
        }
        match fin {
            Fin::Seguir => self.dialogo = Some(d),
            Fin::Cancelar => {
                self.olvidar_calculo();
                if let Dialogo::Ajuste { base, .. } = d {
                    self.p().doc.capa_mut().bloques = base.bloques;
                }
            }
            Fin::Aceptar => self.aceptar(ctx, d),
        }
    }

    fn cuerpo_dialogo(&mut self, ui: &mut Ui, d: &mut Dialogo) -> Fin {
        let lado = |ui: &mut Ui, v: &mut usize, nombre: &str| {
            numero::px(ui, v, 1..=nucleo::documento::MAX_LADO).accessible_name(nombre).changed()
        };
        match d {
            Dialogo::Nuevo(n) => n.cuerpo(ui, self.secundario.px()),
            Dialogo::Redimensionar { w, h, proporcion, suave } => {
                let (w0, h0) = (self.p().doc.w as f32, self.p().doc.h as f32);
                ui.heading("Cambiar tamaño de la imagen");
                let (cw, ch) = medidas(ui, |ui| lado(ui, w, "Ancho"), |ui| lado(ui, h, "Alto"));
                if *proporcion && cw {
                    *h = ((*w as f32 * h0 / w0).round() as usize).max(1);
                } else if *proporcion && ch {
                    *w = ((*h as f32 * w0 / h0).round() as usize).max(1);
                }
                ui.checkbox(proporcion, "Mantener la proporción");
                ui.checkbox(suave, "Suavizar (desactívalo para pixel art)");
                botones(ui, "Aplicar")
            }
            Dialogo::Lienzo { w, h, ancla } => {
                ui.heading("Tamaño del lienzo");
                ui.label("La imagen no se escala: se agrega o se recorta espacio.");
                medidas(ui, |ui| lado(ui, w, "Ancho"), |ui| lado(ui, h, "Alto"));
                ui.label("Dónde queda la imagen:");
                egui::Grid::new("ancla").spacing([3.0, 3.0]).show(ui, |ui| {
                    for y in -1..=1 {
                        for x in -1..=1 {
                            let t = if *ancla == (x, y) { "×" } else { " " };
                            if ui
                                .add_sized([26.0, 26.0], egui::Button::selectable(*ancla == (x, y), t))
                                .accessible_name(format!("Ancla {x}, {y}"))
                                .clicked()
                            {
                                *ancla = (x, y);
                            }
                        }
                        ui.end_row();
                    }
                });
                botones(ui, "Aplicar")
            }
            Dialogo::Suavizar { radio } => {
                ui.heading("Difuminar borde de la selección");
                ui.horizontal(|ui| {
                    let l = ui.label("Radio");
                    // Mas alla de esto ya no se nota y solo tarda mas.
                    numero::px(ui, radio, 1.0..=1000.0).labelled_by(l.id);
                });
                botones(ui, "Aplicar")
            }
            Dialogo::Ajuste { ajuste, pendiente, .. } => {
                ui.heading(ajuste.nombre());
                let antes = *ajuste;
                let libre = !self.aceptando;
                let graficas = &mut self.graficas;
                ui.add_enabled_ui(libre, |ui| {
                    if !graficas.controles(ui, ajuste) {
                        ajustes::controles(ui, ajuste);
                    }
                });
                let fin = ui.horizontal(|ui| {
                    let fin = botones(ui, "Aplicar");
                    ui.add_enabled_ui(libre, |ui| ajustes::restablecer(ui, ajuste));
                    if self.calculo.is_some() {
                        ui.spinner();
                    }
                    fin
                });
                *pendiente |= antes != *ajuste;
                fin.inner
            }
            Dialogo::Soltar(v) => {
                let varias = v.len() > 1;
                ui.heading(if varias { "Soltaste varias imágenes" } else { "Soltaste una imagen" });
                for t in v.iter().take(8) {
                    ui.add(egui::Label::new(format!("{} · {} × {} px", t.nombre, t.doc.w, t.doc.h)).truncate());
                }
                let mut fin = Fin::Seguir;
                ui.horizontal(|ui| {
                    let capa = egui::Button::new(RichText::new("Agregar como capa").color(Color32::WHITE)).fill(ACENTO);
                    if ui.add(capa).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        fin = Fin::Aceptar;
                    }
                    if ui.button("Abrir aparte").clicked() {
                        self.abrir_traidas(std::mem::take(v));
                        fin = Fin::Cancelar;
                    }
                    if ui.button("Cancelar").clicked() {
                        fin = Fin::Cancelar;
                    }
                });
                fin
            }
            Dialogo::Agrandar { v, fondo_opaco } => {
                let [r, g, b, a] = self.secundario.px();
                let relleno = Color32::from_rgba_unmultiplied(r, g, b, a);
                let d = &self.p().doc;
                let ([w0, h0], [w, h]) = ([d.w, d.h], medida_con(d, v));
                let (que, boton) = match (w > w0, h > h0) {
                    (true, true) => ("grande", "Agrandar lienzo"),
                    (true, false) => ("ancha", "Agrandar ancho"),
                    _ => ("alta", "Agrandar alto"),
                };
                ui.heading(format!("La imagen es más {que} que el lienzo"));
                egui::Grid::new("agrandar").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                    let mut fila = |a: &str, b: String| {
                        ui.label(RichText::new(a).weak());
                        ui.label(b);
                        ui.end_row();
                    };
                    for t in v.iter().take(6) {
                        fila("Imagen", format!("{} × {} px", t.doc.w, t.doc.h));
                    }
                    fila("Lienzo", format!("{w0} × {h0} px"));
                    fila("Lienzo agrandado", format!("{w} × {h} px"));
                });
                if *fondo_opaco {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("El espacio nuevo lleva el color secundario").weak());
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        let borde = Stroke::new(1.0, Color32::from_gray(120));
                        ui.painter().rect(r, 0.0, relleno, borde, egui::StrokeKind::Inside);
                    });
                }
                let mut fin = Fin::Seguir;
                ui.horizontal(|ui| {
                    let b = egui::Button::new(RichText::new(boton).color(Color32::WHITE)).fill(ACENTO);
                    if ui.add(b).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        fin = Fin::Aceptar;
                    }
                    let igual =
                        ui.button("Dejarlo igual").on_hover_text("Lo que sobresale se recorta al soltar la imagen");
                    if igual.clicked() {
                        self.pegar_traidas(std::mem::take(v));
                        fin = Fin::Cancelar;
                    }
                    if ui.button("Cancelar").clicked() {
                        fin = Fin::Cancelar;
                    }
                });
                fin
            }
            Dialogo::Jpg(j) => {
                j.mostrar(ui);
                botones(ui, "Guardar")
            }
            Dialogo::Cerrar(id) => {
                let id = *id;
                let nombre = self.pestanas.iter().find(|p| p.id == id).map(|p| p.nombre.clone()).unwrap_or_default();
                ui.heading("Hay cambios sin guardar");
                ui.label(format!("¿Guardar los cambios de «{nombre}» antes de cerrar?"));
                let mut fin = Fin::Seguir;
                ui.horizontal(|ui| {
                    if ui.button("Guardar").clicked() {
                        self.actual = self.pestanas.iter().position(|p| p.id == id).unwrap_or(self.actual);
                        self.cerrar_al_guardar = Some(id);
                        self.guardar(ui.ctx(), false);
                        fin = Fin::Cancelar;
                    }
                    if ui.button("No guardar").clicked() {
                        fin = Fin::Aceptar;
                    }
                    if ui.button("Cancelar").clicked() {
                        fin = Fin::Cancelar;
                    }
                });
                fin
            }
            Dialogo::Salir => {
                ui.heading("Hay cambios sin guardar");
                for p in self.pestanas.iter().filter(|p| p.hist.modificado()) {
                    ui.label(format!("• {}", p.nombre));
                }
                botones(ui, "Salir sin guardar")
            }
            Dialogo::Reemplazar(e) => {
                let nombre = nombre_de(&e.ruta);
                ui.heading("Ya hay un archivo con ese nombre");
                ui.label(format!("¿Reemplazar «{}»? Lo que tenía se pierde.", corto(&nombre)));
                let mut fin = Fin::Seguir;
                ui.horizontal(|ui| {
                    if ui.button("Reemplazar").clicked() {
                        fin = Fin::Aceptar;
                    }
                    if ui.button("Elegir otro nombre").clicked() {
                        self.actual = self.pestanas.iter().position(|p| p.id == e.id).unwrap_or(self.actual);
                        self.guardar(ui.ctx(), true);
                        fin = Fin::Cancelar;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.cerrar_al_guardar = None;
                        fin = Fin::Cancelar;
                    }
                });
                fin
            }
            Dialogo::Error { accion, fallos } => {
                ui.heading(titulo_fallo(accion, fallos));
                if let [f] = &fallos[..] {
                    ui.label(&f.motivo);
                } else {
                    egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
                        for f in fallos.iter() {
                            ui.label(RichText::new(corto(&f.que)).strong());
                            ui.label(RichText::new(&f.motivo).weak());
                        }
                    });
                }
                let b = egui::Button::new(RichText::new("Entendido").color(Color32::WHITE)).fill(ACENTO);
                if ui.add(b).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) { Fin::Cancelar } else { Fin::Seguir }
            }
            Dialogo::Recuperar(v) => recuperar::cuerpo(ui, v, self.texturas.cuadros.id()),
            Dialogo::Atajos => {
                ui.heading("Atajos de teclado");
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    egui::Grid::new("atajos").num_columns(2).striped(true).spacing([24.0, 4.0]).show(ui, |ui| {
                        let mut fila = |a: &str, b: &str| {
                            ui.label(RichText::new(a).monospace());
                            ui.label(b);
                            ui.end_row();
                        };
                        for h in Herramienta::TODAS {
                            fila(h.tecla(), h.nombre());
                        }
                        for (a, b) in [
                            ("[  ]", "Tamaño del pincel"),
                            ("Flechas o rueda en un número", "Cambiar 1 px; con Ctrl, 10"),
                            ("X", "Intercambiar colores"),
                            ("Ctrl+rueda", "Zoom"),
                            ("Rueda / Mayús+rueda", "Desplazar"),
                            ("Espacio o botón central", "Arrastrar la vista"),
                            ("Ctrl / Alt al seleccionar", "Sumar / restar"),
                            ("Mayús al arrastrar", "Proporción o ángulo fijo"),
                            ("Esc", "Cancelar o deseleccionar"),
                            ("Enter", "Fijar la figura o línea"),
                            ("Ctrl+clic (tampón)", "Elegir de dónde copiar"),
                            ("Ctrl+Z / Ctrl+Y", "Deshacer / rehacer"),
                            ("Ctrl+C / X / V", "Copiar, cortar, pegar en capa nueva"),
                            ("Ctrl+B / I / U", "Negrita, cursiva o subrayado al escribir"),
                            ("F11", "Pantalla completa"),
                            ("Ctrl+Mayús+N", "Capa nueva"),
                            ("Ctrl+M", "Fusionar hacia abajo"),
                            ("Ctrl+Mayús+M", "Curvas"),
                            ("Ctrl+L", "Niveles"),
                            ("Ctrl+Mayús+X", "Recortar a la selección"),
                        ] {
                            fila(a, b);
                        }
                    });
                });
                if ui.button("Cerrar").clicked() { Fin::Cancelar } else { Fin::Seguir }
            }
        }
    }

    fn aceptar(&mut self, ctx: &egui::Context, d: Dialogo) {
        match d {
            Dialogo::Nuevo(n) => {
                let doc = n.crear(ctx, self.secundario.px());
                self.agregar("Sin título".into(), None, doc);
            }
            Dialogo::Redimensionar { w, h, suave, .. } => {
                self.p().editar("Cambiar tamaño", |d| (w, h) != (d.w, d.h) && hecho(d.redimensionar(w, h, suave)))
            }
            Dialogo::Lienzo { w, h, ancla } => self.p().editar("Tamaño del lienzo", |d| {
                let lugar = |a: i32, nuevo: usize, viejo: usize| (nuevo as i32 - viejo as i32) * (a + 1) / 2;
                (w, h) != (d.w, d.h) && hecho(d.cambiar_lienzo(w, h, lugar(ancla.0, w, d.w), lugar(ancla.1, h, d.h)))
            }),
            Dialogo::Suavizar { radio } => self.p().editar("Difuminar borde", |d| {
                let Some(s) = &d.seleccion else { return false };
                d.seleccion = Some(s.suavizar(radio / 2.0).into());
                true
            }),
            Dialogo::Ajuste { ajuste, .. } => {
                self.aceptando = false;
                self.p().registrar(ajuste.nombre());
            }
            Dialogo::Soltar(v) => self.pegar_traidas(v),
            Dialogo::Agrandar { v, .. } => {
                let relleno = self.secundario.px();
                let p = self.p();
                let [w, h] = medida_con(&p.doc, &v);
                p.agrandar(w, h, relleno);
                self.pegar_traidas(v);
            }
            Dialogo::Jpg(j) => {
                self.calidad = j.calidad;
                self.en_hilo(ctx, move || {
                    let Jpg { id, paso, doc, ruta, calidad, .. } = *j;
                    let r = archivo::guardar_con(&doc, &ruta, calidad);
                    Mensaje::Guardada { id, paso, ruta, calidad: Some(calidad), r }
                });
            }
            Dialogo::Reemplazar(e) => self.en_hilo(ctx, move || e.escribir()),
            Dialogo::Cerrar(id) => self.cerrar(id),
            Dialogo::Salir => {
                self.salir = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Dialogo::Recuperar(v) => self.recuperar_marcadas(ctx, v),
            Dialogo::Error { .. } | Dialogo::Atajos => {}
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, entrada: &mut egui::RawInput) {
        let escribiendo = ctx.text_edit_focused() || self.p().texto.is_some();
        self.teclas_portapapeles(&mut entrada.events, escribiendo);
    }

    fn on_exit(&mut self) {
        self.terminar_memoria();
        #[cfg(target_os = "linux")]
        {
            drop(self.escucha.take());
            drop(self.ventana.take());
        }
    }

    fn output_hook(&mut self, _: &egui::Context, salida: &mut egui::FullOutput) {
        for c in &salida.platform_output.commands {
            if !cfg!(test)
                && let egui::OutputCommand::CopyText(t) = c
                && let Some(c) = self.clip()
            {
                _ = c.set_text(t.clone());
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.recibir();
        self.atender_memoria();
        if ctx.input(|i| i.viewport().close_requested()) && !self.salir && {
            self.pestanas.iter_mut().for_each(Pestana::terminar_texto);
            self.pestanas.iter_mut().for_each(Pestana::fijar_figura);
            self.pestanas.iter().any(|p| p.hist.modificado())
        } {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Un ajuste a medias se descarta antes de preguntar.
            self.olvidar_calculo();
            if let Some(Dialogo::Ajuste { base, .. }) = self.dialogo.take() {
                self.p().doc.capa_mut().bloques = base.bloques;
            }
            self.dialogo = Some(Dialogo::Salir);
        }
        self.vigilar_texto(&ctx);
        // Una figura sin fijar no se queda atras en otra pestana.
        for (i, p) in self.pestanas.iter_mut().enumerate() {
            if i != self.actual {
                p.fijar_figura();
            }
        }
        self.teclado(&ctx);
        let soltados: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        if !soltados.is_empty() {
            let v = soltados.into_iter().map(Origen::Archivo).collect();
            self.en_hilo(&ctx, || Mensaje::Soltado(traer::leer_todas(v)));
        }

        let libre = self.dialogo.is_none();
        let marco = egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(8, 5));
        Panel::top("menu").frame(marco).show(ui, |ui| ui.add_enabled_ui(libre, |ui| self.menus(ui)));
        Panel::top("opciones").frame(marco).show(ui, |ui| ui.add_enabled_ui(libre, |ui| self.opciones(ui)));
        Panel::bottom("estado").frame(marco).show(ui, |ui| self.barra_estado(ui));
        Panel::left("herramientas").frame(marco).exact_size(83.0).resizable(false).show(ui, |ui| {
            ui.add_enabled_ui(libre, |ui| self.caja_herramientas(ui));
        });
        let guardados = self.memoria.ajustes.clone();
        let (mut alto_color, mut alto_capas) = (0.0, 0.0);
        let columna = Panel::right("paneles").frame(marco).default_size(guardados.ancho_paneles.unwrap_or(300.0));
        let columna = columna.size_range(250.0..=600.0).resizable(true).show(ui, |ui| {
            if !libre {
                ui.disable();
            }
            let vacio = egui::Frame::new();
            let interior = egui::Frame::new().inner_margin(egui::Margin { top: 6, ..Default::default() });
            // Cada panel deja sitio para los de abajo, por mucho que se estire.
            let alto = ui.available_height();
            // Con «Más» necesita mas sitio. Cada modo recuerda el alto que se le dio.
            let (id, inicial) = if self.color.mas {
                ("p-color-mas", (alto - 245.0).min(560.0))
            } else {
                ("p-color", (alto * 0.49).min(360.0))
            };
            let elegido = if self.color.mas { guardados.alto_color_mas } else { guardados.alto_color };
            let color = Panel::top(id).frame(vacio).default_size(elegido.unwrap_or(inicial)).resizable(true);
            let r = color.size_range(80.0..=(alto - 245.0).max(80.0)).show(ui, |ui| self.panel_color(ui));
            alto_color = r.response.rect.height();
            let alto = ui.available_height();
            let inicial = guardados.alto_capas.unwrap_or(alto * 0.6);
            let capas = Panel::top("p-capas").frame(interior).default_size(inicial).resizable(true);
            let r = capas.size_range(150.0..=(alto - 80.0).max(150.0)).show(ui, |ui| self.panel_capas(ui));
            alto_capas = r.response.rect.height();
            egui::CentralPanel::default().frame(interior).show(ui, |ui| self.panel_historial(ui));
        });
        self.medir_paneles(&ctx, columna.response.rect.width(), alto_color, alto_capas);
        Panel::top("pestanas").frame(marco).show(ui, |ui| ui.add_enabled_ui(libre, |ui| self.barra_pestanas(ui)));

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let ent = Entorno {
                herramienta: self.herramienta,
                op: &self.op,
                primario: self.primario.px(),
                secundario: self.secundario.px(),
                texturas: &self.texturas,
                activo: self.dialogo.is_none(),
            };
            let p = &mut self.pestanas[self.actual];
            let paso = p.hist.id();
            let s = p.ui(ui, &ent);
            let usado = (s.usado || p.hist.id() != paso) && self.herramienta.usa_color();
            if usado {
                self.color.usar(self.primario.px());
            }
            if let Some((c, sec)) = s.color {
                if sec { self.secundario.poner(c) } else { self.primario.poner(c) }
            }
            if let Some(a) = s.aviso {
                self.avisar(a);
            }
            if self.encima || ui.input(|i| !i.raw.hovered_files.is_empty()) {
                let r = ui.max_rect();
                ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(150));
                let borde = Stroke::new(3.0, ACENTO);
                ui.painter().rect_stroke(r.shrink(10.0), 6.0, borde, egui::StrokeKind::Inside);
                let (texto, fuente) = ("Suelta la imagen aquí", egui::FontId::proportional(24.0));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, texto, fuente, Color32::WHITE);
            }
        });
        self.dialogos(&ctx);
        self.recordar_cambios(&ctx);
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Fin {
    Seguir,
    Cancelar,
    Aceptar,
}

fn botones(ui: &mut Ui, aceptar: &str) -> Fin {
    let mut fin = Fin::Seguir;
    ui.horizontal(|ui| {
        let b = egui::Button::new(RichText::new(aceptar).color(Color32::WHITE)).fill(ACENTO);
        if ui.add(b).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
            fin = Fin::Aceptar;
        }
        if ui.button("Cancelar").clicked() {
            fin = Fin::Cancelar;
        }
    });
    fin
}

fn medidas(ui: &mut Ui, a: impl FnOnce(&mut Ui) -> bool, b: impl FnOnce(&mut Ui) -> bool) -> (bool, bool) {
    ui.horizontal(|ui| {
        ui.label("Ancho");
        let a = a(ui);
        ui.add_space(8.0);
        ui.label("Alto");
        (a, b(ui))
    })
    .inner
}

fn titulo(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).strong().size(13.0));
}

fn hecho(_: ()) -> bool {
    true
}

fn borrar(d: &mut Documento) -> bool {
    let sel = d.seleccion.clone();
    nucleo::figuras::borrar(d.capa_mut(), sel.as_deref());
    true
}

fn voltear_capa(d: &mut Documento, horizontal: bool) -> bool {
    let mut solo = Documento::de_capas(d.w, d.h, vec![d.capa().clone()]);
    solo.voltear(horizontal);
    *d.capa_mut() = solo.capas.remove(0);
    true
}

/// Tamano que necesita el lienzo para que entre todo.
fn medida_con(d: &Documento, v: &[Traida]) -> [usize; 2] {
    v.iter().fold([d.w, d.h], |[w, h], t| [w.max(t.doc.w), h.max(t.doc.h)])
}

/// Pestana de una imagen: vista previa, nombre y boton de cerrar. Devuelve si se eligio y si se cerro.
fn pestana(ui: &mut Ui, p: &mut Pestana, activa: bool, cuadros: egui::TextureId) -> (Rect, bool, bool) {
    const ALTO: f32 = 44.0;
    const MARGEN: f32 = 5.0;
    let tex = p.miniatura(ui.ctx());
    let (id, tam) = (tex.id(), tex.resolution_vec2() / 2.0);
    let color = if activa { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let punto = if p.hist.modificado() { " •" } else { "" };
    let mut texto = egui::text::LayoutJob::simple_singleline(p.nombre.clone(), egui::FontId::proportional(13.0), color);
    texto.wrap = egui::text::TextWrapping::truncate_at_width(150.0);
    let nombre = ui.fonts_mut(|f| f.layout_job(texto));
    let marca = ui.painter().layout_no_wrap(punto.into(), egui::FontId::proportional(13.0), color);
    // Las verticales no dejan la pestana demasiado angosta.
    let hueco = tam.x.max(28.0);
    let ancho = MARGEN + hueco + 8.0 + nombre.size().x + marca.size().x + 6.0 + 18.0 + MARGEN;
    let (r, resp) = ui.allocate_exact_size(vec2(ancho, ALTO), Sense::click());
    let titulo = format!("{}{punto}", p.nombre);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activa, &titulo));
    let pinta = ui.painter().clone();
    if activa || resp.hovered() {
        pinta.rect_filled(r, 4.0, Color32::from_gray(if activa { 62 } else { 50 }));
    }
    if activa {
        pinta.rect_filled(Rect::from_min_max(r.left_bottom() - vec2(0.0, 2.0), r.right_bottom()), 0.0, ACENTO);
    }
    let medio = r.center().y - if activa { 1.0 } else { 0.0 };
    let m = Rect::from_center_size(egui::pos2(r.left() + MARGEN + hueco / 2.0, medio), tam);
    let mut fondo = egui::Mesh::with_texture(cuadros);
    fondo.add_rect_with_uv(m, Rect::from_min_size(egui::Pos2::ZERO, m.size() / 10.0), Color32::WHITE);
    pinta.add(egui::Shape::mesh(fondo));
    pinta.image(id, m, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    pinta.rect_stroke(m, 0.0, Stroke::new(1.0, Color32::from_gray(95)), egui::StrokeKind::Outside);
    let x = r.left() + MARGEN + hueco + 8.0;
    let y = medio - nombre.size().y / 2.0;
    let fin = x + nombre.size().x;
    pinta.galley(egui::pos2(x, y), nombre, color);
    pinta.galley(egui::pos2(fin, y), marca, color);

    let c = Rect::from_center_size(egui::pos2(r.right() - MARGEN - 9.0, medio), vec2(18.0, 18.0));
    let x = ui.interact(c, resp.id.with("cerrar"), Sense::click());
    x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Cerrar {}", p.nombre)));
    if x.hovered() {
        pinta.rect_filled(c, 3.0, Color32::from_gray(85));
    }
    let v = ui.style().interact(&x).fg_stroke;
    let q = c.shrink(5.5);
    pinta.line_segment([q.left_top(), q.right_bottom()], Stroke::new(1.3, v.color));
    pinta.line_segment([q.right_top(), q.left_bottom()], Stroke::new(1.3, v.color));
    let cierra = x.on_hover_text("Cerrar imagen").clicked() || resp.middle_clicked();
    let clic = resp.clicked();
    resp.on_hover_ui(|ui| {
        ui.label(p.ruta.as_ref().map_or(p.nombre.clone(), |r| r.display().to_string()));
        ui.label(RichText::new(format!("{} × {} px", p.doc.w, p.doc.h)).weak());
    });
    (r, clic && !cierra, cierra)
}

fn titulo_fallo(accion: &str, fallos: &[Fallo]) -> String {
    match fallos {
        [f] if f.que.is_empty() => format!("No se pudo {accion}"),
        [f] => format!("No se pudo {accion} «{}»", corto(&f.que)),
        v => format!("No se pudieron {accion} {} archivos", v.len()),
    }
}

/// Recorta por el medio los nombres larguisimos, para que se siga viendo la extension.
pub(crate) fn corto(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= 44 {
        return s.into();
    }
    let junta = |v: &[char]| v.iter().collect::<String>();
    format!("{}…{}", junta(&c[..28]), junta(&c[c.len() - 14..]))
}

fn nombre_de(r: &Path) -> String {
    r.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn atajo_texto(m: Modifiers, k: Key) -> String {
    let mut s = String::new();
    for (si, t) in [(m.command || m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Mayús+")] {
        if si {
            s += t;
        }
    }
    s + match k {
        Key::Delete => "Supr",
        Key::Backspace => "Retroceso",
        Key::PageUp => "RePág",
        Key::PageDown => "AvPág",
        Key::Plus => "+",
        Key::Minus => "-",
        k => k.name(),
    }
}

fn estilo(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("Inter".into(), egui::FontData::from_static(include_bytes!("../assets/Inter.ttf")).into());
    f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "Inter".into());
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    // Ctrl + y Ctrl - son para la imagen, no para la interfaz.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(8.0, 4.0);
        s.spacing.slider_width = 110.0;
        // Lo que mide un boton: asi todo lo de una fila tiene el mismo alto y queda centrado.
        s.spacing.interact_size.y = 24.0;
        let v = &mut s.visuals;
        // Grises sin tinte: un fondo con color engana al elegir colores.
        let g = Color32::from_gray;
        v.panel_fill = g(43);
        v.window_fill = g(50);
        v.window_stroke = Stroke::new(1.0, g(78));
        v.extreme_bg_color = g(30);
        v.faint_bg_color = g(48);
        v.selection.bg_fill = ACENTO;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.window_corner_radius = 4.into();
        v.menu_corner_radius = 4.into();
        let w = &mut v.widgets;
        for (e, relleno, borde, texto) in [
            (&mut w.noninteractive, g(43), g(66), g(210)),
            (&mut w.inactive, g(62), g(62), g(222)),
            (&mut w.hovered, g(76), g(104), g(245)),
            (&mut w.active, g(90), g(125), g(255)),
            (&mut w.open, g(70), g(96), g(245)),
        ] {
            e.weak_bg_fill = relleno;
            e.bg_fill = relleno;
            e.bg_stroke = Stroke::new(1.0, borde);
            e.fg_stroke.color = texto;
            e.corner_radius = 3.into();
        }
        v.slider_trailing_fill = true;
        v.popup_shadow = egui::Shadow::NONE;
        v.window_shadow = egui::Shadow::NONE;
    });
}
