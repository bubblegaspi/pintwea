//! Figuras: mientras no se fijan se pueden mover, estirar y girar, y siempre se vuelven a
//! dibujar desde su geometria. Se fijan al empezar otra, con Enter o al hacer otra cosa.
use crate::herramientas::{Accion, Herramienta, Opciones};
use crate::pestana::{Entorno, Pestana};
use eframe::egui::{
    self, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Shape, Slider, Stroke, StrokeKind, Ui, vec2,
};
use nucleo::flotante::cuarto;
use nucleo::formas::{self, Estilo, Geometria, Patron, TipoFigura};
use nucleo::iman::{self, Guias};
use nucleo::{Capa, Px};
use std::f32::consts::PI;

/// La figura que todavia se esta editando.
pub struct EnCurso {
    herramienta: Herramienta,
    /// La capa sin la figura.
    base: Capa,
    pub geo: Geometria,
    secundario: bool,
    estilo: Estilo,
    dibujado: Option<(Geometria, Estilo)>,
}

/// Que parte de la figura se esta arrastrando.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Asa {
    /// La figura que se esta creando.
    Crear,
    Cuerpo,
    Tirador(f32, f32),
    Giro,
}

const TIRADORES: [(f32, f32); 8] =
    [(-1., -1.), (0., -1.), (1., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.)];

pub fn nombre(g: &Geometria) -> &'static str {
    match g {
        Geometria::Figura { tipo, .. } => tipo.nombre(),
        Geometria::Linea { .. } => "Línea",
    }
}

fn girado(v: [f32; 2], angulo: f32) -> [f32; 2] {
    let (s, c) = angulo.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn suma(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn resta(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// Punto de la caja de una figura; `u`,`v` van de -1 a 1.
fn punto(centro: [f32; 2], medio: [f32; 2], angulo: f32, u: f32, v: f32) -> [f32; 2] {
    suma(centro, girado([u * medio[0], v * medio[1]], angulo))
}

/// Estilo de la figura segun las opciones y los colores de ahora.
fn estilo(ent: &Entorno, secundario: bool) -> Estilo {
    let op = ent.op;
    let (a, b) = if secundario { (ent.secundario, ent.primario) } else { (ent.primario, ent.secundario) };
    Estilo {
        borde: op.con_borde.then_some(a),
        // Solo relleno: usa el primario. Con borde y relleno: el relleno es el secundario.
        relleno: op.con_relleno.then_some::<Px>(if op.con_borde { b } else { a }),
        grosor: op.diametro,
        patron: op.patron,
        suavizado: op.suavizado,
    }
}

/// Pasa a la geometria las opciones que se pueden cambiar despues de dibujarla.
fn aplicar_opciones(g: &mut Geometria, op: &Opciones) {
    if let Geometria::Figura { tipo, radio, puntas, .. } = g {
        (*tipo, *radio, *puntas) = (op.figura, op.radio, op.puntas);
    }
}

/// Pega un punto a los bordes y al centro del lienzo.
fn pegar(p: [f32; 2], tam: [usize; 2], margen: f32) -> ([f32; 2], Guias) {
    let (mut q, mut guias) = (p, [None; 2]);
    for i in 0..2 {
        if let Some((d, l)) = iman::cercano(&[p[i]], &iman::lineas(tam[i]), margen) {
            (q[i], guias[i]) = (p[i] + d, Some(l));
        }
    }
    (q, guias)
}

impl Pestana {
    /// Hay una figura sin fijar.
    pub fn ajustando(&self) -> bool {
        self.figura.is_some()
    }

    /// Clic con la herramienta de figuras: agarra la que se esta editando o empieza otra.
    pub fn empezar_figura(&mut self, p: [f32; 2], pos: Pos2, secundario: bool, ent: &Entorno) {
        let asa = match self.que_asa(pos) {
            Some(a) => a,
            None => {
                self.fijar_figura();
                let base = self.doc.capa().clone();
                let geo = Geometria::Figura {
                    tipo: ent.op.figura,
                    centro: p.map(f32::round),
                    medio: [0.0; 2],
                    angulo: 0.0,
                    radio: ent.op.radio,
                    puntas: ent.op.puntas,
                    vertical: false,
                };
                let estilo = estilo(ent, secundario);
                let nueva = EnCurso { herramienta: ent.herramienta, base, geo, secundario, estilo, dibujado: None };
                self.figura = Some(Box::new(nueva));
                Asa::Crear
            }
        };
        let original = self.figura.as_ref().unwrap().geo;
        self.accion = Some(Accion::Figura { asa, inicio: p, original, guias: [None; 2] });
    }

    pub fn arrastrar_figura(&mut self, p: [f32; 2], mods: Modifiers, ent: &Entorno) {
        let tam = [self.doc.w, self.doc.h];
        // 8 puntos de pantalla con cualquier zoom.
        let margen = 8.0 / self.vista.escala();
        let Some(Accion::Figura { asa, inicio, original, guias }) = &mut self.accion else { return };
        let Some(f) = &mut self.figura else { return };
        let iman = ent.op.iman && !mods.ctrl;
        *guias = [None; 2];
        let mut g = *original;
        let d = resta(p, *inicio);
        match (&mut g, *asa) {
            (Geometria::Figura { tipo, centro, medio, vertical, .. }, Asa::Crear) => {
                let (mut a, mut b) = (inicio.map(f32::round), p.map(f32::round));
                if iman {
                    a = pegar(a, tam, margen).0;
                    if !mods.shift {
                        (b, *guias) = pegar(b, tam, margen);
                    }
                }
                let mut l = resta(b, a);
                if mods.shift {
                    let k = tipo.proporcion(ent.op.puntas);
                    let alto = (l[0].abs() / k).max(l[1].abs());
                    l = [(alto * k).copysign(l[0]), alto.copysign(l[1])];
                }
                *centro = [a[0] + l[0] / 2.0, a[1] + l[1] / 2.0];
                *medio = [l[0].abs() / 2.0, l[1].abs() / 2.0];
                // La flecha apunta hacia donde se arrastra.
                if *tipo == TipoFigura::Flecha {
                    *vertical = l[1].abs() > l[0].abs();
                    let eje = usize::from(*vertical);
                    medio[eje] = l[eje] / 2.0;
                }
            }
            (Geometria::Figura { centro, medio, angulo, .. }, Asa::Cuerpo) => {
                // A pixel entero: mover no debe emborronar.
                let mut d = d.map(f32::round);
                let mut ejes = [true; 2];
                if mods.shift {
                    let quieto = if d[0].abs() < d[1].abs() { 0 } else { 1 };
                    (d[quieto], ejes[quieto]) = (0.0, false);
                }
                *centro = suma(*centro, d);
                if iman && d != [0.0; 2] {
                    let esquinas = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                        .map(|(u, v)| punto(*centro, *medio, *angulo, u, v));
                    let caja = formas::limites(&esquinas);
                    for i in 0..2 {
                        let [a, b] = caja[i];
                        if ejes[i]
                            && let Some((c, l)) = iman::cercano(&[a, (a + b) / 2.0, b], &iman::lineas(tam[i]), margen)
                        {
                            (centro[i], guias[i]) = (centro[i] + c, Some(l));
                        }
                    }
                }
            }
            (Geometria::Figura { centro, medio, angulo, .. }, Asa::Tirador(u, v)) => {
                let ancla = punto(*centro, *medio, *angulo, -u, -v);
                let mut q = suma(punto(*centro, *medio, *angulo, u, v), d);
                if *angulo == 0.0 {
                    q = q.map(f32::round);
                }
                if iman && !mods.shift && cuarto(*angulo).is_some() {
                    let (pegado, lineas) = pegar(q, tam, margen);
                    // Solo en los ejes que mueve este tirador; girada un cuarto, se cruzan.
                    let mut mueve = [u != 0.0, v != 0.0];
                    if cuarto(*angulo).is_some_and(|k| k % 2 != 0) {
                        mueve.swap(0, 1);
                    }
                    for i in 0..2 {
                        if mueve[i] && lineas[i].is_some_and(|l| (l - ancla[i]).abs() >= 1.0) {
                            (q[i], guias[i]) = (pegado[i], lineas[i]);
                        }
                    }
                }
                let local = girado(resta(q, ancla), -*angulo);
                let antes = *medio;
                for (i, lado) in [u, v].into_iter().enumerate() {
                    if lado != 0.0 {
                        let m = local[i] / (2.0 * lado);
                        medio[i] = if m.abs() < 0.5 { 0.5f32.copysign(m) } else { m };
                    }
                }
                if mods.shift && u != 0.0 && v != 0.0 && antes[0] != 0.0 && antes[1] != 0.0 {
                    let k = (medio[0] / antes[0]).abs().max((medio[1] / antes[1]).abs());
                    *medio = [(antes[0] * k).copysign(medio[0]), (antes[1] * k).copysign(medio[1])];
                }
                *centro = punto(ancla, *medio, *angulo, u, v);
            }
            (Geometria::Figura { centro, angulo, .. }, Asa::Giro) => {
                let ang = |q: [f32; 2]| (q[1] - centro[1]).atan2(q[0] - centro[0]);
                let mut a = *angulo + ang(p) - ang(*inicio);
                if mods.shift {
                    let paso = PI / 12.0;
                    a = (a / paso).round() * paso;
                } else if iman {
                    a = iman::angulo(a);
                }
                *angulo = a;
            }
            (Geometria::Linea { .. }, _) => {}
        }
        f.geo = g;
    }

    /// Al soltar el boton. Un clic sin arrastrar no deja figura.
    pub fn soltar_figura(&mut self) {
        let creada = matches!(self.accion, Some(Accion::Figura { asa: Asa::Crear, .. }));
        self.accion = None;
        let diminuta = self.figura.as_ref().is_some_and(|f| match f.geo {
            Geometria::Figura { medio, .. } => medio.iter().all(|m| m.abs() < 1.0),
            Geometria::Linea { puntos, .. } => (puntos[3][0] - puntos[0][0]).hypot(puntos[3][1] - puntos[0][1]) < 1.0,
        });
        if creada && diminuta {
            self.descartar_figura();
        }
    }

    /// Redibuja la figura si cambiaron las opciones, los colores o la geometria. Si se cambio
    /// de herramienta, la fija.
    pub fn actualizar_figura(&mut self, ent: &Entorno) {
        let Some(f) = &mut self.figura else { return };
        if f.herramienta != ent.herramienta {
            return self.fijar_figura();
        }
        aplicar_opciones(&mut f.geo, ent.op);
        f.estilo = estilo(ent, f.secundario);
        self.redibujar_figura();
    }

    fn redibujar_figura(&mut self) {
        let Some(f) = &mut self.figura else { return };
        if f.dibujado != Some((f.geo, f.estilo)) {
            f.dibujado = Some((f.geo, f.estilo));
            let sel = self.doc.seleccion.clone();
            formas::dibujar(self.doc.capa_mut(), &f.base, sel.as_deref(), &f.geo, &f.estilo);
        }
    }

    /// Deja la figura en la capa y la anota en el historial.
    pub fn fijar_figura(&mut self) {
        self.redibujar_figura();
        let Some(f) = self.figura.take() else { return };
        if matches!(self.accion, Some(Accion::Figura { .. })) {
            self.accion = None;
        }
        // Fuera del lienzo o de la seleccion no cambia nada.
        if !self.doc.capa().bloques.iter().zip(&f.base.bloques).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)) {
            self.registrar(nombre(&f.geo));
        }
    }

    /// Quita la figura sin fijar (Esc o deshacer). `false` si no habia.
    pub fn descartar_figura(&mut self) -> bool {
        let Some(f) = self.figura.take() else { return false };
        self.doc.capa_mut().bloques = f.base.bloques;
        self.accion = None;
        true
    }

    pub fn flechas_figura(&mut self, ui: &Ui) {
        let Some(f) = &mut self.figura else { return };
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
            match &mut f.geo {
                Geometria::Figura { centro, .. } => *centro = suma(*centro, d),
                Geometria::Linea { puntos, .. } => puntos.iter_mut().for_each(|p| *p = suma(*p, d)),
            }
        }
    }

    /// Posiciones en pantalla de los tiradores de la figura.
    fn asas(&self) -> Vec<(Asa, Pos2)> {
        let Some(f) = &self.figura else { return vec![] };
        match f.geo {
            Geometria::Figura { centro, medio, angulo, .. } => {
                let en = |u, v| self.vista.a_pantalla(punto(centro, medio, angulo, u, v));
                let mut v: Vec<_> = TIRADORES.iter().map(|&(u, w)| (Asa::Tirador(u, w), en(u, w))).collect();
                let (arriba, c) = (v[1].1, self.vista.a_pantalla(centro));
                let d = arriba - c;
                let d = if d.length() > 0.1 { d.normalized() } else { vec2(0.0, -1.0) };
                v.push((Asa::Giro, arriba + d * 24.0));
                v
            }
            Geometria::Linea { .. } => vec![],
        }
    }

    /// Que se agarraria en `pos`; `None` es fuera de la figura.
    fn que_asa(&self, pos: Pos2) -> Option<Asa> {
        let f = self.figura.as_ref()?;
        let cerca = self.asas().into_iter().filter(|a| a.1.distance(pos) < 9.0);
        if let Some(a) = cerca.min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos))) {
            return Some(a.0);
        }
        let p = self.vista.a_imagen(pos);
        let margen = 4.0 / self.vista.escala();
        match f.geo {
            Geometria::Figura { centro, medio, angulo, .. } => {
                let q = girado(resta(p, centro), -angulo);
                let m = margen.max(f.estilo.grosor / 2.0);
                (q[0].abs() <= medio[0].abs() + m && q[1].abs() <= medio[1].abs() + m).then_some(Asa::Cuerpo)
            }
            Geometria::Linea { .. } => None,
        }
    }

    /// Cuadro y tiradores de la figura sin fijar.
    pub fn marco_figura(&self, p: &Painter, acento: Color32) {
        let asas = self.asas();
        let doble = |puntos: Vec<Pos2>| {
            p.add(Shape::line(puntos.clone(), Stroke::new(3.0, Color32::from_black_alpha(140))));
            p.add(Shape::line(puntos, Stroke::new(1.0, Color32::WHITE)));
        };
        if let Some(Geometria::Figura { .. }) = self.figura.as_ref().map(|f| f.geo) {
            doble([0, 2, 4, 6, 0].iter().map(|&i| asas[i].1).collect());
            doble(vec![asas[1].1, asas[8].1]);
        }
        for (a, c) in asas {
            if a == Asa::Giro {
                p.circle(c, 5.0, Color32::WHITE, Stroke::new(1.5, acento));
            } else {
                let r = Rect::from_center_size(c, vec2(8.0, 8.0));
                p.rect(r, 1.5, Color32::WHITE, Stroke::new(1.5, acento), StrokeKind::Inside);
            }
        }
    }

    /// Cursor segun lo que hay debajo, con la herramienta de figuras.
    pub fn cursor_figura(&self, pos: Pos2) -> CursorIcon {
        let asa = match &self.accion {
            Some(Accion::Figura { asa, .. }) => Some(*asa),
            _ => self.que_asa(pos),
        };
        match asa {
            Some(Asa::Cuerpo) => CursorIcon::Move,
            Some(Asa::Giro) => CursorIcon::Alias,
            Some(Asa::Tirador(0.0, _)) => CursorIcon::ResizeVertical,
            Some(Asa::Tirador(_, 0.0)) => CursorIcon::ResizeHorizontal,
            Some(Asa::Tirador(u, v)) if u == v => CursorIcon::ResizeNwSe,
            Some(Asa::Tirador(..)) => CursorIcon::ResizeNeSw,
            _ => CursorIcon::Crosshair,
        }
    }
}

// ---- Barra de opciones ----

/// Dibuja el contorno de una figura dentro de `r`.
pub fn icono(p: &Painter, r: Rect, tipo: TipoFigura, color: Color32) {
    let k = r.width() / 20.0;
    let medio = if tipo == TipoFigura::Tilde { [8.0, 6.5] } else { [8.0, 7.0] };
    let v = tipo.contorno(medio, 3.5, 5, false);
    let mut v: Vec<Pos2> = v.iter().map(|q| r.center() + vec2(q[0], q[1]) * k).collect();
    v.push(v[0]);
    p.add(Shape::line(v, Stroke::new(1.4 * k.max(0.8), color)));
}

/// Boton con la figura elegida que abre una cuadricula con todas.
fn selector(ui: &mut Ui, elegida: &mut TipoFigura) {
    let (r, resp) = ui.allocate_exact_size(vec2(196.0, 24.0), egui::Sense::click());
    let n = format!("Figura: {}", elegida.nombre());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    let v = ui.style().interact(&resp);
    ui.painter().rect_filled(r, 3.0, v.weak_bg_fill);
    let c = v.fg_stroke.color;
    icono(ui.painter(), Rect::from_center_size(r.left_center() + vec2(15.0, 0.0), vec2(18.0, 18.0)), *elegida, c);
    let fuente = egui::FontId::proportional(13.5);
    ui.painter().text(r.left_center() + vec2(30.0, 0.0), egui::Align2::LEFT_CENTER, elegida.nombre(), fuente, c);
    let q = r.right_center() - vec2(11.0, 0.0);
    let flecha = vec![q + vec2(-3.5, -2.0), q + vec2(0.0, 2.0), q + vec2(3.5, -2.0)];
    ui.painter().add(Shape::line(flecha, Stroke::new(1.4, c)));
    egui::Popup::menu(&resp).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        for fila in TipoFigura::TODAS.chunks(4) {
            ui.horizontal(|ui| {
                for &t in fila {
                    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::click());
                    let es = t == *elegida;
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, es, t.nombre()));
                    let v = ui.style().interact_selectable(&resp, es);
                    if es || resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, if es { crate::app::ACENTO } else { v.weak_bg_fill });
                    }
                    let c = if es { Color32::WHITE } else { v.fg_stroke.color };
                    icono(ui.painter(), r.shrink(6.0), t, c);
                    if resp.on_hover_text(t.nombre()).clicked() {
                        *elegida = t;
                        ui.close();
                    }
                }
            });
        }
    });
}

fn grosor(ui: &mut Ui, v: &mut f32) {
    let l = ui.label("Grosor");
    ui.add(Slider::new(v, 1.0..=500.0).logarithmic(true).fixed_decimals(0).suffix(" px")).labelled_by(l.id);
}

fn lista<T: Copy + PartialEq>(ui: &mut Ui, nombre: &str, v: &mut T, todos: &[T], texto: fn(T) -> &'static str) {
    let l = ui.label(nombre);
    let c = egui::ComboBox::from_id_salt(nombre).selected_text(texto(*v)).width(92.0);
    let r = c.show_ui(ui, |ui| {
        for &t in todos {
            ui.selectable_value(v, t, texto(t));
        }
    });
    r.response.labelled_by(l.id);
}

pub fn opciones(ui: &mut Ui, op: &mut Opciones) {
    selector(ui, &mut op.figura);
    ui.separator();
    for (n, b, r) in [("Borde", true, false), ("Relleno", false, true), ("Borde y relleno", true, true)] {
        if ui.selectable_label((op.con_borde, op.con_relleno) == (b, r), n).clicked() {
            (op.con_borde, op.con_relleno) = (b, r);
        }
    }
    ui.separator();
    if op.con_borde {
        grosor(ui, &mut op.diametro);
        lista(ui, "Trazo", &mut op.patron, &Patron::TODOS, Patron::nombre);
    }
    match op.figura {
        TipoFigura::Redondeado | TipoFigura::Bocadillo => {
            let l = ui.label("Radio");
            ui.add(Slider::new(&mut op.radio, 1.0..=500.0).logarithmic(true).fixed_decimals(0).suffix(" px"))
                .labelled_by(l.id);
        }
        TipoFigura::Estrella => {
            let l = ui.label("Puntas");
            ui.add(egui::DragValue::new(&mut op.puntas).range(3..=24).speed(0.1)).labelled_by(l.id);
        }
        _ => {}
    }
    ui.checkbox(&mut op.suavizado, "Suavizar borde");
}
