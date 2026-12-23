//! Curvas y niveles: tablas de 256 entradas e histograma.
use crate::{Area, Capa, LADO, Mascara, Px};
use rayon::prelude::*;

/// Puntos que admite una curva.
pub const MAX_PUNTOS: usize = 16;

pub type Tabla = [u8; 256];
pub type Cuentas = [u32; 256];

/// Curva de tonos: puntos (entrada, salida) con la entrada creciente; el primero esta en 0 y el
/// ultimo en 255. Los huecos sin usar quedan en cero, para que la igualdad funcione.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Curva {
    p: [[u8; 2]; MAX_PUNTOS],
    n: u8,
}

impl Curva {
    pub const RECTA: Curva = {
        let mut p = [[0; 2]; MAX_PUNTOS];
        p[1] = [255, 255];
        Curva { p, n: 2 }
    };

    pub fn puntos(&self) -> &[[u8; 2]] {
        &self.p[..self.n as usize]
    }

    /// Pone un punto, reemplazando al que tenga la misma entrada. `false` si no caben mas.
    pub fn poner(&mut self, x: u8, y: u8) -> bool {
        let n = self.n as usize;
        match self.puntos().binary_search_by_key(&x, |p| p[0]) {
            Ok(i) => self.p[i][1] = y,
            Err(i) if n < MAX_PUNTOS => {
                self.p.copy_within(i..n, i + 1);
                self.p[i] = [x, y];
                self.n += 1;
            }
            Err(_) => return false,
        }
        true
    }

    /// Quita el punto con esa entrada. Los de los extremos no se pueden quitar.
    pub fn quitar(&mut self, x: u8) {
        let n = self.n as usize;
        if x != 0
            && x != 255
            && let Ok(i) = self.puntos().binary_search_by_key(&x, |p| p[0])
        {
            self.p.copy_within(i + 1..n, i);
            self.p[n - 1] = [0; 2];
            self.n -= 1;
        }
    }

    /// Valor de la curva en cada entrada. Interpolacion cubica monotona (Fritsch-Carlson):
    /// entre dos puntos nunca se sale del rango que marcan.
    pub fn muestras(&self) -> [f32; 256] {
        let p = self.puntos();
        let n = p.len();
        let (x, y) = (|i: usize| p[i][0] as f32, |i: usize| p[i][1] as f32);
        let mut d = [0f32; MAX_PUNTOS];
        for i in 0..n - 1 {
            d[i] = (y(i + 1) - y(i)) / (x(i + 1) - x(i));
        }
        let mut m = [0f32; MAX_PUNTOS];
        (m[0], m[n - 1]) = (d[0], d[n - 2]);
        for i in 1..n - 1 {
            m[i] = if d[i - 1] * d[i] > 0.0 { (d[i - 1] + d[i]) / 2.0 } else { 0.0 };
        }
        for i in 0..n - 1 {
            if d[i] == 0.0 {
                (m[i], m[i + 1]) = (0.0, 0.0);
                continue;
            }
            let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
            if a * a + b * b > 9.0 {
                let t = 3.0 / (a * a + b * b).sqrt();
                (m[i], m[i + 1]) = (t * a * d[i], t * b * d[i]);
            }
        }
        let mut i = 0;
        std::array::from_fn(|v| {
            while i < n - 2 && v as f32 > x(i + 1) {
                i += 1;
            }
            let h = x(i + 1) - x(i);
            let t = (v as f32 - x(i)) / h;
            let (t2, t3) = (t * t, t * t * t);
            let r = (2.0 * t3 - 3.0 * t2 + 1.0) * y(i)
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (3.0 * t2 - 2.0 * t3) * y(i + 1)
                + (t3 - t2) * h * m[i + 1];
            r.clamp(0.0, 255.0)
        })
    }

    pub fn tabla(&self) -> Tabla {
        self.muestras().map(|v| (v + 0.5) as u8)
    }
}

/// Sobre que actuan las curvas.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mapa {
    #[default]
    Luminosidad,
    Rgb,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Curvas {
    pub mapa: Mapa,
    pub luz: Curva,
    /// Rojo, verde y azul. Solo cuentan con `Mapa::Rgb`.
    pub canales: [Curva; 3],
}

impl Curvas {
    pub const NUEVAS: Curvas = Curvas { mapa: Mapa::Luminosidad, luz: Curva::RECTA, canales: [Curva::RECTA; 3] };

    pub fn tablas(&self) -> Tablas {
        match self.mapa {
            Mapa::Luminosidad => Tablas::Luz(self.luz.tabla()),
            Mapa::Rgb => Tablas::Canales(self.canales.map(|c| c.tabla())),
        }
    }
}

pub const GAMMA_MIN: f32 = 0.1;
pub const GAMMA_MAX: f32 = 10.0;
/// Parte de los pixeles que los niveles automaticos recortan en cada extremo.
const RECORTE: f64 = 0.005;

/// Niveles de un canal. `negro < blanco`; las salidas pueden cruzarse (invierte).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Nivel {
    pub negro: u8,
    pub blanco: u8,
    /// Mas de 1 aclara los medios tonos.
    pub gamma: f32,
    pub salida_negro: u8,
    pub salida_blanco: u8,
}

impl Nivel {
    pub const NEUTRO: Nivel = Nivel { negro: 0, blanco: 255, gamma: 1.0, salida_negro: 0, salida_blanco: 255 };

    pub fn tabla(&self) -> Tabla {
        let ancho = (self.blanco as f32 - self.negro as f32).max(1.0);
        let (a, b) = (self.salida_negro as f32, self.salida_blanco as f32);
        std::array::from_fn(|v| {
            let t = ((v as f32 - self.negro as f32) / ancho).clamp(0.0, 1.0);
            (a + t.powf(1.0 / self.gamma) * (b - a) + 0.5) as u8
        })
    }

    /// Entrada que queda a medio camino: ahi se dibuja el tirador de gamma.
    pub fn medio(&self) -> f32 {
        self.negro as f32 + 0.5f32.powf(self.gamma) * (self.blanco - self.negro) as f32
    }

    /// Lleva el tirador de gamma a la entrada `x`.
    pub fn poner_medio(&mut self, x: f32) {
        let t = (x - self.negro as f32) / (self.blanco - self.negro) as f32;
        let g = t.clamp(1e-4, 0.9999).ln() / 0.5f32.ln();
        self.gamma = ((g * 100.0).round() / 100.0).clamp(GAMMA_MIN, GAMMA_MAX);
    }

    /// Estira la entrada para que lo mas oscuro y lo mas claro de `h` lleguen a los extremos.
    /// Con un solo tono no hay nada que estirar.
    pub fn automatico(&mut self, h: &Cuentas) {
        let total: u64 = h.iter().map(|&v| v as u64).sum();
        let sobra = (total as f64 * RECORTE) as u64;
        let pasa = |suma: &mut u64, v: usize| {
            *suma += h[v] as u64;
            *suma > sobra
        };
        let (mut a, mut b) = (0, 0);
        let negro = (0..256).find(|&v| pasa(&mut a, v));
        let blanco = (0..256).rev().find(|&v| pasa(&mut b, v));
        if let (Some(negro), Some(blanco)) = (negro, blanco)
            && negro < blanco
        {
            (self.negro, self.blanco, self.gamma) = (negro as u8, blanco as u8, 1.0);
        }
    }
}

/// Primero se aplica el nivel de cada canal y despues el comun.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Niveles {
    pub todos: Nivel,
    pub canales: [Nivel; 3],
}

impl Niveles {
    pub const NUEVOS: Niveles = Niveles { todos: Nivel::NEUTRO, canales: [Nivel::NEUTRO; 3] };

    pub fn tablas_canales(&self) -> [Tabla; 3] {
        let comun = self.todos.tabla();
        self.canales.map(|c| c.tabla().map(|v| comun[v as usize]))
    }

    pub fn tablas(&self) -> Tablas {
        Tablas::Canales(self.tablas_canales())
    }
}

pub enum Tablas {
    /// Una para cada uno de rojo, verde y azul.
    Canales([Tabla; 3]),
    /// Cambia la luminosidad sin mover el tono.
    Luz(Tabla),
}

#[inline]
fn luma(p: Px) -> u32 {
    77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32
}

/// Lleva la luminosidad de `p` a la que dice la tabla sumando lo mismo a los tres canales. Si
/// alguno se sale del rango se acerca el color al gris de esa luminosidad (como el modo de mezcla
/// «Luminosidad»): se pierde algo de saturacion, pero no cambian ni el tono ni la luz pedida.
#[inline]
fn con_luz(t: &Tabla, p: Px) -> Px {
    let y = luma(p);
    let i = (y + 128) >> 8;
    let delta = t[i as usize] as i32 - i as i32;
    if delta == 0 {
        return p;
    }
    let l = (y as f32 / 256.0 + delta as f32).clamp(0.0, 255.0);
    let mut c = [p[0], p[1], p[2]].map(|v| v as f32 + delta as f32);
    let min = c[0].min(c[1]).min(c[2]);
    let max = c[0].max(c[1]).max(c[2]);
    if min < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - min));
    } else if max > 255.0 {
        c = c.map(|v| l + (v - l) * (255.0 - l) / (max - l));
    }
    let c = c.map(|v| (v + 0.5).clamp(0.0, 255.0) as u8);
    [c[0], c[1], c[2], p[3]]
}

/// Los pixeles totalmente transparentes no se tocan.
pub fn aplicar(capa: &mut Capa, base: &Capa, area: Area, sel: Option<&Mascara>, t: &Tablas) {
    match t {
        Tablas::Canales([r, g, b]) => capa.aplicar(base, area, sel, |_, _, p| {
            if p[3] == 0 { p } else { [r[p[0] as usize], g[p[1] as usize], b[p[2] as usize], p[3]] }
        }),
        Tablas::Luz(t) => capa.aplicar(base, area, sel, |_, _, p| if p[3] == 0 { p } else { con_luz(t, p) }),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Histograma {
    pub canales: [Cuentas; 3],
    pub luz: Cuentas,
}

const VACIO: Histograma = Histograma { canales: [[0; 256]; 3], luz: [0; 256] };

/// Cuenta los pixeles no transparentes de la capa, o solo los de la seleccion.
pub fn histograma(capa: &Capa, sel: Option<&Mascara>) -> Histograma {
    let area = match sel {
        Some(s) => s.caja().unwrap_or_default(),
        None => capa.area(),
    };
    capa.bloques_en(area)
        .into_par_iter()
        .filter(|&i| !capa.bloque_vacio(i))
        .fold(
            || VACIO,
            |mut h, i| {
                let ab = capa.area_bloque(i);
                let z = ab.cortar(area).cortar(capa.area());
                for y in z.y0..z.y1 {
                    for x in z.x0..z.x1 {
                        let p = capa.bloques[i].0[(y - ab.y0) as usize * LADO + (x - ab.x0) as usize];
                        if p[3] != 0 && sel.is_none_or(|s| s.en(x, y) != 0) {
                            for (c, v) in h.canales.iter_mut().zip(p) {
                                c[v as usize] += 1;
                            }
                            h.luz[((luma(p) + 128) >> 8) as usize] += 1;
                        }
                    }
                }
                h
            },
        )
        .reduce(
            || VACIO,
            |mut a, b| {
                for i in 0..256 {
                    (0..3).for_each(|c| a.canales[c][i] += b.canales[c][i]);
                    a.luz[i] += b.luz[i];
                }
                a
            },
        )
}

/// Histograma que queda despues de pasar `h` por la tabla.
pub fn remapear(h: &Cuentas, t: &Tabla) -> Cuentas {
    let mut r = [0; 256];
    for (v, n) in h.iter().enumerate() {
        r[t[v] as usize] += n;
    }
    r
}
