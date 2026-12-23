//! Figuras y lineas: se describen con su geometria y se dibujan siempre desde ella, sobre `base`.
//! El borde se arma con poligonos (tramos, uniones y puntas) y todo se rellena por cobertura.
use crate::mezcla::{con_alfa, interpolar, sobre};
use crate::{Area, Bloque, Capa, LADO, Mascara, Mezcla, Px};
use rayon::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

type Punto = [f32; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TipoFigura {
    #[default]
    Rectangulo,
    Redondeado,
    Elipse,
    Triangulo,
    TrianguloRectangulo,
    Rombo,
    Pentagono,
    Hexagono,
    Estrella,
    Flecha,
    Bocadillo,
    BocadilloOvalado,
    Corazon,
    Tilde,
    Cruz,
    Mas,
}

impl TipoFigura {
    pub const TODAS: [TipoFigura; 16] = {
        use TipoFigura::*;
        [
            Rectangulo,
            Redondeado,
            Elipse,
            Triangulo,
            TrianguloRectangulo,
            Rombo,
            Pentagono,
            Hexagono,
            Estrella,
            Flecha,
            Bocadillo,
            BocadilloOvalado,
            Corazon,
            Tilde,
            Cruz,
            Mas,
        ]
    };

    pub fn nombre(self) -> &'static str {
        use TipoFigura::*;
        match self {
            Rectangulo => "Rectángulo",
            Redondeado => "Rectángulo redondeado",
            Elipse => "Elipse",
            Triangulo => "Triángulo",
            TrianguloRectangulo => "Triángulo rectángulo",
            Rombo => "Rombo",
            Pentagono => "Pentágono",
            Hexagono => "Hexágono",
            Estrella => "Estrella",
            Flecha => "Flecha",
            Bocadillo => "Bocadillo",
            BocadilloOvalado => "Bocadillo ovalado",
            Corazon => "Corazón",
            Tilde => "Tilde",
            Cruz => "Cruz",
            Mas => "Más",
        }
    }

    /// Ancho sobre alto con el que la figura se ve regular (lo que mantiene Mayus).
    pub fn proporcion(self, puntas: u32) -> f32 {
        let regular = |n: u32, radio: f32| {
            let [x, y] = limites(&estrella(n, radio));
            (x[1] - x[0]) / (y[1] - y[0])
        };
        match self {
            TipoFigura::Pentagono => regular(5, 1.0),
            TipoFigura::Hexagono => 2.0 / 3f32.sqrt(),
            TipoFigura::Estrella => regular(puntas, interior(puntas)),
            TipoFigura::Triangulo => 2.0 / 3f32.sqrt(),
            _ => 1.0,
        }
    }

    /// Contorno cerrado, centrado en el origen, con `medio` de semiancho y semialto (con signo:
    /// en negativo la figura queda reflejada). `vertical` solo cambia la flecha, que apunta
    /// hacia el lado de `medio` en ese eje.
    pub fn contorno(self, medio: Punto, radio: f32, puntas: u32, vertical: bool) -> Vec<Punto> {
        use TipoFigura::*;
        let [mx, my] = medio;
        // De la caja de -1 a 1 a la medida pedida.
        let escalar = |v: &[Punto]| v.iter().map(|p| [p[0] * mx, p[1] * my]).collect::<Vec<_>>();
        match self {
            Rectangulo => escalar(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]),
            Redondeado => redondeado([-mx.abs(), -my.abs(), mx.abs(), my.abs()], radio),
            Elipse => arco([0.0; 2], [mx.abs(), my.abs()], 0.0, TAU),
            Triangulo => escalar(&[[0.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]),
            TrianguloRectangulo => escalar(&[[-1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]),
            Rombo => escalar(&[[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]]),
            Pentagono => escalar(&encajar(estrella(5, 1.0))),
            Hexagono => escalar(&[[-1.0, 0.0], [-0.5, -1.0], [0.5, -1.0], [1.0, 0.0], [0.5, 1.0], [-0.5, 1.0]]),
            Estrella => escalar(&encajar(estrella(puntas, interior(puntas)))),
            Flecha => {
                let v = [[-1.0, -0.4], [0.1, -0.4], [0.1, -1.0], [1.0, 0.0], [0.1, 1.0], [0.1, 0.4], [-1.0, 0.4]];
                // Apunta a la derecha; `medio` negativo la refleja.
                if vertical { escalar(&v.map(|p| [p[1], p[0]])) } else { escalar(&v) }
            }
            Bocadillo => {
                // Cuerpo arriba y la cola hacia abajo a la izquierda.
                let fondo = 0.55;
                let r = radio.min(mx.abs()).min(my.abs() * 0.7);
                let mut v =
                    redondeado([-mx.abs(), -my.abs(), mx.abs(), my.abs() * fondo], r.max(mx.abs().min(my.abs()) * 0.2));
                // El lado de abajo va entre la esquina derecha y la izquierda.
                let base = my.abs() * fondo;
                let i = (1..v.len())
                    .find(|&i| (v[i - 1][1] - base).abs() < 0.01 && (v[i][1] - base).abs() < 0.01)
                    .unwrap_or(v.len());
                let cola = [[-0.2, fondo], [-0.65, 1.0], [-0.55, fondo]].map(|p| [p[0] * mx.abs(), p[1] * my.abs()]);
                v.splice(i..i, cola);
                reflejar(v, medio)
            }
            BocadilloOvalado => {
                let (rx, ry, cy) = (mx.abs(), my.abs() * 0.8, -my.abs() * 0.2);
                // El ovalo completo salvo el hueco de la cola, abajo a la izquierda (y hacia abajo).
                let (a, b) = (125f32.to_radians(), 105f32.to_radians());
                let mut v = arco([0.0, cy], [rx, ry], a, b + TAU);
                v.push([-0.7 * rx, my.abs()]);
                reflejar(v, medio)
            }
            Corazon => {
                let tramos: [[Punto; 4]; 4] = [
                    [[0.0, -0.55], [0.15, -1.15], [1.0, -1.15], [1.0, -0.4]],
                    [[1.0, -0.4], [1.0, 0.15], [0.4, 0.55], [0.0, 1.0]],
                    [[0.0, 1.0], [-0.4, 0.55], [-1.0, 0.15], [-1.0, -0.4]],
                    [[-1.0, -0.4], [-1.0, -1.15], [-0.15, -1.15], [0.0, -0.55]],
                ];
                let pasos = ((mx.abs().max(my.abs())).sqrt() * 3.0).clamp(12.0, 120.0) as usize;
                let mut v: Vec<Punto> = vec![];
                for t in tramos {
                    v.extend((0..pasos).map(|i| bezier(t, i as f32 / pasos as f32)));
                }
                // La curva no llega a -1 arriba: se estira hasta llenar la caja.
                escalar(&encajar(v))
            }
            Tilde => escalar(&[[-1.0, 0.1], [-0.65, -0.25], [-0.3, 0.1], [0.65, -1.0], [1.0, -0.65], [-0.3, 1.0]]),
            Cruz => {
                let (a, b) = (0.34, 1.0 - 0.34);
                escalar(&[
                    [-b, -1.0],
                    [0.0, -a],
                    [b, -1.0],
                    [1.0, -b],
                    [a, 0.0],
                    [1.0, b],
                    [b, 1.0],
                    [0.0, a],
                    [-b, 1.0],
                    [-1.0, b],
                    [-a, 0.0],
                    [-1.0, -b],
                ])
            }
            Mas => {
                let a = 0.32;
                escalar(&[
                    [-a, -1.0],
                    [a, -1.0],
                    [a, -a],
                    [1.0, -a],
                    [1.0, a],
                    [a, a],
                    [a, 1.0],
                    [-a, 1.0],
                    [-a, a],
                    [-1.0, a],
                    [-1.0, -a],
                    [-a, -a],
                ])
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Patron {
    #[default]
    Continuo,
    Rayas,
    Puntos,
}

impl Patron {
    pub const TODOS: [Patron; 3] = [Patron::Continuo, Patron::Rayas, Patron::Puntos];

    pub fn nombre(self) -> &'static str {
        match self {
            Patron::Continuo => "Continuo",
            Patron::Rayas => "Rayas",
            Patron::Puntos => "Puntos",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Estilo {
    pub borde: Option<Px>,
    pub relleno: Option<Px>,
    pub grosor: f32,
    pub patron: Patron,
    pub suavizado: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Geometria {
    Figura {
        tipo: TipoFigura,
        centro: Punto,
        /// Semiancho y semialto antes de girar; en negativo refleja.
        medio: Punto,
        /// Radianes.
        angulo: f32,
        /// Radio de las esquinas redondeadas, en pixeles.
        radio: f32,
        puntas: u32,
        /// La flecha apunta arriba o abajo y no a los lados.
        vertical: bool,
    },
    /// Curva que pasa por los cuatro puntos (con los del medio a los tercios es una recta).
    Linea {
        puntos: [Punto; 4],
        /// Punta de flecha al principio y al final.
        flechas: [bool; 2],
    },
}

impl Geometria {
    pub fn recta(a: Punto, b: Punto, flechas: [bool; 2]) -> Self {
        let en = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        Geometria::Linea { puntos: [a, en(1.0 / 3.0), en(2.0 / 3.0), b], flechas }
    }

    /// Los puntos del contorno (o de la linea) en coordenadas del lienzo.
    pub fn camino(&self) -> Vec<Punto> {
        match *self {
            Geometria::Figura { tipo, centro, medio, angulo, radio, puntas, vertical } => {
                let (s, c) = angulo.sin_cos();
                let mut v = tipo.contorno(medio, radio, puntas, vertical);
                for p in &mut v {
                    *p = [centro[0] + p[0] * c - p[1] * s, centro[1] + p[0] * s + p[1] * c];
                }
                v
            }
            Geometria::Linea { puntos, .. } => curva(puntos),
        }
    }
}

/// El cubico que pasa por los cuatro puntos en t = 0, 1/3, 2/3 y 1, aplanado.
fn curva(p: [Punto; 4]) -> Vec<Punto> {
    let mezclar = |k: [f32; 4]| [0, 1].map(|i| (0..4).map(|j| p[j][i] * k[j]).sum::<f32>() / 6.0);
    let b = [p[0], mezclar([-5.0, 18.0, -9.0, 2.0]), mezclar([2.0, -9.0, 18.0, -5.0]), p[3]];
    let largo: f32 = b.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
    let desvio = [1, 2].map(|k| distancia_recta(b[k], b[0], b[3])).into_iter().fold(0.0, f32::max);
    let n = if desvio < 0.05 { 1 } else { (largo / 4.0).clamp(16.0, 600.0) as usize };
    (0..=n).map(|i| bezier(b, i as f32 / n as f32)).collect()
}

fn distancia_recta(p: Punto, a: Punto, b: Punto) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]).max(1e-6);
    ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / l
}

fn bezier(p: [Punto; 4], t: f32) -> Punto {
    let u = 1.0 - t;
    let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    [0, 1].map(|i| (0..4).map(|j| p[j][i] * k[j]).sum())
}

/// Arco de elipse, con error de menos de una decima de pixel.
fn arco(c: Punto, r: Punto, desde: f32, hasta: f32) -> Vec<Punto> {
    let vuelta = (PI * (2.0 * r[0].max(r[1]).max(1.0) / 0.4).sqrt()).clamp(16.0, 1600.0);
    // Multiplo de 4, para que los cuatro cuadrantes salgan iguales.
    let vuelta = (vuelta / 4.0).ceil() * 4.0;
    // El margen evita que un cuarto exacto redondee hacia arriba en unas esquinas y en otras no.
    let n = ((hasta - desde).abs() / TAU * vuelta - 0.01).ceil().max(1.0) as usize;
    let cerrado = (hasta - desde - TAU).abs() < 1e-4;
    let punto = |i: usize| {
        let t = desde + (hasta - desde) * i as f32 / n as f32;
        [c[0] + r[0] * t.cos(), c[1] + r[1] * t.sin()]
    };
    (0..if cerrado { n } else { n + 1 }).map(punto).collect()
}

fn redondeado([x0, y0, x1, y1]: [f32; 4], radio: f32) -> Vec<Punto> {
    let r = radio.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    if r < 0.5 {
        return vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    }
    let esquina = |cx: f32, cy: f32, k: f32| arco([cx, cy], [r, r], k * FRAC_PI_2, (k + 1.0) * FRAC_PI_2);
    [
        esquina(x1 - r, y0 + r, 3.0),
        esquina(x1 - r, y1 - r, 0.0),
        esquina(x0 + r, y1 - r, 1.0),
        esquina(x0 + r, y0 + r, 2.0),
    ]
    .concat()
}

fn reflejar(mut v: Vec<Punto>, medio: Punto) -> Vec<Punto> {
    let s = medio.map(|m| if m < 0.0 { -1.0 } else { 1.0 });
    v.iter_mut().for_each(|p| *p = [p[0] * s[0], p[1] * s[1]]);
    v
}

/// Radio interior de una estrella de `n` puntas, con los lados alineados de dos en dos.
fn interior(n: u32) -> f32 {
    if n < 5 { 0.4 } else { (TAU / n as f32).cos() / (PI / n as f32).cos() }
}

/// `n` puntas sobre el circulo de radio 1, empezando arriba; con `radio` 1 es un poligono.
fn estrella(n: u32, radio: f32) -> Vec<Punto> {
    let n = n.max(3);
    let paso = if radio >= 1.0 { 1 } else { 2 };
    (0..n * paso)
        .map(|i| {
            let t = i as f32 / (n * paso) as f32 * TAU - FRAC_PI_2;
            let r = if i % paso == 0 { 1.0 } else { radio };
            [r * t.cos(), r * t.sin()]
        })
        .collect()
}

pub fn limites(v: &[Punto]) -> [Punto; 2] {
    [0, 1].map(|i| v.iter().fold([f32::MAX, f32::MIN], |a, p| [a[0].min(p[i]), a[1].max(p[i])]))
}

/// Estira los puntos hasta que ocupen justo de -1 a 1.
fn encajar(mut v: Vec<Punto>) -> Vec<Punto> {
    let l = limites(&v);
    for p in &mut v {
        *p = [0, 1].map(|i| (p[i] - l[i][0]) / (l[i][1] - l[i][0]) * 2.0 - 1.0);
    }
    v
}

// ---- Trazado del borde ----

/// Lados de poligonos; todos giran en el mismo sentido, asi que lo que se solapa no se resta.
#[derive(Default)]
struct Lados(Vec<Lado>);

/// De arriba hacia abajo, con el sentido que tenia.
#[derive(Clone, Copy)]
struct Lado {
    a: Punto,
    b: Punto,
    giro: i32,
}

impl Lados {
    fn agregar(&mut self, a: Punto, b: Punto) {
        match a[1].total_cmp(&b[1]) {
            std::cmp::Ordering::Less => self.0.push(Lado { a, b, giro: 1 }),
            std::cmp::Ordering::Greater => self.0.push(Lado { a: b, b: a, giro: -1 }),
            std::cmp::Ordering::Equal => {}
        }
    }

    fn contorno(&mut self, p: &[Punto]) {
        for i in 0..p.len() {
            self.agregar(p[i], p[(i + 1) % p.len()]);
        }
    }

    /// Un trozo del borde, orientado siempre igual.
    fn pieza(&mut self, p: &[Punto]) {
        let area: f32 = (0..p.len()).map(|i| cruz(p[i], p[(i + 1) % p.len()])).sum();
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if area >= 0.0 { self.agregar(a, b) } else { self.agregar(b, a) }
        }
    }

    fn caja(&self) -> Area {
        let mut l = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for s in &self.0 {
            l = [l[0].min(s.a[0].min(s.b[0])), l[1].min(s.a[1]), l[2].max(s.a[0].max(s.b[0])), l[3].max(s.b[1])];
        }
        if self.0.is_empty() {
            return Area::default();
        }
        Area::new(l[0].floor() as i32, l[1].floor() as i32, l[2].ceil() as i32, l[3].ceil() as i32)
    }
}

fn cruz(a: Punto, b: Punto) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn menos(a: Punto, b: Punto) -> Punto {
    [a[0] - b[0], a[1] - b[1]]
}

fn mas(a: Punto, b: Punto, k: f32) -> Punto {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

fn largo(a: Punto) -> f32 {
    a[0].hypot(a[1])
}

fn sin_repetidos(p: &[Punto], cerrado: bool) -> Vec<Punto> {
    let mut v: Vec<Punto> = vec![];
    for &q in p {
        if v.last().is_none_or(|&u| largo(menos(q, u)) > 0.01) {
            v.push(q);
        }
    }
    if cerrado && v.len() > 1 && largo(menos(v[0], v[v.len() - 1])) <= 0.01 {
        v.pop();
    }
    v
}

/// Grosor `2 r` alrededor de la polilinea, con uniones en punta (en bisel si es muy aguda).
/// Los extremos quedan cortados a escuadra.
fn engrosar(lados: &mut Lados, p: &[Punto], cerrado: bool, r: f32) {
    let p = sin_repetidos(p, cerrado);
    let n = p.len();
    if n < 2 {
        return;
    }
    let tramos = if cerrado { n } else { n - 1 };
    let dir = |i: usize| {
        let d = menos(p[(i + 1) % n], p[i % n]);
        let l = largo(d);
        [d[0] / l, d[1] / l]
    };
    let normal = |d: Punto| [-d[1], d[0]];
    for i in 0..tramos {
        let (a, b, m) = (p[i], p[(i + 1) % n], normal(dir(i)));
        lados.pieza(&[mas(a, m, r), mas(b, m, r), mas(b, m, -r), mas(a, m, -r)]);
    }
    for i in if cerrado { 0..n } else { 1..n - 1 } {
        let (d1, d2) = (dir(if i == 0 { n - 1 } else { i - 1 }), dir(i));
        let giro = cruz(d1, d2);
        let punto = d1[0] * d2[0] + d1[1] * d2[1];
        if giro.abs() < 1e-5 && punto > 0.0 {
            continue;
        }
        // El hueco queda del lado de fuera de la curva.
        let s = if giro > 0.0 { -r } else { r };
        let (v, n1, n2) = (p[i], normal(d1), normal(d2));
        let (a, b) = (mas(v, n1, s), mas(v, n2, s));
        // La punta mide r * sqrt(2 / (1 + punto)); hasta 8 veces el medio grosor.
        if 1.0 + punto > 2.0 / 64.0 {
            let m = mas(v, [n1[0] + n2[0], n1[1] + n2[1]], s / (1.0 + punto));
            lados.pieza(&[v, a, m, b]);
        } else {
            lados.pieza(&[v, a, b]);
        }
    }
}

fn circulo(lados: &mut Lados, c: Punto, r: f32) {
    lados.pieza(&arco(c, [r, r], 0.0, TAU));
}

/// Parte de la polilinea entre las distancias `desde` y `hasta`.
fn tramo(p: &[Punto], desde: f32, hasta: f32) -> Vec<Punto> {
    let mut v = vec![];
    let mut s = 0.0;
    for w in p.windows(2) {
        let l = largo(menos(w[1], w[0]));
        let en = |x: f32| mas(w[0], menos(w[1], w[0]), ((x - s) / l.max(1e-6)).clamp(0.0, 1.0));
        if s + l >= desde && s <= hasta {
            if v.is_empty() {
                v.push(en(desde));
            }
            v.push(en(hasta));
        }
        s += l;
        if s > hasta {
            break;
        }
    }
    v
}

fn longitud(p: &[Punto]) -> f32 {
    p.windows(2).map(|w| largo(menos(w[1], w[0]))).sum()
}

/// Los pedazos pintados de una polilinea punteada, ajustados para que quede simetrica.
pub fn rayas(p: &[Punto], cerrado: bool, grosor: f32, patron: Patron) -> Vec<Vec<Punto>> {
    let (lleno, hueco) = match patron {
        Patron::Continuo => return vec![p.to_vec()],
        Patron::Rayas => ((3.0 * grosor).max(6.0), (2.0 * grosor).max(4.0)),
        Patron::Puntos => (0.0, (2.0 * grosor).max(3.0)),
    };
    let mut p = p.to_vec();
    if cerrado && !p.is_empty() {
        p.push(p[0]);
    }
    let total = longitud(&p);
    if total < 0.01 {
        return vec![];
    }
    let periodo = lleno + hueco;
    if cerrado {
        // Un numero entero de periodos, con el primer pedazo centrado en el primer vertice.
        let n = (total / periodo).round().max(1.0);
        let (periodo, lleno) = (total / n, lleno * total / n / periodo);
        let doble = [&p[..], &p[1..]].concat();
        (0..n as usize).map(|k| total + k as f32 * periodo - lleno / 2.0).map(|a| tramo(&doble, a, a + lleno)).collect()
    } else {
        // Empieza y termina pintado.
        let n = ((total + hueco) / periodo).round().max(1.0);
        let k = total / (n * periodo - hueco).max(0.01);
        let (periodo, lleno) =
            if patron == Patron::Puntos && n < 2.0 { (total, 0.0) } else { (periodo * k, lleno * k) };
        (0..n as usize).map(|i| i as f32 * periodo).map(|a| tramo(&p, a, (a + lleno).min(total))).collect()
    }
}

/// Largo y semiancho de la punta de flecha.
pub fn medidas_punta(grosor: f32) -> [f32; 2] {
    [(3.5 * grosor).max(10.0), (1.8 * grosor).max(5.0)]
}

fn borde(geo: &Geometria, camino: &[Punto], e: &Estilo) -> Lados {
    let mut lados = Lados::default();
    let r = e.grosor.max(1.0) / 2.0;
    let (cerrado, flechas) = match *geo {
        Geometria::Figura { .. } => (true, [false; 2]),
        Geometria::Linea { flechas, .. } => (false, flechas),
    };
    let mut camino = sin_repetidos(camino, cerrado);
    if camino.len() < 2 {
        return lados;
    }
    if !cerrado {
        let total = longitud(&camino);
        let [l, ancho] = medidas_punta(e.grosor);
        let l = l.min(total);
        let mut corte = [0.0, total];
        for k in 0..2 {
            if !flechas[k] {
                continue;
            }
            // La punta se orienta con la curva a un largo de punta de distancia.
            let (punta, atras) = if k == 0 {
                (camino[0], *tramo(&camino, l, l).first().unwrap_or(&camino[camino.len() - 1]))
            } else {
                let a = total - l;
                (camino[camino.len() - 1], *tramo(&camino, a, a).first().unwrap_or(&camino[0]))
            };
            let d = menos(punta, atras);
            let m = largo(d).max(0.01);
            let d = [d[0] / m, d[1] / m];
            let base = mas(punta, d, -l);
            let n = [-d[1], d[0]];
            lados.pieza(&[punta, mas(base, n, ancho), mas(base, n, -ancho)]);
            // La linea no asoma por delante de la punta.
            corte[k] = if k == 0 { l * 0.8 } else { total - l * 0.8 };
        }
        if corte[1] <= corte[0] {
            return lados;
        }
        if flechas != [false; 2] {
            camino = tramo(&camino, corte[0], corte[1]);
        }
    }
    let pedazos = rayas(&camino, cerrado, e.grosor, e.patron);
    let entero = e.patron == Patron::Continuo;
    for v in &pedazos {
        if e.patron == Patron::Puntos {
            if let Some(&c) = v.first() {
                circulo(&mut lados, c, r);
            }
        } else {
            engrosar(&mut lados, v, cerrado && entero, r);
        }
    }
    // Extremos redondos de la linea continua, salvo donde hay flecha.
    if !cerrado && entero {
        for k in 0..2 {
            if !flechas[k] {
                circulo(&mut lados, camino[if k == 0 { 0 } else { camino.len() - 1 }], r);
            }
        }
    }
    lados
}

// ---- Relleno por cobertura ----

/// Lineas de muestreo por fila de pixeles.
const SUB: usize = 16;

/// Cobertura (0 a 255) de cada pixel de `area`, con la regla de giro distinto de cero.
/// En horizontal es exacta; en vertical promedia `SUB` lineas. Sin suavizar mira solo el centro.
fn cobertura(lados: &Lados, area: Area, suavizado: bool) -> Vec<u8> {
    let (w, h) = (area.ancho(), area.alto());
    let sub = if suavizado { SUB } else { 1 };
    let mut cortes: Vec<Vec<(f32, i32)>> = vec![vec![]; h * sub];
    let (arriba, abajo) = (area.y0 as f32, area.y1 as f32);
    for l in &lados.0 {
        if l.b[1] <= arriba || l.a[1] >= abajo {
            continue;
        }
        let pendiente = (l.b[0] - l.a[0]) / (l.b[1] - l.a[1]);
        let primera = |y: f32| (((y - arriba) * sub as f32 - 0.5).ceil().max(0.0) as usize).min(h * sub);
        for i in primera(l.a[1])..primera(l.b[1]) {
            let y = arriba + (i as f32 + 0.5) / sub as f32;
            cortes[i].push((l.a[0] + (y - l.a[1]) * pendiente - area.x0 as f32, l.giro));
        }
    }
    let mut salida = vec![0; w * h];
    let (mut parcial, mut corrido) = (vec![0f32; w + 1], vec![0f32; w + 1]);
    let peso = 1.0 / sub as f32;
    for (fila, lineas) in salida.chunks_mut(w).zip(cortes.chunks_mut(sub)) {
        if lineas.iter().all(|l| l.is_empty()) {
            continue;
        }
        parcial.fill(0.0);
        corrido.fill(0.0);
        for linea in lineas {
            linea.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let (mut giro, mut desde) = (0, 0.0);
            for &(x, g) in linea.iter() {
                if giro == 0 {
                    desde = x;
                }
                giro += g;
                if giro != 0 {
                    continue;
                }
                let (mut a, mut b) = (desde.clamp(0.0, w as f32), x.clamp(0.0, w as f32));
                if !suavizado {
                    (a, b) = ((a - 0.5).ceil().max(0.0), (b - 0.5).ceil().max(0.0));
                }
                if b <= a {
                    continue;
                }
                let (i, j) = (a as usize, b as usize);
                if i == j {
                    parcial[i] += (b - a) * peso;
                } else {
                    parcial[i] += (i as f32 + 1.0 - a) * peso;
                    parcial[j] += (b - j as f32) * peso;
                    corrido[i + 1] += peso;
                    corrido[j] -= peso;
                }
            }
        }
        let mut suma = 0.0;
        for (i, v) in fila.iter_mut().enumerate() {
            suma += corrido[i];
            *v = ((suma + parcial[i]).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    salida
}

/// Deja `capa` como `base` con la figura encima. Solo escribe los bloques que la figura toca.
pub fn dibujar(capa: &mut Capa, base: &Capa, sel: Option<&Mascara>, geo: &Geometria, e: &Estilo) {
    capa.bloques.clone_from(&base.bloques);
    let mut geo = *geo;
    // Un borde de grosor impar y derecho cae entre pixeles: se corre medio para que quede nitido.
    if let Geometria::Figura { medio, angulo, .. } = &mut geo
        && e.borde.is_some()
        && e.grosor.round() as i32 % 2 == 1
        && crate::flotante::cuarto(*angulo).is_some()
    {
        *medio = medio.map(|m| (m.abs() - 0.5).max(0.0).copysign(m));
    }
    let camino = geo.camino();
    let mut relleno = Lados::default();
    if e.relleno.is_some() && matches!(geo, Geometria::Figura { .. }) {
        relleno.contorno(&camino);
    }
    let borde = if e.borde.is_some() { borde(&geo, &camino, e) } else { Lados::default() };
    let (a, b) = (relleno.caja(), borde.caja());
    let mut area = match (a.vacia(), b.vacia()) {
        (true, _) => b,
        (_, true) => a,
        _ => Area::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)),
    };
    area = area.cortar(capa.area());
    if area.vacia() {
        return;
    }
    let l = LADO as i32;
    // Por franjas de una fila de bloques, en paralelo.
    let nuevos: Vec<Vec<(usize, Arc<Bloque>)>> = (area.y0 / l..=(area.y1 - 1) / l)
        .into_par_iter()
        .map(|by| {
            let franja = Area::new(area.x0, (by * l).max(area.y0), area.x1, ((by + 1) * l).min(area.y1));
            let capas = [(&relleno, e.relleno), (&borde, e.borde)].map(|(lados, c)| {
                c.filter(|_| !lados.0.is_empty()).map(|c| (c, cobertura(lados, franja, e.suavizado)))
            });
            capa.bloques_en(franja)
                .into_iter()
                .filter_map(|i| {
                    let ab = base.area_bloque(i);
                    let z = ab.cortar(franja);
                    let desde = |y: i32| (y - franja.y0) as usize * franja.ancho() + (z.x0 - franja.x0) as usize;
                    let tocado =
                        |cob: &Vec<u8>| (z.y0..z.y1).any(|y| cob[desde(y)..][..z.ancho()].iter().any(|&v| v != 0));
                    if !capas.iter().flatten().any(|c| tocado(&c.1)) {
                        return None;
                    }
                    let mut nuevo = Box::new((*base.bloques[i]).clone());
                    for y in z.y0..z.y1 {
                        for x in z.x0..z.x1 {
                            let j = desde(y) + (x - z.x0) as usize;
                            let k = (y - ab.y0) as usize * LADO + (x - ab.x0) as usize;
                            let original = nuevo.0[k];
                            let mut p = original;
                            for (color, cob) in capas.iter().flatten() {
                                if cob[j] != 0 {
                                    p = sobre(p, con_alfa(*color, cob[j]), Mezcla::Normal);
                                }
                            }
                            if p != original
                                && let Some(s) = sel
                            {
                                p = interpolar(original, p, s.en(x, y));
                            }
                            nuevo.0[k] = p;
                        }
                    }
                    Some((i, Arc::<Bloque>::from(nuevo)))
                })
                .collect()
        })
        .collect();
    for (i, b) in nuevos.into_iter().flatten() {
        capa.bloques[i] = b;
    }
}
