//! Dialogo «Imagen nueva», como el de Paint.NET.
use crate::app::Fin;
use crate::traer::{self, Origen};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, DragValue, Id, Key, Layout, Modifiers, Popup, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, vec2,
};
use nucleo::documento::MAX_LADO;
use nucleo::{Documento, Px};
use std::sync::mpsc::{Receiver, channel};

// Columnas: sangria, etiqueta, campo y unidad.
const SANGRIA: f32 = 12.0;
const ETIQUETA: f32 = 116.0;
const CAMPO: f32 = 112.0;
const UNIDAD: f32 = 164.0;
const ALTO: f32 = 24.0;
const HUECO: f32 = 8.0;
const ANCHO: f32 = SANGRIA + ETIQUETA + CAMPO + UNIDAD + 2.0 * HUECO;

/// A partir de aqui (por capa) se avisa de que la imagen pesa mucho.
const PESADA: usize = 256 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fondo {
    Blanco,
    Transparente,
    Secundario,
}

impl Fondo {
    const TODOS: [Fondo; 3] = [Fondo::Blanco, Fondo::Transparente, Fondo::Secundario];

    fn nombre(self) -> &'static str {
        match self {
            Fondo::Blanco => "Blanco",
            Fondo::Transparente => "Transparente",
            Fondo::Secundario => "Color secundario",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unidad {
    Pulgadas,
    Cm,
    Mm,
}

impl Unidad {
    const TODAS: [Unidad; 3] = [Unidad::Pulgadas, Unidad::Cm, Unidad::Mm];

    fn nombre(self) -> &'static str {
        match self {
            Unidad::Pulgadas => "pulgadas",
            Unidad::Cm => "centímetros",
            Unidad::Mm => "milímetros",
        }
    }

    fn por_pulgada(self) -> f64 {
        match self {
            Unidad::Pulgadas => 1.0,
            Unidad::Cm => 2.54,
            Unidad::Mm => 25.4,
        }
    }
}

/// Lo que se elige en el dialogo; se recuerda mientras la app siga abierta.
/// En los pares, 0 es el ancho y 1 el alto.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Medidas {
    pub px: [usize; 2],
    /// Tamano de impresion. Se guarda aparte para que cambiar la resolucion no acumule redondeos.
    pub pulgadas: [f64; 2],
    /// Pixeles por pulgada.
    pub ppp: f64,
    pub por_cm: bool,
    pub unidad: Unidad,
    /// Ancho entre alto, si la proporcion esta fija.
    pub proporcion: Option<f64>,
    pub fondo: Fondo,
}

impl Default for Medidas {
    fn default() -> Self {
        let mut m = Self {
            px: [1280, 720],
            pulgadas: [0.0; 2],
            ppp: 96.0,
            por_cm: false,
            unidad: Unidad::Cm,
            proporcion: None,
            fondo: Fondo::Blanco,
        };
        m.tamano([1280, 720]);
        m
    }
}

impl Medidas {
    /// Las primeras de la sesion: el lienzo de las preferencias.
    fn iniciales(px: [usize; 2], transparente: bool) -> Self {
        let mut m = Self { fondo: if transparente { Fondo::Transparente } else { Fondo::Blanco }, ..Self::default() };
        m.tamano(px);
        m
    }

    fn a_px(&self, pulgadas: f64) -> usize {
        ((pulgadas * self.ppp).round() as usize).clamp(1, MAX_LADO)
    }

    /// El otro lado que corresponde a `v` en el lado `i`.
    fn pareja(i: usize, v: f64, r: f64) -> f64 {
        if i == 0 { v / r } else { v * r }
    }

    fn poner_px(&mut self, i: usize, v: usize) {
        self.px[i] = v.clamp(1, MAX_LADO);
        self.pulgadas[i] = self.px[i] as f64 / self.ppp;
        if let Some(r) = self.proporcion {
            let j = 1 - i;
            self.px[j] = (Self::pareja(i, self.px[i] as f64, r).round() as usize).clamp(1, MAX_LADO);
            self.pulgadas[j] = self.px[j] as f64 / self.ppp;
        }
    }

    fn poner_impreso(&mut self, i: usize, pulgadas: f64) {
        self.pulgadas[i] = pulgadas;
        self.px[i] = self.a_px(pulgadas);
        if let Some(r) = self.proporcion {
            let j = 1 - i;
            self.pulgadas[j] = Self::pareja(i, pulgadas, r);
            self.px[j] = self.a_px(self.pulgadas[j]);
        }
    }

    /// Se mantiene el tamano de impresion y cambian los pixeles.
    fn poner_ppp(&mut self, ppp: f64) {
        self.ppp = ppp;
        self.px = self.pulgadas.map(|p| self.a_px(p));
    }

    /// Un tamano completo en pixeles; la proporcion fija pasa a ser la suya.
    fn tamano(&mut self, px: [usize; 2]) {
        self.px = px.map(|v| v.clamp(1, MAX_LADO));
        self.pulgadas = self.px.map(|v| v as f64 / self.ppp);
        self.fijar(self.proporcion.is_some());
    }

    fn papel(&mut self, mm: [f64; 2]) {
        self.pulgadas = mm.map(|v| v / 25.4);
        self.px = self.pulgadas.map(|p| self.a_px(p));
        self.fijar(self.proporcion.is_some());
    }

    fn fijar(&mut self, si: bool) {
        self.proporcion = si.then(|| self.px[0] as f64 / self.px[1] as f64);
    }

    fn girar(&mut self) {
        self.px.swap(0, 1);
        self.pulgadas.swap(0, 1);
        self.proporcion = self.proporcion.map(|r| 1.0 / r);
    }

    /// Bytes que ocupa cada capa.
    fn bytes(&self) -> usize {
        self.px[0] * self.px[1] * 4
    }

    /// El tamano de impresion pide mas pixeles de los que se admiten.
    fn recortada(&self) -> bool {
        self.pulgadas.iter().any(|p| p * self.ppp >= MAX_LADO as f64 + 0.5)
    }
}

#[derive(Clone, Copy)]
enum Tamano {
    Pixeles([usize; 2]),
    Papel([f64; 2]),
    /// Tamano y resolucion de la imagen abierta.
    Actual,
}

pub struct Nueva {
    pub m: Medidas,
    actual: ([usize; 2], f64),
    portapapeles: Option<[usize; 2]>,
    /// Respuesta del hilo que mira el portapapeles del sistema.
    mirando: Option<Receiver<Option<[usize; 2]>>>,
    /// Ya se cambio algo a mano: lo que llegue tarde no debe pisarlo.
    tocado: bool,
    enfocar: bool,
    /// Cambiarlo hace que el campo del ancho vuelva a seleccionar su texto.
    vuelta: u32,
}

fn memoria() -> Id {
    Id::unique("imagen-nueva")
}

/// Al cambiar el lienzo de las preferencias manda ese, y no el ultimo que se uso.
pub fn olvidar(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Medidas>(memoria()));
}

impl Nueva {
    /// `copiado` es el tamano de lo ultimo que se copio dentro de la app.
    pub fn abrir(
        ctx: &egui::Context,
        doc: &Documento,
        copiado: Option<[usize; 2]>,
        inicial: [usize; 2],
        transparente: bool,
    ) -> Self {
        let m = ctx.data(|d| d.get_temp(memoria()));
        let mut m = m.unwrap_or_else(|| Medidas::iniciales(inicial, transparente));
        if let Some(px) = copiado {
            m.tamano(px);
        }
        // Leer el portapapeles puede tardar: va en otro hilo.
        let mirando = (!cfg!(test)).then(|| {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                _ = tx.send(mirar_portapapeles());
                ctx.request_repaint();
            });
            rx
        });
        let actual = ([doc.w, doc.h], doc.ppp as f64);
        Self { m, actual, portapapeles: copiado, mirando, tocado: false, enfocar: true, vuelta: 0 }
    }

    #[cfg(test)]
    pub fn simular_portapapeles(&mut self, px: [usize; 2]) {
        let (tx, rx) = channel();
        tx.send(Some(px)).unwrap();
        self.mirando = Some(rx);
    }

    /// La imagen elegida; los valores quedan para la proxima vez.
    pub fn crear(&self, ctx: &egui::Context, secundario: Px) -> Documento {
        let m = self.m;
        ctx.data_mut(|d| d.insert_temp(memoria(), m));
        let fondo = match m.fondo {
            Fondo::Blanco => Some([255; 4]),
            Fondo::Transparente => None,
            Fondo::Secundario => Some(secundario),
        };
        let mut doc = Documento::nuevo(m.px[0], m.px[1], fondo);
        doc.ppp = m.ppp as f32;
        doc
    }

    fn recibir(&mut self) {
        let Some(Ok(r)) = self.mirando.as_ref().map(|r| r.try_recv()) else { return };
        self.mirando = None;
        let Some(px) = r else { return };
        self.portapapeles = Some(px);
        if !self.tocado && self.m.px != px {
            self.m.tamano(px);
            self.enfocar = true;
            self.vuelta += 1;
        }
    }

    pub fn cuerpo(&mut self, ui: &mut Ui, secundario: Px) -> Fin {
        self.recibir();
        let habia_menu = Popup::is_any_open(ui.ctx());
        ui.set_width(ANCHO);
        ui.spacing_mut().item_spacing = vec2(HUECO, 7.0);
        ui.spacing_mut().interact_size.y = ALTO;

        ui.heading("Imagen nueva");
        ui.label(RichText::new(format!("Tamaño estimado: {}", memoria_texto(self.m.bytes()))).weak());
        ui.separator();

        let antes = self.m;
        self.predefinidos(ui);
        fila(ui, "", |ui| {
            let girar = celda(ui, CAMPO, |ui| ui.button("Ancho ↔ Alto"));
            if girar.on_hover_text("Intercambiar ancho y alto: de horizontal a vertical").clicked() {
                self.m.girar();
            }
            let mut fija = self.m.proporcion.is_some();
            if ui.checkbox(&mut fija, "Mantener proporción").changed() {
                self.m.fijar(fija);
            }
        });

        seccion(ui, "Tamaño en píxeles");
        for (i, nombre) in ["Ancho", "Alto"].into_iter().enumerate() {
            fila(ui, nombre, |ui| {
                self.pixeles(ui, i, &format!("{nombre} en píxeles"));
                unidad_fija(ui, "píxeles");
            });
        }
        fila(ui, "Resolución", |ui| self.resolucion(ui));

        seccion(ui, "Tamaño de impresión");
        for (i, nombre) in ["Ancho", "Alto"].into_iter().enumerate() {
            fila(ui, nombre, |ui| {
                self.impreso(ui, i, &format!("{nombre} impreso"));
                if i == 0 {
                    let u = &mut self.m.unidad;
                    lista(ui, "unidad", "Unidad de impresión", u.nombre(), UNIDAD, |ui| {
                        for v in Unidad::TODAS {
                            ui.selectable_value(u, v, v.nombre());
                        }
                    });
                } else {
                    unidad_fija(ui, self.m.unidad.nombre());
                }
            });
        }

        ui.add_space(4.0);
        fila(ui, "Fondo", |ui| {
            let f = &mut self.m.fondo;
            lista(ui, "fondo", "Color de fondo", f.nombre(), CAMPO + HUECO + UNIDAD - ALTO, |ui| {
                for v in Fondo::TODOS {
                    ui.selectable_value(f, v, v.nombre());
                }
            });
            muestra(ui, *f, secundario);
        });
        self.tocado |= (self.m.px, self.m.ppp) != (antes.px, antes.ppp);

        // Siempre ocupa su sitio, para que la ventana no cambie de tamano.
        let aviso = if self.m.recortada() {
            format!("Se limitó a {MAX_LADO} píxeles por lado.")
        } else if self.m.bytes() > PESADA {
            "Imagen muy grande: puede ir lenta o agotar la memoria.".into()
        } else {
            String::new()
        };
        ui.allocate_ui_with_layout(vec2(ANCHO, 18.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(vec2(ANCHO, 18.0));
            ui.colored_label(ui.visuals().warn_fg_color, aviso);
        });
        ui.separator();
        let fin = botones(ui);

        // Con un menu abierto, Esc y Enter son del menu.
        if habia_menu {
            ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Escape);
            });
            return Fin::Seguir;
        }
        fin
    }

    fn predefinidos(&mut self, ui: &mut Ui) {
        use Tamano::*;
        let lista_fija = [
            ("HD", "1280 × 720", Pixeles([1280, 720])),
            ("Full HD", "1920 × 1080", Pixeles([1920, 1080])),
            ("4K", "3840 × 2160", Pixeles([3840, 2160])),
            ("Cuadrado para redes", "1080 × 1080", Pixeles([1080, 1080])),
            ("A4", "210 × 297 mm", Papel([210.0, 297.0])),
            ("Carta", "216 × 279 mm", Papel([215.9, 279.4])),
        ];
        let medida = |m: &Medidas, t| match t {
            Pixeles(px) => px,
            Papel(mm) => mm.map(|v: f64| m.a_px(v / 25.4)),
            Actual => self.actual.0,
        };
        let porta = self.portapapeles;
        let elegido = lista_fija.iter().find(|p| medida(&self.m, p.2) == self.m.px).map_or("Personalizado", |p| p.0);
        let mut nuevo = None;
        fila(ui, "Predefinido", |ui| {
            lista(ui, "predefinido", "Tamaño predefinido", elegido, CAMPO + HUECO + UNIDAD, |ui| {
                for (nombre, detalle, t) in lista_fija {
                    let marcado = nombre == elegido;
                    if ui.add(Button::selectable(marcado, nombre).right_text(detalle)).clicked() {
                        nuevo = Some(t);
                    }
                }
                ui.separator();
                let detalle = porta.map_or("sin imagen".into(), |[w, h]| format!("{w} × {h}"));
                let b = Button::selectable(false, "Tamaño del portapapeles").right_text(detalle);
                if ui.add_enabled(porta.is_some(), b).clicked() {
                    nuevo = porta.map(Pixeles);
                }
                let [w, h] = self.actual.0;
                let b = Button::selectable(false, "Igual que la imagen actual").right_text(format!("{w} × {h}"));
                if ui.add(b).clicked() {
                    nuevo = Some(Actual);
                }
            });
        });
        match nuevo {
            Some(Pixeles(px)) => self.m.tamano(px),
            Some(Papel(mm)) => self.m.papel(mm),
            Some(Actual) => {
                self.m.ppp = self.actual.1;
                self.m.tamano(self.actual.0);
            }
            None => {}
        }
    }

    fn pixeles(&mut self, ui: &mut Ui, i: usize, nombre: &str) {
        // Con la proporcion fija, ninguno de los dos lados puede pasar del tope.
        let r = self.m.proporcion.map_or(1.0, |r| if i == 0 { r } else { 1.0 / r });
        let tope = (MAX_LADO as f64 * r.min(1.0)).floor().max(1.0);
        let enfocar = i == 0 && self.enfocar && !ui.is_sizing_pass();
        let vuelta = self.vuelta;
        let m = &mut self.m;
        ui.push_id((i, vuelta), |ui| {
            celda(ui, CAMPO, |ui| {
                if enfocar {
                    let id = ui.next_auto_id();
                    ui.memory_mut(|m| m.request_focus(id));
                }
                let n = crate::numero::pasos(ui);
                if n != 0.0 {
                    m.poner_px(i, (m.px[i] as f64 + n).clamp(1.0, tope) as usize);
                }
                let campo = DragValue::from_get_set(|v: Option<f64>| {
                    if let Some(v) = v
                        && v.round() as usize != m.px[i]
                    {
                        m.poner_px(i, v.round() as usize);
                    }
                    m.px[i] as f64
                });
                ui.add(campo.range(1.0..=tope).max_decimals(0)).accessible_name(nombre);
            });
        });
        if enfocar {
            self.enfocar = false;
        }
    }

    fn resolucion(&mut self, ui: &mut Ui) {
        let m = &mut self.m;
        let k = if m.por_cm { 2.54 } else { 1.0 };
        let campo = decimal(move |v| {
            if let Some(v) = v
                && texto(v) != texto(m.ppp / k)
            {
                m.poner_ppp(v * k);
            }
            m.ppp / k
        })
        .range(1.0 / k..=10000.0 / k);
        celda(ui, CAMPO, |ui| ui.add(campo).accessible_name("Valor de resolución"));
        let por_cm = &mut self.m.por_cm;
        let nombre = |cm| if cm { "píxeles/cm" } else { "píxeles/pulgada" };
        lista(ui, "resolucion", "Unidad de resolución", nombre(*por_cm), UNIDAD, |ui| {
            for v in [false, true] {
                ui.selectable_value(por_cm, v, nombre(v));
            }
        });
    }

    fn impreso(&mut self, ui: &mut Ui, i: usize, nombre: &str) {
        let m = &mut self.m;
        let k = m.unidad.por_pulgada();
        let campo = decimal(move |v| {
            // Si se ve igual no se toca: los decimales que no se muestran valen pixeles.
            if let Some(v) = v
                && texto(v) != texto(m.pulgadas[i] * k)
            {
                m.poner_impreso(i, v / k);
            }
            m.pulgadas[i] * k
        })
        .range(0.0..=1e9)
        .speed(0.01 * k);
        celda(ui, CAMPO, |ui| ui.add(campo).accessible_name(nombre));
    }
}

fn texto(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Campo con decimales que admite coma o punto.
fn decimal<'a>(valor: impl 'a + FnMut(Option<f64>) -> f64) -> DragValue<'a> {
    DragValue::from_get_set(valor)
        .custom_formatter(|v, _| texto(v))
        .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
}

fn memoria_texto(bytes: usize) -> String {
    let b = bytes as f64;
    let (v, u) = if b >= (1u64 << 30) as f64 {
        (b / (1u64 << 30) as f64, "GB")
    } else if b >= (1 << 20) as f64 {
        (b / (1 << 20) as f64, "MB")
    } else {
        (b / 1024.0, "KB")
    };
    format!("{} {u}", format!("{v:.1}").replace('.', ","))
}

fn celda<R>(ui: &mut Ui, ancho: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(vec2(ancho, ALTO), Layout::centered_and_justified(egui::Direction::LeftToRight), f).inner
}

fn fila(ui: &mut Ui, etiqueta: &str, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(SANGRIA);
        let (r, _) = ui.allocate_exact_size(vec2(ETIQUETA, ALTO), Sense::hover());
        if !etiqueta.is_empty() {
            let izq = Layout::left_to_right(Align::Center);
            ui.new_child(egui::UiBuilder::new().max_rect(r).layout(izq)).label(etiqueta);
        }
        f(ui);
    });
}

fn seccion(ui: &mut Ui, titulo: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(titulo).strong());
}

fn unidad_fija(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).weak());
}

fn lista(ui: &mut Ui, id: &str, nombre: &str, elegido: &str, ancho: f32, f: impl FnOnce(&mut Ui)) {
    let c = ComboBox::from_id_salt(id).selected_text(elegido).width(ancho).height(320.0);
    let r: Response = c
        .show_ui(ui, |ui| {
            ui.set_min_width(ancho - 12.0);
            f(ui)
        })
        .response;
    r.accessible_name(nombre);
}

/// Cuadrito con el color del fondo; lo transparente se ve como damero.
fn muestra(ui: &mut Ui, fondo: Fondo, secundario: Px) {
    let (r, _) = ui.allocate_exact_size(vec2(ALTO - HUECO, ALTO), Sense::hover());
    let r = Rect::from_center_size(r.center(), vec2(ALTO - HUECO, ALTO - HUECO));
    let color = match fondo {
        Fondo::Blanco => [255; 4],
        Fondo::Transparente => [0; 4],
        Fondo::Secundario => secundario,
    };
    let p = ui.painter();
    if color[3] < 255 {
        p.rect_filled(r, 0.0, Color32::WHITE);
        let lado = r.width() / 4.0;
        for i in 0..16 {
            if (i % 4 + i / 4) % 2 == 1 {
                let esquina = r.min + vec2((i % 4) as f32, (i / 4) as f32) * lado;
                p.rect_filled(Rect::from_min_size(esquina, vec2(lado, lado)), 0.0, Color32::from_gray(190));
            }
        }
    }
    let [cr, cg, cb, ca] = color;
    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(cr, cg, cb, ca));
    p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(120)), StrokeKind::Outside);
}

fn botones(ui: &mut Ui) -> Fin {
    let mut fin = Fin::Seguir;
    ui.allocate_ui_with_layout(vec2(ANCHO, 28.0), Layout::right_to_left(Align::Center), |ui| {
        let tam = vec2(96.0, 28.0);
        let cancelar = ui.add(Button::new("Cancelar").min_size(tam));
        let crear = crate::suave::principal("Crear").min_size(tam);
        let crear = ui.add(crear);
        if cancelar.clicked() {
            fin = Fin::Cancelar;
        } else if crear.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
            fin = Fin::Aceptar;
        }
    });
    fin
}

/// Tamano de la imagen que haya en el portapapeles del sistema, sin descargar nada.
fn mirar_portapapeles() -> Option<[usize; 2]> {
    let mut c = arboard::Clipboard::new().ok()?;
    if let Ok(i) = c.get_image() {
        return Some([i.width, i.height]);
    }
    let mut v: Vec<Origen> = c.get().file_list().unwrap_or_default().into_iter().map(Origen::Archivo).collect();
    if v.is_empty() {
        v = c.get_text().map(|t| traer::en_texto(&t)).unwrap_or_default();
    }
    v.into_iter().find_map(|o| match o {
        Origen::Archivo(r) => nucleo::archivo::medidas(&r).map(|(w, h)| [w, h]),
        _ => None,
    })
}
