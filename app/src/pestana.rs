//! Una imagen abierta: documento, historial, vista y la accion en curso con el mouse.
use crate::herramientas::{Accion, Agarre, Herramienta, Opciones, UltimaVarita};
use crate::vista::{Texturas, Vista};
use eframe::egui::{
    self, Color32, ColorImage, CursorIcon, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, Sense,
    Shape, Stroke, TextureHandle, TextureOptions, vec2,
};
use nucleo::figuras::{self, Degradado, Forma};
use nucleo::flotante::Flotante;
use nucleo::iman;
use nucleo::trazo::{Punta, Tinta, Trazo};
use nucleo::{Area, Combinar, Documento, Historial, Mascara, NADA, Px};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Pestana {
    pub id: u64,
    pub doc: Documento,
    pub hist: Historial,
    pub nombre: String,
    pub ruta: Option<PathBuf>,
    /// Calidad con la que se guardo como JPG.
    pub calidad: Option<u8>,
    pub vista: Vista,
    pub accion: Option<Accion>,
    pub flotante: Option<Flotante>,
    varita: Option<UltimaVarita>,
    /// Estado en el que ya se intento levantar algo para transformar.
    intento: Option<(u64, usize)>,
    pub cursor: Option<[f32; 2]>,
    pasos_rueda: f32,
    caja: Option<(Arc<Mascara>, Option<Area>)>,
    /// Vista previa para la pestana y el paso del historial que muestra.
    miniatura: Option<(u64, TextureHandle)>,
    /// El texto que se esta escribiendo.
    pub texto: Option<Box<crate::texto::Edicion>>,
}

/// Lo que necesita saber una herramienta para trabajar.
pub struct Entorno<'a> {
    pub herramienta: Herramienta,
    pub op: &'a Opciones,
    pub primario: Px,
    pub secundario: Px,
    pub texturas: &'a Texturas,
    /// Sin dialogos abiertos.
    pub activo: bool,
}

/// Pedidos de la imagen a la aplicacion.
#[derive(Default)]
pub struct Salida {
    pub color: Option<(Px, bool)>,
    pub aviso: Option<&'static str>,
}

impl Pestana {
    pub fn nueva(id: u64, nombre: String, ruta: Option<PathBuf>, doc: Documento) -> Self {
        let hist = Historial::nuevo(if ruta.is_some() { "Abrir" } else { "Nueva imagen" }, &doc);
        Self {
            id,
            doc,
            hist,
            nombre,
            ruta,
            vista: Vista::nueva(),
            accion: None,
            flotante: None,
            varita: None,
            intento: None,
            cursor: None,
            pasos_rueda: 0.0,
            caja: None,
            miniatura: None,
            calidad: None,
            texto: None,
        }
    }

    pub fn registrar(&mut self, nombre: &str) {
        self.terminar_texto();
        self.hist.registrar(nombre, &self.doc);
    }

    /// Termina lo que haya a medias. Hay que llamarlo antes de tocar el documento desde fuera.
    pub fn soltar(&mut self) {
        self.cancelar();
        self.flotante = None;
        self.varita = None;
        self.intento = None;
    }

    /// Hace un cambio completo y lo anota en el historial si `f` devuelve `true`.
    pub fn editar(&mut self, nombre: &str, f: impl FnOnce(&mut Documento) -> bool) {
        self.soltar();
        let tam = (self.doc.w, self.doc.h);
        if f(&mut self.doc) {
            self.registrar(nombre);
        }
        if tam != (self.doc.w, self.doc.h) {
            self.vista.ajustar = true;
        }
    }

    /// Abandona el arrastre actual y vuelve al ultimo estado del historial.
    pub fn cancelar(&mut self) -> bool {
        // Un texto a medias no se descarta: queda como esta.
        self.terminar_texto();
        let Some(a) = self.accion.take() else { return false };
        if let Accion::Mover { original, .. } = a {
            self.flotante = Some(*original);
        }
        let activa = self.doc.activa;
        self.doc = self.hist.actual().clone();
        self.doc.activa = activa.min(self.doc.capas.len() - 1);
        true
    }

    pub fn viajar(&mut self, f: impl FnOnce(&mut Historial) -> Option<Documento>) {
        self.soltar();
        if let Some(d) = f(&mut self.hist) {
            if (d.w, d.h) != (self.doc.w, self.doc.h) {
                self.vista.ajustar = true;
            }
            self.doc = d;
        }
    }

    pub fn elegir_capa(&mut self, i: usize) {
        if i != self.doc.activa {
            self.soltar();
            self.doc.activa = i;
        }
    }

    /// Agranda el lienzo sin anotarlo: va junto con lo que se pegue despues.
    pub fn agrandar(&mut self, w: usize, h: usize, relleno: Px) {
        self.soltar();
        self.doc.agrandar(w, h, relleno);
        self.vista.ajustar = true;
    }

    /// Como se ve la imagen entera. Solo se rehace cuando hay un paso nuevo en el historial.
    pub fn miniatura(&mut self, ctx: &egui::Context) -> &TextureHandle {
        let id = self.hist.id();
        if self.miniatura.as_ref().is_none_or(|m| m.0 != id) {
            let d = self.hist.actual();
            let img = miniatura(d.w, d.h, [104.0, 72.0], |x, y| d.color_en(x, y));
            match &mut self.miniatura {
                Some(m) => {
                    m.0 = id;
                    m.1.set(img, TextureOptions::LINEAR);
                }
                m => *m = Some((id, ctx.load_texture("pestana", img, TextureOptions::LINEAR))),
            }
        }
        &self.miniatura.as_ref().unwrap().1
    }

    pub fn pegar(&mut self, w: usize, h: usize, pix: Vec<Px>) {
        self.soltar();
        self.doc.agregar_capa();
        // Centrado en lo que se esta viendo, sin salirse por arriba ni por la izquierda.
        let lugar = |c: f32, n: usize, total: usize| ((c - n as f32 / 2.0) as i32).min(total as i32 - n as i32).max(0);
        let x = lugar(self.vista.centro[0], w, self.doc.w);
        let y = lugar(self.vista.centro[1], h, self.doc.h);
        let f = Flotante::pegar(&self.doc, w, h, pix, x, y);
        f.dibujar(&mut self.doc);
        self.flotante = Some(f);
        self.registrar("Pegar");
    }

    /// Vuelve a calcular la ultima varita con la tolerancia nueva.
    pub fn repetir_varita(&mut self, op: &Opciones) {
        let Some(v) = self.varita.take().filter(|v| v.paso == self.hist.id()) else { return };
        self.doc.seleccion = v.previa.clone();
        let m = self.zona_similar(v.punto, op);
        self.doc.seleccionar(m, v.modo);
        self.hist.reemplazar(&self.doc);
        self.varita = Some(v);
    }

    fn zona_similar(&self, (x, y): (usize, usize), op: &Opciones) -> Mascara {
        let pix = if op.toda_la_imagen { self.doc.componer().pixeles() } else { self.doc.capa().pixeles() };
        let tol = (op.tolerancia * 2.55).round() as u8;
        Mascara::similar(&pix, self.doc.w, self.doc.h, x, y, tol, op.contigua)
    }

    // ---- Entrada ----

    pub fn ui(&mut self, ui: &mut egui::Ui, ent: &Entorno) -> Salida {
        let mut sal = Salida::default();
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Lienzo"));
        let ppp = ui.ctx().pixels_per_point();
        self.vista.preparar(rect, ppp, &self.doc);

        // Tiradores siempre listos con la herramienta mover.
        if ent.herramienta == Herramienta::Mover {
            let clave = (self.hist.id(), self.doc.activa);
            if self.flotante.is_none() && self.accion.is_none() && self.intento != Some(clave) {
                self.intento = Some(clave);
                self.flotante = Flotante::levantar(&self.doc);
            }
        } else if self.accion.is_none() {
            self.flotante = None;
            self.intento = None;
        }

        if ent.activo {
            self.entrada(ui, &resp, ent, &mut sal);
        }
        self.actualizar_texto(&ent.op.texto, ent.primario);

        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
        self.vista.dibujar(ui, &self.doc, ent.texturas);
        self.vista.cuadricula(ui, &self.doc);
        self.adornos(ui, &p, &resp, ent);
        sal
    }

    fn entrada(&mut self, ui: &egui::Ui, resp: &egui::Response, ent: &Entorno, sal: &mut Salida) {
        let encima = resp.contains_pointer();
        let (eventos, mods, espacio, puntero) =
            ui.input(|i| (i.events.clone(), i.modifiers, i.key_down(Key::Space), i.pointer.latest_pos()));
        if encima {
            self.rueda(&eventos, puntero);
        }
        let mut anterior = puntero.map(|p| p - ui.input(|i| i.pointer.delta()));
        // El mouse puede mandar muchos eventos por cuadro. Un trazo los necesita todos;
        // lo demas solo depende de la ultima posicion y se redibuja una vez.
        let mut pendiente = None;
        for e in &eventos {
            match *e {
                Event::PointerButton { pos, button, pressed: true, modifiers } if encima && self.accion.is_none() => {
                    let mano = button == PointerButton::Middle
                        || (espacio && self.texto.is_none())
                        || ent.herramienta == Herramienta::Mano;
                    if mano {
                        self.accion = Some(Accion::Mano);
                    } else if matches!(button, PointerButton::Primary | PointerButton::Secondary) {
                        let p = self.vista.a_imagen(pos);
                        self.empezar(p, pos, button == PointerButton::Secondary, modifiers, ent, sal);
                    }
                    anterior = Some(pos);
                }
                Event::PointerMoved(pos) => {
                    if let (Some(Accion::Mano), Some(a)) = (&self.accion, anterior) {
                        self.vista.desplazar(pos - a);
                    }
                    if matches!(self.accion, Some(Accion::Trazo { .. } | Accion::Seleccion { .. })) {
                        self.arrastrar(self.vista.a_imagen(pos), mods, ent, sal);
                    } else {
                        pendiente = Some(pos);
                    }
                    anterior = Some(pos);
                }
                Event::PointerButton { pos, pressed: false, .. } if self.accion.is_some() => {
                    self.terminar(self.vista.a_imagen(pos), mods, ent);
                    pendiente = None;
                }
                _ => {}
            }
        }
        if let Some(pos) = pendiente {
            self.arrastrar(self.vista.a_imagen(pos), mods, ent, sal);
        }
        self.cursor = puntero.filter(|_| encima).map(|p| self.vista.a_imagen(p));
        if ent.herramienta == Herramienta::Mover && self.accion.is_none() && !ui.ctx().egui_wants_keyboard_input() {
            self.flechas(ui);
        }
    }

    /// Rueda y gestos directos, sin la inercia de egui: la vista se mueve solo cuando se gira la rueda.
    fn rueda(&mut self, eventos: &[Event], puntero: Option<Pos2>) {
        for e in eventos {
            match *e {
                Event::Zoom(f) => self.vista.acercar(f, puntero),
                Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.command => {
                    if unit == MouseWheelUnit::Point {
                        // Panel tactil: continuo.
                        self.vista.acercar((delta.y / 200.0).exp(), puntero);
                    } else {
                        // Hay ruedas que mandan fracciones de paso.
                        self.pasos_rueda += delta.y;
                        let n = self.pasos_rueda.trunc();
                        self.pasos_rueda -= n;
                        self.vista.saltar_zoom(n as i32, puntero);
                    }
                }
                Event::MouseWheel { unit, delta, modifiers, .. } => {
                    let d = if unit == MouseWheelUnit::Point { delta } else { delta * 60.0 };
                    self.vista.desplazar(if modifiers.shift && d.x == 0.0 { vec2(d.y, 0.0) } else { d });
                }
                _ => {}
            }
        }
    }

    fn flechas(&mut self, ui: &egui::Ui) {
        let Some(f) = &mut self.flotante else { return };
        let mut d = [0.0, 0.0];
        ui.input(|i| {
            let n = if i.modifiers.shift { 10.0 } else { 1.0 };
            for (k, x, y) in [
                (Key::ArrowLeft, -n, 0.0),
                (Key::ArrowRight, n, 0.0),
                (Key::ArrowUp, 0.0, -n),
                (Key::ArrowDown, 0.0, n),
            ] {
                if i.key_pressed(k) {
                    d = [d[0] + x, d[1] + y];
                }
            }
        });
        if d != [0.0, 0.0] {
            f.centro = [f.centro[0] + d[0], f.centro[1] + d[1]];
            f.dibujar(&mut self.doc);
            self.registrar("Mover");
        }
    }

    fn dentro(&self, p: [f32; 2]) -> Option<(usize, usize)> {
        let (x, y) = (p[0].floor(), p[1].floor());
        (x >= 0.0 && y >= 0.0 && x < self.doc.w as f32 && y < self.doc.h as f32).then_some((x as usize, y as usize))
    }

    fn empezar(&mut self, p: [f32; 2], pos: Pos2, sec: bool, mods: Modifiers, ent: &Entorno, sal: &mut Salida) {
        use Herramienta as H;
        let op = ent.op;
        let color = if sec { ent.secundario } else { ent.primario };
        let h = ent.herramienta;
        if !self.doc.capa().visible && !h.es_seleccion() && h != H::Cuentagotas {
            sal.aviso = Some("La capa activa está oculta: actívala con el ojo para dibujar en ella");
            return;
        }
        let punta = Punta {
            diametro: op.diametro,
            dureza: op.dureza / 100.0,
            opacidad: (op.opacidad * 2.55).round() as u8,
            suavizado: op.suavizado,
        };
        let sel = self.doc.seleccion.clone();
        match h {
            H::Pincel | H::Borrador | H::Difuminar => {
                let (tinta, punta) = match h {
                    H::Pincel => (Tinta::Color(color), punta),
                    H::Borrador => (Tinta::Borrar, punta),
                    _ => (Tinta::Difuminar { sigma: op.fuerza }, Punta { dureza: 0.2, suavizado: true, ..punta }),
                };
                let mut trazo = Trazo::nuevo(self.doc.capa(), tinta, punta);
                trazo.hasta(self.doc.capa_mut(), sel.as_deref(), p);
                self.accion = Some(Accion::Trazo { trazo, lapiz: false, nombre: h.nombre() });
            }
            H::Lapiz => {
                let mut trazo = Trazo::nuevo(self.doc.capa(), Tinta::Color(color), Punta { opacidad: 255, ..punta });
                trazo.lapiz(self.doc.capa_mut(), sel.as_deref(), p);
                self.accion = Some(Accion::Trazo { trazo, lapiz: true, nombre: h.nombre() });
            }
            H::Linea => {
                let trazo = Trazo::nuevo(self.doc.capa(), Tinta::Color(color), punta);
                self.accion = Some(Accion::Linea { trazo, desde: p });
            }
            H::Rectangulo | H::Elipse => {
                self.accion = Some(Accion::Forma { base: self.doc.capa().clone(), desde: p, secundario: sec });
            }
            H::Degradado => {
                self.accion = Some(Accion::Degradado { base: self.doc.capa().clone(), desde: p, secundario: sec });
            }
            H::Cuentagotas => {
                self.accion = Some(Accion::Gotero { secundario: sec });
                self.arrastrar(p, mods, ent, sal);
            }
            H::Bote => {
                let Some(q) = self.dentro(p) else { return };
                let zona = self.zona_similar(q, op);
                figuras::rellenar(self.doc.capa_mut(), &zona, sel.as_deref(), color);
                self.registrar(h.nombre());
            }
            H::Varita => {
                let Some(punto) = self.dentro(p) else { return };
                let modo = modo_seleccion(mods, op.modo_sel);
                let m = self.zona_similar(punto, op);
                self.doc.seleccionar(m, modo);
                self.registrar(h.nombre());
                self.varita = Some(UltimaVarita { punto, modo, previa: sel, paso: self.hist.id() });
            }
            H::SelRect | H::SelElipse | H::Lazo => {
                self.accion = Some(Accion::Seleccion { puntos: vec![p], modo: modo_seleccion(mods, op.modo_sel) });
            }
            H::Mover => {
                let Some(f) = &self.flotante else {
                    sal.aviso = Some("No hay nada que mover en esta capa");
                    return;
                };
                let agarre = self.que_agarra(f, pos);
                let original = Box::new(f.clone());
                self.accion = Some(Accion::Mover { agarre, inicio: p, original, movido: false, guias: [None; 2] });
            }
            H::Mano => {}
            H::Texto => {
                if !sec {
                    self.clic_texto(p, pos, mods, ent);
                }
            }
        }
    }

    fn arrastrar(&mut self, p: [f32; 2], mods: Modifiers, ent: &Entorno, sal: &mut Salida) {
        let sel = self.doc.seleccion.clone();
        let sel = sel.as_deref();
        let Some(accion) = &mut self.accion else { return };
        match accion {
            Accion::Trazo { trazo, lapiz: false, .. } => trazo.hasta(self.doc.capa_mut(), sel, p),
            Accion::Trazo { trazo, .. } => trazo.lapiz(self.doc.capa_mut(), sel, p),
            Accion::Linea { trazo, desde } => {
                let q = if mods.shift { angulo_fijo(*desde, p) } else { p };
                trazo.recta(self.doc.capa_mut(), sel, *desde, q);
            }
            Accion::Forma { base, desde, secundario } => {
                let (a, b) = if *secundario { (ent.secundario, ent.primario) } else { (ent.primario, ent.secundario) };
                let (borde, relleno) = (ent.op.con_borde, ent.op.con_relleno);
                let hasta = if mods.shift { cuadrado(*desde, p) } else { p };
                let r = |v: [f32; 2]| v.map(f32::round);
                let f = Forma {
                    elipse: ent.herramienta == Herramienta::Elipse,
                    desde: r(*desde),
                    hasta: r(hasta),
                    grosor: ent.op.diametro,
                    borde: borde.then_some(a),
                    // Solo relleno: usa el primario. Con borde y relleno: el relleno es el secundario.
                    relleno: relleno.then_some(if borde { b } else { a }),
                };
                figuras::forma(self.doc.capa_mut(), base, sel, f);
            }
            Accion::Degradado { base, desde, secundario } => {
                let (mut c0, mut c1) = (ent.primario, if ent.op.a_transparente { NADA } else { ent.secundario });
                if *secundario {
                    std::mem::swap(&mut c0, &mut c1);
                }
                let hasta = if mods.shift { angulo_fijo(*desde, p) } else { p };
                let g = Degradado { desde: *desde, hasta, radial: ent.op.radial, c0, c1 };
                figuras::degradado(self.doc.capa_mut(), base, sel, g);
            }
            Accion::Seleccion { puntos, .. } => {
                if ent.herramienta == Herramienta::Lazo {
                    puntos.push(p);
                } else {
                    puntos.truncate(1);
                    puntos.push(if mods.shift { cuadrado(puntos[0], p) } else { p });
                }
            }
            Accion::Mover { agarre, inicio, original, movido, guias } => {
                let mut f = (**original).clone();
                let d = [p[0] - inicio[0], p[1] - inicio[1]];
                let tam = [self.doc.w, self.doc.h];
                // Un clic sin mover no debe pegar nada.
                let iman = ent.op.iman && !mods.ctrl && (*movido || p != *inicio);
                // 8 puntos de pantalla con cualquier zoom.
                let margen = 8.0 / self.vista.escala();
                *guias = [None; 2];
                match *agarre {
                    Agarre::Cuerpo => {
                        // A pixel entero: mover no debe emborronar.
                        let mut d = d.map(f32::round);
                        let mut ejes = [true; 2];
                        if mods.shift {
                            let quieto = if d[0].abs() < d[1].abs() { 0 } else { 1 };
                            (d[quieto], ejes[quieto]) = (0.0, false);
                        }
                        f.centro = [f.centro[0] + d[0], f.centro[1] + d[1]];
                        if iman {
                            *guias = iman::mover(&mut f, tam, margen, ejes);
                        }
                    }
                    Agarre::Tirador(u, v) => {
                        let t = f.punto(u, v);
                        let mut q = [t[0] + d[0], t[1] + d[1]];
                        if f.angulo == 0.0 {
                            q = q.map(f32::round);
                        }
                        if iman {
                            *guias = iman::estirar(&mut f, (u, v), q, mods.shift, tam, margen);
                        } else {
                            f.estirar(u, v, q, mods.shift);
                        }
                    }
                    Agarre::Giro => {
                        let ang = |q: [f32; 2]| (q[1] - f.centro[1]).atan2(q[0] - f.centro[0]);
                        let mut a = f.angulo + ang(p) - ang(*inicio);
                        if mods.shift {
                            let paso = std::f32::consts::PI / 12.0;
                            a = (a / paso).round() * paso;
                        } else if iman {
                            a = iman::angulo(a);
                        }
                        // Sin iman el angulo queda tal cual.
                        if iman || mods.shift {
                            f.girar(a);
                        } else {
                            f.angulo = a;
                        }
                    }
                }
                *movido |= f.centro != original.centro || f.escala != original.escala || f.angulo != original.angulo;
                if *movido {
                    f.dibujar_pixeles(&mut self.doc);
                }
                self.flotante = Some(f);
            }
            Accion::Gotero { secundario } => {
                let c = self.doc.color_en(p[0].floor() as i32, p[1].floor() as i32);
                if c[3] > 0 {
                    sal.color = Some((c, *secundario));
                }
            }
            Accion::Mano => {}
            Accion::Texto => self.arrastrar_texto(p),
        }
    }

    fn terminar(&mut self, p: [f32; 2], mods: Modifiers, ent: &Entorno) {
        if !matches!(self.accion, Some(Accion::Trazo { .. } | Accion::Mano | Accion::Gotero { .. })) {
            self.arrastrar(p, mods, ent, &mut Salida::default());
        }
        if let (Some(Accion::Mover { movido: true, .. }), Some(f)) = (&self.accion, &self.flotante) {
            f.dibujar(&mut self.doc);
        }
        match self.accion.take() {
            Some(Accion::Trazo { nombre, .. }) => self.registrar(nombre),
            Some(Accion::Linea { .. }) => self.registrar("Línea"),
            Some(Accion::Forma { .. }) => self.registrar(ent.herramienta.nombre()),
            Some(Accion::Degradado { desde, base, .. }) => {
                if (p[0] - desde[0]).hypot(p[1] - desde[1]) < 1.0 {
                    self.doc.capa_mut().bloques = base.bloques;
                } else {
                    self.registrar("Degradado");
                }
            }
            Some(Accion::Mover { agarre, movido: true, .. }) => self.registrar(match agarre {
                Agarre::Cuerpo => "Mover",
                Agarre::Tirador(..) => "Escalar",
                Agarre::Giro => "Girar",
            }),
            Some(Accion::Seleccion { puntos, modo }) => self.cerrar_seleccion(&puntos, modo, ent.herramienta),
            _ => {}
        }
    }

    fn cerrar_seleccion(&mut self, puntos: &[[f32; 2]], modo: Combinar, h: Herramienta) {
        let (w, m) = (self.doc.w, self.doc.h);
        let a = zona(puntos[0], *puntos.last().unwrap());
        let mascara = match h {
            Herramienta::Lazo => Mascara::poligono(w, m, puntos),
            _ if a.vacia() => Mascara::nueva(w, m, 0),
            Herramienta::SelElipse => Mascara::elipse(w, m, a),
            _ => Mascara::rect(w, m, a),
        };
        if mascara.caja().is_some() {
            self.doc.seleccionar(mascara, modo);
            self.registrar(h.nombre());
        } else if modo == Combinar::Reemplazar && self.doc.seleccion.take().is_some() {
            // Un clic suelto quita la seleccion.
            self.registrar("Deseleccionar");
        }
    }

    // ---- Dibujo encima de la imagen ----

    fn tiradores(&self, f: &Flotante) -> Vec<(Agarre, Pos2)> {
        let mut v = vec![];
        for (u, w) in [(-1., -1.), (0., -1.), (1., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.)] {
            v.push((Agarre::Tirador(u, w), self.vista.a_pantalla(f.punto(u, w))));
        }
        let (arriba, centro) = (v[1].1, self.vista.a_pantalla(f.centro));
        let d = arriba - centro;
        let d = if d.length() > 0.1 { d.normalized() } else { vec2(0.0, -1.0) };
        v.push((Agarre::Giro, arriba + d * 24.0));
        v
    }

    fn que_agarra(&self, f: &Flotante, pos: Pos2) -> Agarre {
        let t = self.tiradores(f);
        let cerca =
            t.iter().filter(|t| t.1.distance(pos) < 9.0).min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)));
        if let Some(t) = cerca {
            return t.0;
        }
        // Dentro del cuadro (aunque este girado) se mueve; por fuera, gira.
        let v = [t[0].1, t[2].1, t[4].1, t[6].1];
        let lado = |i: usize| {
            let (a, b) = (v[i], v[(i + 1) % 4]);
            (b.x - a.x) * (pos.y - a.y) - (b.y - a.y) * (pos.x - a.x)
        };
        let s: Vec<f32> = (0..4).map(lado).collect();
        if s.iter().all(|&x| x >= 0.0) || s.iter().all(|&x| x <= 0.0) { Agarre::Cuerpo } else { Agarre::Giro }
    }

    fn adornos(&mut self, ui: &egui::Ui, p: &egui::Painter, resp: &egui::Response, ent: &Entorno) {
        let blanco = Stroke::new(1.0, Color32::WHITE);
        let negro = Stroke::new(3.0, Color32::from_black_alpha(140));
        let doble = |puntos: Vec<Pos2>| {
            p.add(Shape::line(puntos.clone(), negro));
            p.add(Shape::line(puntos, blanco));
        };

        if let Some(s) = self.doc.seleccion.clone()
            && !matches!(self.accion, Some(Accion::Mover { .. }))
        {
            self.vista.hormigas(ui, &s, ent.texturas);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(Accion::Seleccion { puntos, .. }) = &self.accion {
            let v = |q: &[f32; 2]| self.vista.a_pantalla(*q);
            if ent.herramienta == Herramienta::Lazo {
                doble(puntos.iter().chain(puntos.first()).map(v).collect());
            } else {
                let a = zona(puntos[0], *puntos.last().unwrap());
                let (a0, a1) = ([a.x0 as f32, a.y0 as f32], [a.x1 as f32, a.y1 as f32]);
                let r = Rect::from_min_max(v(&a0), v(&a1));
                if ent.herramienta == Herramienta::SelElipse {
                    let c = r.center();
                    let punto = |i: i32| {
                        let t = i as f32 / 72.0 * std::f32::consts::TAU;
                        c + vec2(r.width() / 2.0 * t.cos(), r.height() / 2.0 * t.sin())
                    };
                    doble((0..=72).map(punto).collect());
                } else {
                    doble(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()]);
                }
            }
        }
        if let Some(f) = self.flotante.as_ref().filter(|_| ent.herramienta == Herramienta::Mover) {
            let t = self.tiradores(f);
            doble([0, 2, 4, 6, 0].iter().map(|&i| t[i].1).collect());
            doble(vec![t[1].1, t[8].1]);
            let acento = ui.visuals().selection.bg_fill;
            for (a, c) in &t {
                if *a == Agarre::Giro {
                    p.circle(*c, 5.0, Color32::WHITE, Stroke::new(1.5, acento));
                } else {
                    let r = Rect::from_center_size(*c, vec2(8.0, 8.0));
                    p.rect(r, 1.5, Color32::WHITE, Stroke::new(1.5, acento), egui::StrokeKind::Inside);
                }
            }
        }

        if let Some(Accion::Mover { guias, .. }) = &self.accion {
            self.guias(p, guias);
        }
        self.adornos_texto(ui, p, resp, ent.activo);

        let Some(pos) = ui.input(|i| i.pointer.latest_pos()).filter(|_| resp.contains_pointer() && ent.activo) else {
            return;
        };
        if let (Some(Accion::Mover { agarre: Agarre::Giro, .. }), Some(f)) = (&self.accion, &self.flotante) {
            etiqueta_angulo(p, pos, f.angulo);
        }
        let mano =
            ent.herramienta == Herramienta::Mano || (self.texto.is_none() && ui.input(|i| i.key_down(Key::Space)));
        let icono = if matches!(self.accion, Some(Accion::Mano)) {
            CursorIcon::Grabbing
        } else if mano {
            CursorIcon::Grab
        } else if let (Herramienta::Mover, Some(f)) = (ent.herramienta, &self.flotante) {
            match self.que_agarra(f, pos) {
                Agarre::Cuerpo => CursorIcon::Move,
                Agarre::Giro => CursorIcon::Alias,
                Agarre::Tirador(0.0, _) => CursorIcon::ResizeVertical,
                Agarre::Tirador(_, 0.0) => CursorIcon::ResizeHorizontal,
                Agarre::Tirador(u, v) if u == v => CursorIcon::ResizeNwSe,
                Agarre::Tirador(..) => CursorIcon::ResizeNeSw,
            }
        } else if ent.herramienta == Herramienta::Texto {
            self.cursor_texto(pos, ui.input(|i| i.modifiers))
        } else {
            CursorIcon::Crosshair
        };
        ui.ctx().set_cursor_icon(icono);
        let r = ent.op.diametro / 2.0 * self.vista.escala();
        if ent.herramienta.es_pincel() && !mano && r > 3.0 {
            p.circle_stroke(pos, r, Stroke::new(2.0, Color32::from_black_alpha(110)));
            p.circle_stroke(pos, r, Stroke::new(1.0, Color32::from_white_alpha(220)));
        }
    }

    /// Lineas del lienzo a las que se esta pegando.
    fn guias(&self, p: &egui::Painter, guias: &iman::Guias) {
        let trazo = Stroke::new(1.0, Color32::from_rgb(255, 40, 200));
        let fin = self.vista.a_pantalla([self.doc.w as f32, self.doc.h as f32]);
        let marco = Rect::from_min_max(self.vista.a_pantalla([0.0; 2]), fin).expand(16.0);
        if let Some(x) = guias[0] {
            p.vline(self.vista.a_pantalla([x, 0.0]).x, marco.y_range(), trazo);
        }
        if let Some(y) = guias[1] {
            p.hline(marco.x_range(), self.vista.a_pantalla([0.0, y]).y, trazo);
        }
    }

    /// Caja de la seleccion, calculada una sola vez por seleccion.
    pub fn caja_seleccion(&mut self) -> Option<Area> {
        let s = self.doc.seleccion.as_ref()?;
        if !self.caja.as_ref().is_some_and(|c| Arc::ptr_eq(&c.0, s)) {
            self.caja = Some((s.clone(), s.caja()));
        }
        self.caja.as_ref()?.1
    }

    pub fn deseleccionar(&mut self) {
        if self.doc.seleccion.is_some() {
            self.editar("Deseleccionar", |d| d.seleccion.take().is_some());
        }
    }

    pub fn seleccionar_todo(&mut self) {
        self.editar("Seleccionar todo", |d| {
            d.seleccion = Some(Arc::new(Mascara::nueva(d.w, d.h, 255)));
            true
        });
    }
}

fn modo_seleccion(m: Modifiers, elegido: Combinar) -> Combinar {
    match (m.ctrl, m.alt) {
        (true, true) => Combinar::Cruzar,
        (true, false) => Combinar::Sumar,
        (false, true) => Combinar::Restar,
        _ => elegido,
    }
}

/// Grados del giro junto al mouse, de 0 a 360.
fn etiqueta_angulo(p: &egui::Painter, pos: Pos2, angulo: f32) {
    let g = (angulo.to_degrees() * 10.0).round().rem_euclid(3600.0) / 10.0;
    let texto = p.layout_no_wrap(format!("{g}°"), egui::FontId::proportional(13.0), Color32::WHITE);
    let r = Rect::from_min_size(pos + vec2(16.0, 14.0), texto.size());
    p.rect_filled(r.expand2(vec2(5.0, 3.0)), 4.0, Color32::from_black_alpha(200));
    p.galley(r.min, texto, Color32::WHITE);
}

/// Rectangulo a pixel entero entre dos esquinas cualesquiera.
fn zona(a: [f32; 2], b: [f32; 2]) -> Area {
    let r = |v: f32| v.round() as i32;
    Area::new(r(a[0].min(b[0])), r(a[1].min(b[1])), r(a[0].max(b[0])), r(a[1].max(b[1])))
}

fn cuadrado(a: [f32; 2], p: [f32; 2]) -> [f32; 2] {
    let d = [p[0] - a[0], p[1] - a[1]];
    let l = d[0].abs().max(d[1].abs());
    [a[0] + l.copysign(d[0]), a[1] + l.copysign(d[1])]
}

/// Ajusta la recta a multiplos de 15 grados.
fn angulo_fijo(a: [f32; 2], p: [f32; 2]) -> [f32; 2] {
    let d = [p[0] - a[0], p[1] - a[1]];
    let paso = std::f32::consts::PI / 12.0;
    let t = (d[1].atan2(d[0]) / paso).round() * paso;
    let l = d[0].hypot(d[1]);
    [a[0] + l * t.cos(), a[1] + l * t.sin()]
}

/// Reduce una imagen de `w` x `h` para que entre en `caja`, promediando 3 x 3 muestras por punto.
pub fn miniatura(w: usize, h: usize, caja: [f32; 2], px: impl Fn(i32, i32) -> Px + Sync) -> ColorImage {
    let e = (caja[0] / w as f32).min(caja[1] / h as f32);
    let (mw, mh) = (((w as f32 * e) as usize).max(1), ((h as f32 * e) as usize).max(1));
    let punto = |i: usize| {
        let mut s = [0u32; 4];
        for j in 0..9 {
            let x = (i % mw * 3 + j % 3) * w / (mw * 3);
            let y = (i / mw * 3 + j / 3) * h / (mh * 3);
            let p = px(x as i32, y as i32);
            (0..3).for_each(|q| s[q] += p[q] as u32 * p[3] as u32 / 255);
            s[3] += p[3] as u32;
        }
        let [r, g, b, a] = s.map(|v| (v / 9) as u8);
        Color32::from_rgba_premultiplied(r, g, b, a)
    };
    ColorImage::new([mw, mh], (0..mw * mh).into_par_iter().map(punto).collect())
}
