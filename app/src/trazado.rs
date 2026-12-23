//! Figuras y lineas: mientras no se fijan se pueden mover, estirar y girar, y siempre se vuelven a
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
    /// Uno de los cuatro puntos de la linea: extremos y curva.
    Punto(usize),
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
    let (mut a, b) = if secundario { (ent.secundario, ent.primario) } else { (ent.primario, ent.secundario) };
    if ent.herramienta == Herramienta::Linea {
        a[3] = (a[3] as f32 * op.opacidad / 100.0).round() as u8;
        return Estilo {
            borde: Some(a),
            relleno: None,
            grosor: op.diametro,
            patron: op.patron,
            suavizado: op.suavizado,
        };
    }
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
    match g {
        Geometria::Figura { tipo, radio, puntas, .. } => (*tipo, *radio, *puntas) = (op.figura, op.radio, op.puntas),
        Geometria::Linea { flechas, .. } => *flechas = op.flechas,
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

/// Los extremos de una linea de grosor impar van en el centro del pixel, para que salga nitida.
fn extremo(p: [f32; 2], grosor: f32) -> [f32; 2] {
    if grosor.round() as i32 % 2 == 1 { p.map(|v| v.floor() + 0.5) } else { p.map(f32::round) }
}

/// `b` llevado a un multiplo de 15 grados visto desde `a`.
pub fn angulo_fijo(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let d = resta(b, a);
    let paso = PI / 12.0;
    let t = (d[1].atan2(d[0]) / paso).round() * paso;
    suma(a, girado([d[0].hypot(d[1]), 0.0], t))
}

/// Si los puntos del medio estan a los tercios.
fn es_recta(p: &[[f32; 2]; 4]) -> bool {
    (1..3).all(|i| (0..2).all(|j| (p[0][j] + (p[3][j] - p[0][j]) * i as f32 / 3.0 - p[i][j]).abs() < 0.5))
}

fn distancia_segmento(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (v, q) = (resta(b, a), resta(p, a));
    let t = ((q[0] * v[0] + q[1] * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(1e-6)).clamp(0.0, 1.0);
    (q[0] - t * v[0]).hypot(q[1] - t * v[1])
}

/// Pega la caja que ocupan `puntos` (bordes o centro) a las lineas del lienzo, moviendolos.
fn pegar_caja(puntos: &[[f32; 2]], tam: [usize; 2], margen: f32, ejes: [bool; 2]) -> ([f32; 2], Guias) {
    let caja = formas::limites(puntos);
    let (mut d, mut guias) = ([0.0; 2], [None; 2]);
    for i in 0..2 {
        let [a, b] = caja[i];
        if ejes[i]
            && let Some((c, l)) = iman::cercano(&[a, (a + b) / 2.0, b], &iman::lineas(tam[i]), margen)
        {
            (d[i], guias[i]) = (c, Some(l));
        }
    }
    (d, guias)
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
                let geo = if ent.herramienta == Herramienta::Linea {
                    let a = extremo(p, ent.op.diametro);
                    Geometria::recta(a, a, ent.op.flechas)
                } else {
                    Geometria::Figura {
                        tipo: ent.op.figura,
                        centro: p.map(f32::round),
                        medio: [0.0; 2],
                        angulo: 0.0,
                        radio: ent.op.radio,
                        puntas: ent.op.puntas,
                        vertical: false,
                    }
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
                    let (c, lineas) = pegar_caja(&esquinas, tam, margen, ejes);
                    (*centro, *guias) = (suma(*centro, c), lineas);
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
            (Geometria::Linea { puntos, .. }, Asa::Crear | Asa::Punto(0 | 3)) => {
                let (i, fijo) = if *asa == Asa::Punto(0) { (0, puntos[3]) } else { (3, puntos[0]) };
                let mut q = if *asa == Asa::Crear { p } else { suma(puntos[i], d) };
                let recta = *asa == Asa::Crear || es_recta(puntos);
                let fijo = if *asa == Asa::Crear {
                    let a = if iman { pegar(*inicio, tam, margen).0 } else { *inicio };
                    extremo(a, ent.op.diametro)
                } else {
                    fijo
                };
                if mods.shift {
                    q = angulo_fijo(fijo, q);
                } else {
                    if iman {
                        (q, *guias) = pegar(q, tam, margen);
                    }
                    q = extremo(q, ent.op.diametro);
                }
                if *asa == Asa::Crear {
                    puntos[0] = fijo;
                }
                puntos[i] = q;
                if recta {
                    let Geometria::Linea { puntos: nuevos, .. } = Geometria::recta(puntos[0], puntos[3], [false; 2])
                    else {
                        unreachable!()
                    };
                    *puntos = nuevos;
                }
            }
            (Geometria::Linea { puntos, .. }, Asa::Punto(i)) => puntos[i] = suma(puntos[i], d),
            (Geometria::Linea { puntos, .. }, Asa::Cuerpo) => {
                let mut d = d.map(f32::round);
                if mods.shift {
                    d[if d[0].abs() < d[1].abs() { 0 } else { 1 }] = 0.0;
                }
                puntos.iter_mut().for_each(|q| *q = suma(*q, d));
                if iman && d != [0.0; 2] {
                    let (c, lineas) = pegar_caja(puntos, tam, margen, [true; 2]);
                    puntos.iter_mut().for_each(|q| *q = suma(*q, c));
                    *guias = lineas;
                }
            }
            (Geometria::Linea { puntos, .. }, Asa::Giro) => {
                let caja = formas::limites(puntos);
                let c = [(caja[0][0] + caja[0][1]) / 2.0, (caja[1][0] + caja[1][1]) / 2.0];
                let ang = |q: [f32; 2]| (q[1] - c[1]).atan2(q[0] - c[0]);
                let mut giro = ang(p) - ang(*inicio);
                // El iman va sobre el angulo de la recta entre los extremos.
                let base = (puntos[3][1] - puntos[0][1]).atan2(puntos[3][0] - puntos[0][0]);
                if mods.shift {
                    let paso = PI / 12.0;
                    giro = ((base + giro) / paso).round() * paso - base;
                } else if iman {
                    giro = iman::angulo(base + giro) - base;
                }
                puntos.iter_mut().for_each(|q| *q = suma(c, girado(resta(*q, c), giro)));
            }
            _ => {}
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
            Geometria::Linea { puntos, .. } => {
                let mut v: Vec<_> =
                    puntos.iter().enumerate().map(|(i, &p)| (Asa::Punto(i), self.vista.a_pantalla(p))).collect();
                // El de giro sale de costado desde la mitad de la curva.
                let camino = f.geo.camino();
                let medio = if camino.len() > 2 {
                    camino[camino.len() / 2]
                } else {
                    [(puntos[0][0] + puntos[3][0]) / 2.0, (puntos[0][1] + puntos[3][1]) / 2.0]
                };
                let d = v[3].1 - v[0].1;
                let n = if d.length() > 0.1 { vec2(d.y, -d.x).normalized() } else { vec2(0.0, -1.0) };
                v.push((Asa::Giro, self.vista.a_pantalla(medio) + n * 24.0));
                v
            }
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
            Geometria::Linea { .. } => {
                let m = (margen * 1.5).max(f.estilo.grosor / 2.0);
                let camino = f.geo.camino();
                camino.windows(2).any(|w| distancia_segmento(p, w[0], w[1]) <= m).then_some(Asa::Cuerpo)
            }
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
            if matches!(a, Asa::Punto(1 | 2)) {
                p.circle(c, 4.0, acento, Stroke::new(1.5, Color32::WHITE));
            } else if a == Asa::Giro {
                p.circle(c, 5.0, Color32::WHITE, Stroke::new(1.5, acento));
            } else {
                let r = Rect::from_center_size(c, vec2(8.0, 8.0));
                p.rect(r, 1.5, Color32::WHITE, Stroke::new(1.5, acento), StrokeKind::Inside);
            }
        }
    }

    /// Angulo que se muestra mientras se gira.
    pub fn angulo_figura(&self) -> Option<f32> {
        let Some(Accion::Figura { asa: Asa::Giro, .. }) = self.accion else { return None };
        Some(match self.figura.as_ref()?.geo {
            Geometria::Figura { angulo, .. } => angulo,
            Geometria::Linea { puntos: p, .. } => (p[3][1] - p[0][1]).atan2(p[3][0] - p[0][0]),
        })
    }

    /// Cursor segun lo que hay debajo, con la herramienta de figuras.
    pub fn cursor_figura(&self, pos: Pos2) -> CursorIcon {
        let asa = match &self.accion {
            Some(Accion::Figura { asa, .. }) => Some(*asa),
            _ => self.que_asa(pos),
        };
        match asa {
            Some(Asa::Cuerpo | Asa::Punto(_)) => CursorIcon::Move,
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

fn punta(flecha: bool) -> &'static str {
    if flecha { "Flecha" } else { "Sin punta" }
}

pub fn opciones_linea(ui: &mut Ui, op: &mut Opciones) {
    grosor(ui, &mut op.diametro);
    let l = ui.label("Opacidad");
    ui.add(Slider::new(&mut op.opacidad, 1.0..=100.0).fixed_decimals(0).suffix(" %")).labelled_by(l.id);
    ui.separator();
    lista(ui, "Trazo", &mut op.patron, &Patron::TODOS, Patron::nombre);
    lista(ui, "Inicio", &mut op.flechas[0], &[false, true], punta);
    lista(ui, "Fin", &mut op.flechas[1], &[false, true], punta);
    ui.checkbox(&mut op.suavizado, "Suavizar borde");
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
