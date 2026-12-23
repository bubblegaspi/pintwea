//! Herramienta de texto: escribir sobre la imagen y sus opciones. El dibujo esta en `nucleo::texto`.
use crate::app::{ACENTO, App, Orden};
use crate::herramientas::{Accion, Herramienta, Opciones};
use crate::pestana::{Entorno, Pestana};
use eframe::egui::{
    self, Color32, ColorImage, CursorIcon, Event, ImeEvent, Key, Modifiers, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, vec2,
};
use nucleo::texto::{Alineacion, Dibujo, Estilo, Maquetado, Motor, TAM_MAX, TAM_MIN, palabra_en, restaurar, saltar};
use nucleo::{Area, Capa, Px};
use std::collections::HashMap;
use std::sync::{Mutex, Once, OnceLock};
use std::time::Instant;

const INTER: &[u8] = include_bytes!("../assets/Inter.ttf");
const MAX_PEGADO: usize = 10_000;
const TAMANOS: [f32; 20] = [
    8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 48.0, 64.0, 72.0, 96.0, 144.0, 200.0,
    288.0,
];

static MOTOR: OnceLock<Mutex<Motor>> = OnceLock::new();
static FAMILIAS: OnceLock<Vec<String>> = OnceLock::new();

/// Lee las fuentes del sistema en otro hilo, la primera vez que hacen falta.
pub fn cargar(ctx: &egui::Context) {
    static UNA: Once = Once::new();
    let ctx = ctx.clone();
    UNA.call_once(|| {
        std::thread::spawn(move || {
            // Las pruebas no dependen de lo que haya instalado.
            let m = if cfg!(test) { Motor::solo(&[INTER]) } else { Motor::del_sistema(&[INTER]) };
            _ = FAMILIAS.set(m.familias());
            _ = MOTOR.set(Mutex::new(m));
            ctx.request_repaint();
        });
    });
}

#[cfg(test)]
pub fn listo() -> bool {
    MOTOR.get().is_some()
}

#[derive(Clone, Copy, PartialEq)]
enum Cambio {
    Escribir,
    Borrar,
    Otro,
}

enum Arrastre {
    /// Elegir texto con el mouse.
    Elegir,
    Mover([f32; 2]),
}

/// Texto y posiciones del cursor, para deshacer.
type Foto = (String, usize, usize);

#[derive(PartialEq)]
struct Hecho {
    texto: String,
    estilo: Estilo,
    color: Px,
    ancla: [i32; 2],
}

/// El texto que se esta escribiendo en una imagen. Sus pixeles ya estan en la capa.
pub struct Edicion {
    capa: usize,
    /// La capa sin el texto.
    base: Capa,
    ancla: [i32; 2],
    texto: String,
    cursor: usize,
    /// El otro extremo de lo elegido.
    otro: usize,
    /// Lo que el metodo de entrada todavia esta componiendo.
    componiendo: String,
    estilo: Estilo,
    color: Px,
    columna: Option<f32>,
    deshacer: Vec<Foto>,
    rehacer: Vec<Foto>,
    ultimo: Cambio,
    maquetado: Option<Maquetado>,
    dibujo: Option<(Dibujo, Area)>,
    pintado: Area,
    hecho: Option<Hecho>,
    arrastre: Arrastre,
    clic: (Instant, Pos2, u32),
    parpadeo: Instant,
}

impl Edicion {
    fn nueva(capa: usize, base: Capa, ancla: [i32; 2], estilo: Estilo, color: Px, pos: Pos2) -> Self {
        Self {
            capa,
            base,
            ancla,
            texto: String::new(),
            cursor: 0,
            otro: 0,
            componiendo: String::new(),
            estilo,
            color,
            columna: None,
            deshacer: vec![],
            rehacer: vec![],
            ultimo: Cambio::Otro,
            maquetado: None,
            dibujo: None,
            pintado: Area::default(),
            hecho: None,
            arrastre: Arrastre::Elegir,
            clic: (Instant::now(), pos, 1),
            parpadeo: Instant::now(),
        }
    }

    fn elegido(&self) -> (usize, usize) {
        (self.cursor.min(self.otro), self.cursor.max(self.otro))
    }

    fn texto_elegido(&self) -> &str {
        let (a, b) = self.elegido();
        &self.texto[a..b]
    }

    /// Lo que se ve: el texto con lo que se esta componiendo donde va a quedar.
    fn visible(&self) -> String {
        let (a, b) = self.elegido();
        if self.componiendo.is_empty() {
            self.texto.clone()
        } else {
            format!("{}{}{}", &self.texto[..a], self.componiendo, &self.texto[b..])
        }
    }

    fn ir(&mut self, pos: usize, extender: bool) {
        self.cursor = pos;
        if !extender {
            self.otro = pos;
        }
        self.ultimo = Cambio::Otro;
    }

    /// Guarda como estaba antes de cambiar. Escribiendo, se deshace de a palabras.
    fn anotar(&mut self, c: Cambio, palabra_nueva: bool) {
        if c != self.ultimo || c == Cambio::Otro || palabra_nueva {
            self.deshacer.push((self.texto.clone(), self.cursor, self.otro));
            if self.deshacer.len() > 500 {
                self.deshacer.remove(0);
            }
        }
        self.rehacer.clear();
        self.ultimo = c;
    }

    fn reemplazar(&mut self, a: usize, b: usize, s: &str) {
        self.texto.replace_range(a..b, s);
        self.cursor = a + s.len();
        self.otro = self.cursor;
    }

    fn insertar(&mut self, s: &str, c: Cambio) {
        let s: String = s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        let (a, b) = self.elegido();
        if s.is_empty() && a == b {
            return;
        }
        let espacio = |c: char| c.is_whitespace();
        let palabra = s.starts_with(espacio) && !self.texto[..a].ends_with(espacio);
        self.anotar(if a != b { Cambio::Otro } else { c }, palabra);
        self.ultimo = c;
        self.reemplazar(a, b, &s);
    }

    fn borrar(&mut self, adelante: bool, palabra: bool) {
        let (mut a, mut b) = self.elegido();
        let habia = a != b;
        if !habia {
            let p = saltar(&self.texto, a, adelante, palabra);
            (a, b) = (a.min(p), b.max(p));
        }
        if a != b {
            self.anotar(if habia || palabra { Cambio::Otro } else { Cambio::Borrar }, false);
            self.reemplazar(a, b, "");
        }
    }

    fn volver(&mut self, rehacer: bool) -> bool {
        let (de, a) =
            if rehacer { (&mut self.rehacer, &mut self.deshacer) } else { (&mut self.deshacer, &mut self.rehacer) };
        let Some((t, c, o)) = de.pop() else { return false };
        a.push((std::mem::replace(&mut self.texto, t), self.cursor, self.otro));
        (self.cursor, self.otro, self.ultimo) = (c, o, Cambio::Otro);
        true
    }

    /// Una tecla de movimiento o de edicion.
    fn tecla(&mut self, k: Key, m: Modifiers) {
        let palabra = m.command || m.ctrl;
        match k {
            Key::Backspace => self.borrar(false, palabra),
            Key::Delete => self.borrar(true, palabra),
            Key::Enter => self.insertar("\n", Cambio::Otro),
            Key::Tab => self.insertar("    ", Cambio::Escribir),
            Key::ArrowLeft | Key::ArrowRight => {
                let adelante = k == Key::ArrowRight;
                let (a, b) = self.elegido();
                let p = if a != b && !m.shift && !palabra {
                    if adelante { b } else { a }
                } else {
                    saltar(&self.texto, self.cursor, adelante, palabra)
                };
                self.ir(p, m.shift);
                self.columna = None;
            }
            Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => {
                let Some(mq) = &self.maquetado else { return };
                let n = mq.linea_de(self.cursor);
                let l = &mq.lineas[n];
                let mut columna = None;
                let p = match k {
                    Key::Home if palabra => 0,
                    Key::End if palabra => self.texto.len(),
                    Key::Home => l.inicio,
                    Key::End => l.fin,
                    _ => {
                        let x = self.columna.unwrap_or_else(|| l.x_de(self.cursor));
                        columna = Some(x);
                        match k {
                            Key::ArrowUp if n == 0 => 0,
                            Key::ArrowUp => mq.lineas[n - 1].mas_cercano(x),
                            _ => mq.lineas.get(n + 1).map_or(self.texto.len(), |l| l.mas_cercano(x)),
                        }
                    }
                };
                self.columna = columna;
                self.ir(p.min(self.texto.len()), m.shift);
            }
            _ => {}
        }
    }

    /// Vuelve a dibujar el texto en la capa si algo cambio.
    fn renderizar(&mut self, doc: &mut nucleo::Documento) {
        let Some(motor) = MOTOR.get() else { return };
        let h = Hecho { texto: self.visible(), estilo: self.estilo.clone(), color: self.color, ancla: self.ancla };
        if self.hecho.as_ref() == Some(&h) {
            return;
        }
        let mut motor = motor.lock().unwrap();
        let antes = self.hecho.as_ref();
        if antes.is_none_or(|a| (&a.texto, &a.estilo) != (&h.texto, &h.estilo)) {
            self.maquetado = Some(motor.maquetar(&h.texto, &h.estilo));
            self.dibujo = None;
        }
        if antes.is_none_or(|a| a.color != h.color) {
            self.dibujo = None;
        }
        // Al mover no se redibuja mientras lo dibujado alcance para lo que se ve.
        let [ax, ay] = self.ancla;
        let (w, alto) = (doc.w as i32, doc.h as i32);
        let lienzo = Area::new(-ax, -ay, w - ax, alto - ay);
        if self.dibujo.as_ref().is_some_and(|(_, r)| r.cortar(lienzo) != lienzo) {
            self.dibujo = None;
        }
        let (dibujo, _) = self.dibujo.get_or_insert_with(|| {
            let recorte = Area::new(lienzo.x0 - w, lienzo.y0 - alto, lienzo.x1 + w, lienzo.y1 + alto);
            (motor.dibujar(self.maquetado.as_ref().unwrap(), &h.estilo, h.color, recorte), recorte)
        });
        let capa = &mut doc.capas[self.capa];
        restaurar(capa, &self.base, self.pintado);
        self.pintado = dibujo.estampar(capa, &self.base, self.ancla, doc.seleccion.as_deref());
        self.hecho = Some(h);
    }

    /// El cuadro del texto en la pantalla.
    fn marco(&self, p: &Pestana) -> Option<Rect> {
        let [x0, y0, x1, y1] = self.maquetado.as_ref()?.caja();
        let v = |x: f32, y: f32| p.vista.a_pantalla([x + self.ancla[0] as f32, y + self.ancla[1] as f32]);
        Some(Rect::from_min_max(v(x0, y0), v(x1, y1)).expand(5.0))
    }

    /// `true` si en `pos` se agarra el texto para moverlo: el borde del marco o su tirador.
    fn agarra(&self, p: &Pestana, pos: Pos2) -> bool {
        self.marco(p).is_some_and(|r| {
            tirador(r).expand(2.0).contains(pos) || (r.expand(4.0).contains(pos) && !r.shrink(3.0).contains(pos))
        })
    }

    fn dentro(&self, p: &Pestana, pos: Pos2) -> bool {
        self.marco(p).is_some_and(|r| r.shrink(3.0).contains(pos))
    }

    /// Posicion del texto bajo un punto de la imagen.
    fn tocar(&self, q: [f32; 2]) -> usize {
        let (x, y) = (q[0] - self.ancla[0] as f32, q[1] - self.ancla[1] as f32);
        self.maquetado.as_ref().map_or(0, |m| m.tocar(x, y)).min(self.texto.len())
    }
}

fn tirador(marco: Rect) -> Rect {
    Rect::from_center_size(marco.right_bottom() + vec2(9.0, 9.0), vec2(16.0, 16.0))
}

impl Pestana {
    /// Deja el texto como esta y lo anota en el historial, si llego a pintar algo.
    pub fn terminar_texto(&mut self) {
        if matches!(self.accion, Some(Accion::Texto)) {
            self.accion = None;
        }
        let Some(mut t) = self.texto.take() else { return };
        t.componiendo.clear();
        // Por si se escribio antes de que terminaran de cargar las fuentes.
        if !t.texto.is_empty() {
            MOTOR.wait();
        }
        t.renderizar(&mut self.doc);
        let bloques = &self.doc.capas[t.capa].bloques;
        if bloques.iter().zip(&t.base.bloques).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)) {
            return;
        }
        // Lo que se este cambiando a la vez en las capas va en su propio paso, despues.
        let mut d = self.hist.actual().clone();
        d.capas[t.capa].bloques = bloques.clone();
        d.activa = t.capa;
        self.hist.registrar("Texto", &d);
    }

    pub fn actualizar_texto(&mut self, estilo: &Estilo, color: Px) {
        if let Some(t) = &mut self.texto {
            (t.estilo, t.color) = (estilo.clone(), color);
            t.renderizar(&mut self.doc);
        }
    }

    pub fn clic_texto(&mut self, q: [f32; 2], pos: Pos2, mods: Modifiers, ent: &Entorno) {
        if let Some(mut t) = self.texto.take() {
            let mover = mods.command || mods.ctrl || t.agarra(self, pos);
            if mover || t.dentro(self, pos) {
                t.componiendo.clear();
                if mover {
                    t.arrastre = Arrastre::Mover([t.ancla[0] as f32 - q[0], t.ancla[1] as f32 - q[1]]);
                } else {
                    t.arrastre = Arrastre::Elegir;
                    let (cuando, donde, n) = t.clic;
                    let n = if cuando.elapsed().as_secs_f32() < 0.4 && donde.distance(pos) < 5.0 { n + 1 } else { 1 };
                    t.clic = (Instant::now(), pos, n);
                    let p = t.tocar(q);
                    t.ir(p, mods.shift);
                    // Doble clic: la palabra. Triple: la linea.
                    if n > 1
                        && let Some(m) = &t.maquetado
                    {
                        let l = &m.lineas[m.linea_de(p)];
                        let (a, b) = if n == 2 { palabra_en(&t.texto, p) } else { (l.inicio, l.fin) };
                        (t.otro, t.cursor) = (a.min(t.texto.len()), b.min(t.texto.len()));
                    }
                    t.columna = None;
                }
                t.parpadeo = Instant::now();
                self.texto = Some(t);
                self.accion = Some(Accion::Texto);
                return;
            }
            self.texto = Some(t);
            self.terminar_texto();
        }
        // Fuera de la imagen solo se termina el anterior.
        if q[0] < 0.0 || q[1] < 0.0 || q[0] >= self.doc.w as f32 || q[1] >= self.doc.h as f32 {
            return;
        }
        let capa = self.doc.activa;
        let ancla = [q[0].round() as i32, q[1].round() as i32];
        let base = self.doc.capa().clone();
        let mut t = Edicion::nueva(capa, base, ancla, ent.op.texto.clone(), ent.primario, pos);
        t.renderizar(&mut self.doc);
        self.texto = Some(Box::new(t));
    }

    pub fn arrastrar_texto(&mut self, q: [f32; 2]) {
        let Some(t) = &mut self.texto else { return };
        match t.arrastre {
            Arrastre::Mover(d) => t.ancla = [(q[0] + d[0]).round() as i32, (q[1] + d[1]).round() as i32],
            Arrastre::Elegir => {
                let p = t.tocar(q);
                if p != t.cursor {
                    t.ir(p, true);
                }
            }
        }
    }

    pub fn cursor_texto(&self, pos: Pos2, mods: Modifiers) -> CursorIcon {
        let Some(t) = &self.texto else { return CursorIcon::Text };
        let moviendo = matches!(self.accion, Some(Accion::Texto)) && matches!(t.arrastre, Arrastre::Mover(_));
        if moviendo || mods.command || mods.ctrl || t.agarra(self, pos) { CursorIcon::Move } else { CursorIcon::Text }
    }

    /// Marco, cursor y seleccion: van por encima, no en la imagen.
    pub fn adornos_texto(&mut self, ui: &egui::Ui, p: &egui::Painter, resp: &egui::Response, activo: bool) {
        let Some(t) = &self.texto else { return };
        // El lienzo se queda con el teclado, salvo que se este escribiendo en un campo.
        let foco = ui.memory(|m| m.focused());
        if activo && foco.is_none() {
            resp.request_focus();
        }
        if foco == Some(resp.id) {
            let filtro = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filtro));
        }
        let Some(m) = &t.maquetado else { return };
        let v = |x: f32, y: f32| self.vista.a_pantalla([x + t.ancla[0] as f32, y + t.ancla[1] as f32]);
        // Con algo componiendose, lo elegido es eso.
        let (a, b) = t.elegido();
        let (a, b, cursor) = if t.componiendo.is_empty() {
            (a, b, t.cursor)
        } else {
            (a, a + t.componiendo.len(), a + t.componiendo.len())
        };
        if a != b {
            for l in m.lineas.iter().filter(|l| l.fin >= a && l.inicio < b) {
                let x0 = l.x_de(a.max(l.inicio));
                // Un salto de linea elegido se ve como un hueco al final.
                let x1 = l.x_de(b.min(l.fin)) + if b > l.fin { l.alto * 0.25 } else { 0.0 };
                let r = Rect::from_two_pos(v(x0, l.arriba), v(x1, l.arriba + l.alto));
                p.rect_filled(r, 0.0, ACENTO.gamma_multiply(0.45));
            }
        }
        if let Some(r) = t.marco(self) {
            let q = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            p.add(Shape::line(q.to_vec(), Stroke::new(1.0, Color32::from_black_alpha(190))));
            p.extend(Shape::dashed_line(&q, Stroke::new(1.0, Color32::WHITE), 4.0, 4.0));
            let h = tirador(r);
            p.rect(h, 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(60)), StrokeKind::Inside);
            crate::iconos::herramienta(p, h.shrink(1.5), Herramienta::Mover, Color32::from_gray(30));
        }
        let (x, y, alto) = m.cursor(cursor);
        let (arriba, abajo) = (v(x, y), v(x, y + alto));
        if t.parpadeo.elapsed().as_millis() % 1060 < 530 {
            p.line_segment([arriba, abajo], Stroke::new(3.0, Color32::from_black_alpha(160)));
            p.line_segment([arriba, abajo], Stroke::new(1.0, Color32::WHITE));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(530));
        // Sin esto no llegan las tildes ni los metodos de entrada.
        if activo && (foco.is_none() || foco == Some(resp.id)) {
            let cursor_rect = Rect::from_two_pos(arriba, abajo);
            ui.ctx().output_mut(|o| {
                o.ime = Some(egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Normal,
                    rect: resp.rect,
                    cursor_rect,
                    should_interrupt_composition: false,
                });
            });
        }
    }
}

/// Las teclas que, escribiendo en la imagen, son del texto y no atajos.
fn es_del_texto(e: &Event) -> bool {
    match e {
        Event::Text(_) | Event::Paste(_) | Event::PasteImage(_) | Event::Copy | Event::Cut | Event::Ime(_) => true,
        Event::Key { key, modifiers: m, pressed: true, .. } => {
            if m.command || m.ctrl {
                matches!(key, Key::A | Key::Z | Key::Y | Key::B | Key::I | Key::U)
                    && (!m.shift || matches!(key, Key::Z))
                    || matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End | Key::Backspace)
                    || (*key == Key::Delete && !m.shift)
            } else {
                // Alt+RePag y similares siguen siendo atajos; F1 tambien.
                !m.alt && *key != Key::F1
            }
        }
        _ => false,
    }
}

impl App {
    /// El texto termina solo al cambiar de herramienta o de imagen.
    pub fn vigilar_texto(&mut self, ctx: &egui::Context) {
        let usando = self.herramienta == Herramienta::Texto;
        if usando {
            cargar(ctx);
        }
        let actual = self.actual;
        for (i, p) in self.pestanas.iter_mut().enumerate() {
            if !usando || i != actual {
                p.terminar_texto();
            }
        }
    }

    pub fn teclas_texto(&mut self, ctx: &egui::Context) {
        let eventos = ctx.input_mut(|i| {
            let (mias, resto) = std::mem::take(&mut i.events).into_iter().partition::<Vec<_>, _>(es_del_texto);
            i.events = resto;
            mias
        });
        if eventos.is_empty() {
            return;
        }
        let i = self.actual;
        let p = &mut self.pestanas[i];
        let estilo = &mut self.op.texto;
        for e in eventos {
            let Some(t) = &mut p.texto else { break };
            t.parpadeo = Instant::now();
            match e {
                Event::Text(s) => {
                    t.componiendo.clear();
                    t.insertar(&s, Cambio::Escribir);
                }
                Event::Ime(ImeEvent::Preedit { text, .. }) => t.componiendo = text,
                Event::Ime(ImeEvent::Commit(s)) => {
                    t.componiendo.clear();
                    t.insertar(&s, Cambio::Escribir);
                }
                Event::Ime(ImeEvent::DeleteSurrounding { before_chars, after_chars }) => {
                    let (a, b) = t.elegido();
                    let a = t.texto[..a].char_indices().rev().take(before_chars).last().map_or(a, |c| c.0);
                    let b = t.texto[b..].char_indices().nth(after_chars).map_or(t.texto.len(), |c| b + c.0);
                    t.anotar(Cambio::Otro, false);
                    t.reemplazar(a, b, "");
                }
                Event::Paste(s) => {
                    let s: String = s.chars().take(MAX_PEGADO).collect();
                    if !s.is_empty() {
                        t.insertar(&s, Cambio::Otro);
                    }
                }
                Event::Copy | Event::Cut => {
                    let s = t.texto_elegido().to_string();
                    if !s.is_empty() {
                        ctx.copy_text(s);
                        if e == Event::Cut {
                            t.insertar("", Cambio::Otro);
                        }
                    }
                }
                Event::Key { key, modifiers: m, .. } => match key {
                    // Con algo componiendose las teclas son del metodo de entrada.
                    _ if !t.componiendo.is_empty() => {}
                    Key::Escape => p.terminar_texto(),
                    Key::A if m.command || m.ctrl => {
                        t.otro = 0;
                        t.cursor = t.texto.len();
                    }
                    Key::Z | Key::Y if m.command || m.ctrl => _ = t.volver(key == Key::Y || m.shift),
                    Key::B if m.command || m.ctrl => estilo.negrita ^= true,
                    Key::I if m.command || m.ctrl => estilo.cursiva ^= true,
                    Key::U if m.command || m.ctrl => estilo.subrayado ^= true,
                    _ => {
                        // Las flechas se mueven sobre el texto tal como esta ahora.
                        t.renderizar(&mut p.doc);
                        t.tecla(key, m);
                    }
                },
                _ => {}
            }
        }
        let color = self.primario.px();
        p.actualizar_texto(estilo, color);
    }

    /// Las ordenes del menu que, escribiendo, actuan sobre el texto.
    pub fn orden_en_texto(&mut self, ctx: &egui::Context, o: Orden) -> bool {
        let color = self.primario.px();
        let p = &mut self.pestanas[self.actual];
        let Some(t) = &mut p.texto else { return false };
        match o {
            // Si no queda nada que deshacer en el texto, se deshace lo anterior.
            Orden::Deshacer if !t.volver(false) => return false,
            Orden::Deshacer => {}
            Orden::Rehacer => _ = t.volver(true),
            Orden::Todo => (t.otro, t.cursor) = (0, t.texto.len()),
            Orden::Copiar | Orden::Cortar => {
                let s = t.texto_elegido().to_string();
                if !s.is_empty() {
                    ctx.copy_text(s);
                    if o == Orden::Cortar {
                        t.insertar("", Cambio::Otro);
                    }
                }
            }
            _ => return false,
        }
        p.actualizar_texto(&self.op.texto, color);
        true
    }
}

/// Lo que recuerda la barra de opciones: la busqueda y las muestras de cada fuente.
#[derive(Default)]
pub struct Lista {
    buscar: String,
    abierta: bool,
    muestras: HashMap<String, TextureHandle>,
}

/// Nombre de la fuente escrito con ella misma.
fn muestra(ctx: &egui::Context, motor: &mut Motor, familia: &str) -> TextureHandle {
    let e = Estilo { familia: familia.into(), tam: (15.0 * ctx.pixels_per_point()).round(), ..Default::default() };
    let m = motor.maquetar("AaBbCc 123", &e);
    let d = motor.dibujar(&m, &e, [225, 225, 225, 255], Area::new(-10, -100, 600, 100));
    let tam = [d.area.ancho().max(1), d.area.alto().max(1)];
    let mut px: Vec<_> = d.pixeles().iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
    px.resize(tam[0] * tam[1], Color32::TRANSPARENT);
    ctx.load_texture("muestra", ColorImage::new(tam, px), TextureOptions::LINEAR)
}

fn lista_fuentes(ui: &mut Ui, lista: &mut Lista, familia: &mut String) {
    let l = ui.label("Fuente");
    let combo = egui::ComboBox::from_id_salt("fuente")
        .selected_text(familia.clone())
        .width(170.0)
        .height(400.0)
        .truncate()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let r = combo.show_ui(ui, |ui| {
        ui.set_min_width(340.0);
        let Some(familias) = FAMILIAS.get() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Cargando fuentes…");
            });
            return;
        };
        let campo =
            egui::TextEdit::singleline(&mut lista.buscar).hint_text("Buscar fuente").desired_width(f32::INFINITY);
        let campo = ui.add(campo).accessible_name("Buscar fuente");
        // Al abrir, lo que se teclea es la busqueda y no texto en la imagen.
        if !lista.abierta {
            campo.request_focus();
            lista.abierta = true;
        }
        let buscado = lista.buscar.to_lowercase();
        let v: Vec<&String> = familias.iter().filter(|f| f.to_lowercase().contains(&buscado)).collect();
        let mut elegida = None;
        if campo.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            elegida = v.first().map(|s| s.to_string());
        }
        if v.is_empty() {
            ui.label(egui::RichText::new("Ninguna fuente se llama así").weak());
        }
        let inicio = Instant::now();
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show_rows(
            ui,
            26.0,
            v.len(),
            |ui, q| {
                for f in &v[q] {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                    let actual = *f == familia;
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, actual, f.as_str()));
                    if actual || resp.hovered() {
                        let c = if actual { ACENTO } else { ui.visuals().widgets.hovered.weak_bg_fill };
                        ui.painter().rect_filled(r, 3.0, c);
                    }
                    let color = ui.visuals().strong_text_color();
                    let nombre = ui.painter().with_clip_rect(Rect::from_min_size(r.min, vec2(180.0, r.height())));
                    let fuente = egui::FontId::proportional(13.5);
                    nombre.text(r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, f, fuente, color);
                    // Pocas muestras por cuadro: cada una puede tener que leer un archivo.
                    if !lista.muestras.contains_key(*f)
                        && inicio.elapsed().as_millis() < 8
                        && let Some(m) = MOTOR.get()
                    {
                        let t = muestra(ui.ctx(), &mut m.lock().unwrap(), f);
                        lista.muestras.insert(f.to_string(), t);
                        ui.ctx().request_repaint();
                    }
                    if let Some(t) = lista.muestras.get(*f) {
                        let s = t.resolution_vec2() / ui.ctx().pixels_per_point();
                        let zona = Rect::from_min_max(r.min + vec2(190.0, 0.0), r.max);
                        let q = Rect::from_min_size(zona.left_center() - vec2(0.0, s.y / 2.0), s);
                        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
                        ui.painter().with_clip_rect(zona.intersect(ui.clip_rect())).image(
                            t.id(),
                            q,
                            uv,
                            Color32::WHITE,
                        );
                    }
                    if resp.clicked() {
                        elegida = Some(f.to_string());
                    }
                }
            },
        );
        if let Some(f) = elegida {
            *familia = f;
            lista.buscar.clear();
            ui.close();
        }
    });
    lista.abierta &= r.inner.is_some();
    r.response.labelled_by(l.id);
}

#[derive(Clone, Copy)]
enum Boton {
    Negrita,
    Cursiva,
    Subrayado,
    Tachado,
    Alinear(Alineacion),
}

/// Boton con dibujo; se ve hundido cuando esta activo.
fn boton(ui: &mut Ui, b: Boton, activo: bool, nombre: &str, ayuda: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activo, nombre));
    let v = ui.style().interact_selectable(&resp, activo);
    let fondo = if activo { ACENTO } else { v.weak_bg_fill };
    ui.painter().rect_filled(r, 3.0, fondo);
    let c = if activo { Color32::WHITE } else { v.fg_stroke.color };
    let p = ui.painter();
    let q = |x: f32, y: f32| r.center() + vec2(x, y);
    let linea = |v: &[(f32, f32)], grosor: f32| {
        p.add(Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), Stroke::new(grosor, c)));
    };
    match b {
        Boton::Negrita => {
            linea(&[(-3.5, -6.0), (1.0, -6.0), (3.5, -4.5), (3.5, -2.0), (1.0, -0.3), (-3.5, -0.3)], 2.4);
            linea(&[(1.0, -0.3), (4.2, 1.5), (4.2, 4.5), (1.5, 6.0), (-3.5, 6.0)], 2.4);
            linea(&[(-3.5, -6.8), (-3.5, 6.8)], 2.4);
        }
        Boton::Cursiva => {
            linea(&[(-1.0, -6.0), (5.0, -6.0)], 1.4);
            linea(&[(-5.0, 6.0), (1.0, 6.0)], 1.4);
            linea(&[(2.0, -6.0), (-2.0, 6.0)], 1.6);
        }
        Boton::Subrayado => {
            linea(&[(-4.0, -7.0), (-4.0, 0.0), (-2.5, 2.5), (0.0, 3.3), (2.5, 2.5), (4.0, 0.0), (4.0, -7.0)], 1.6);
            linea(&[(-5.5, 6.5), (5.5, 6.5)], 1.4);
        }
        Boton::Tachado => {
            linea(&[(4.0, -4.0), (2.0, -6.0), (-2.0, -6.0), (-4.0, -4.0), (-3.0, -1.5), (3.0, 1.5)], 1.6);
            linea(&[(3.0, 1.5), (4.0, 4.0), (2.0, 6.0), (-2.0, 6.0), (-4.0, 4.0)], 1.6);
            linea(&[(-7.0, 0.0), (7.0, 0.0)], 1.2);
        }
        Boton::Alinear(a) => {
            for (i, ancho) in [14.0, 9.0, 14.0, 9.0].into_iter().enumerate() {
                let y = -6.0 + i as f32 * 4.0;
                let x = match a {
                    Alineacion::Izquierda => -7.0,
                    Alineacion::Centro => -ancho / 2.0,
                    Alineacion::Derecha => 7.0 - ancho,
                };
                linea(&[(x, y), (x + ancho, y)], 1.4);
            }
        }
    }
    resp.on_hover_text(ayuda).clicked()
}

pub fn opciones(ui: &mut Ui, lista: &mut Lista, op: &mut Opciones) {
    let e = &mut op.texto;
    lista_fuentes(ui, lista, &mut e.familia);
    ui.add_space(4.0);
    let l = ui.label("Tamaño");
    let campo = egui::DragValue::new(&mut e.tam).range(TAM_MIN..=TAM_MAX).speed(0.5).max_decimals(0).suffix(" px");
    ui.add_sized([62.0, 22.0], campo).labelled_by(l.id);
    let flecha = ui.add_sized([20.0, 22.0], egui::Button::new("")).accessible_name("Tamaños habituales");
    let c = flecha.rect.center();
    let v = [(-4.0, -2.0), (4.0, -2.0), (0.0, 2.5)].map(|(x, y)| c + vec2(x, y));
    ui.painter().add(Shape::convex_polygon(v.to_vec(), ui.visuals().text_color(), Stroke::NONE));
    egui::Popup::menu(&flecha).show(|ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            ui.set_min_width(64.0);
            for t in TAMANOS {
                if ui.selectable_label(e.tam == t, format!("{t:.0}")).clicked() {
                    e.tam = t;
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (b, v, n, a) in [
            (Boton::Negrita, &mut e.negrita, "Negrita", "Negrita (Ctrl+B)"),
            (Boton::Cursiva, &mut e.cursiva, "Cursiva", "Cursiva (Ctrl+I)"),
            (Boton::Subrayado, &mut e.subrayado, "Subrayado", "Subrayado (Ctrl+U)"),
            (Boton::Tachado, &mut e.tachado, "Tachado", "Tachado"),
        ] {
            if boton(ui, b, *v, n, a) {
                *v ^= true;
            }
        }
    });
    ui.separator();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (a, n) in [
            (Alineacion::Izquierda, "Alinear a la izquierda"),
            (Alineacion::Centro, "Centrar"),
            (Alineacion::Derecha, "Alinear a la derecha"),
        ] {
            if boton(ui, Boton::Alinear(a), e.alineacion == a, n, n) {
                e.alineacion = a;
            }
        }
    });
    ui.separator();
    ui.checkbox(&mut e.suavizado, "Suavizar borde");
    if MOTOR.get().is_none() {
        ui.spinner();
        ui.label(egui::RichText::new("Cargando fuentes…").weak());
    }
}
