//! Desenfoques y ruido que miran los vecinos de cada pixel.
// Cada efecto recibe sus opciones sueltas.
#![allow(clippy::too_many_arguments)]
use crate::filtros::{Borde, Direccion, Recorte};
use crate::mezcla::{despremultiplicar, premultiplicar};
use crate::{Area, Capa, NADA, Px};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Capa entera lista para leer en cualquier punto. Lo de fuera lo decide `borde`.
struct Fuente {
    w: i32,
    h: i32,
    v: Vec<[f32; 4]>,
    borde: Borde,
}

impl Fuente {
    fn nueva(c: &Capa, borde: Borde) -> Self {
        let v = c.pixeles().par_iter().map(|&p| premultiplicar(p)).collect();
        Self { w: c.w as i32, h: c.h as i32, v, borde }
    }

    #[inline]
    fn px(&self, x: i32, y: i32) -> &[f32; 4] {
        if (x as u32) < self.w as u32 && (y as u32) < self.h as u32 {
            return &self.v[(y * self.w + x) as usize];
        }
        if self.borde == Borde::Transparente {
            return &[0.0; 4];
        }
        let x = self.borde.indice(x as isize, self.w as isize);
        &self.v[self.borde.indice(y as isize, self.h as isize) * self.w as usize + x]
    }

    /// Suma a `t` el color interpolado en (`x`, `y`), donde el centro del pixel 0 es 0.5.
    #[inline]
    fn sumar(&self, t: &mut [f32; 4], x: f32, y: f32) {
        let (x, y) = (x - 0.5, y - 0.5);
        let (ix, iy) = (x.floor(), y.floor());
        let (fx, fy) = (x - ix, y - iy);
        let (ix, iy) = (ix as i32, iy as i32);
        // Lejos del borde, que es lo comun, los cuatro vecinos se leen con una sola comprobacion.
        let [a, b, c, d] = if (ix as u32) < (self.w - 1) as u32 && (iy as u32) < (self.h - 1) as u32 {
            let (i, w) = ((iy * self.w + ix) as usize, self.w as usize);
            let (arriba, abajo) = (&self.v[i..i + 2], &self.v[i + w..i + w + 2]);
            [&arriba[0], &arriba[1], &abajo[0], &abajo[1]]
        } else {
            [self.px(ix, iy), self.px(ix + 1, iy), self.px(ix, iy + 1), self.px(ix + 1, iy + 1)]
        };
        for i in 0..4 {
            t[i] += (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy;
        }
    }
}

/// Calcula cada pixel de `area` por separado, en paralelo. Si se cancela, el resultado queda a medias.
fn calcular(area: Area, cancelar: &AtomicBool, f: impl Fn(i32, i32) -> Px + Sync) -> Recorte {
    let mut pix = vec![NADA; area.ancho() * area.alto()];
    pix.par_chunks_mut(area.ancho().max(1)).enumerate().for_each(|(j, fila)| {
        if cancelar.load(Relaxed) {
            return;
        }
        for (i, p) in fila.iter_mut().enumerate() {
            *p = f(area.x0 + i as i32, area.y0 + j as i32);
        }
    });
    Recorte { area, pix }
}

/// Promedio de `n` puntos dados por `f(i)`.
#[inline]
fn promedio(s: &Fuente, n: i32, f: impl Fn(i32) -> [f32; 2]) -> Px {
    let mut t = [0f32; 4];
    for i in 0..n {
        let q = f(i);
        s.sumar(&mut t, q[0], q[1]);
    }
    despremultiplicar(t.map(|v| v / n as f32))
}

/// Promedia la imagen a lo largo de un camino. `mover(q, t)` lleva un punto por su camino, con `t`
/// desde `desde` hasta `desde + 1`, y debe poder encadenarse: `mover(mover(q, a), b) = mover(q, a + b)`.
/// Gracias a eso bastan dos pasadas de `k` muestras en lugar de una de `k * k`.
/// `calidad` (1 a 10) escala `k`: con 5 queda una muestra por pixel de camino.
fn camino(
    c: &Capa,
    area: Area,
    calidad: u32,
    borde: Borde,
    no: &AtomicBool,
    desde: f32,
    largo: impl Fn([f32; 2]) -> f32 + Sync,
    mover: impl Fn([f32; 2], f32) -> [f32; 2] + Sync,
) -> Recorte {
    let f = calidad.clamp(1, 10) as f32 / 5.0;
    let muestras = |q| {
        let l = largo(q).sqrt();
        // Nunca menos de dos si hay algo que recorrer: con una sola no habria desenfoque.
        (l * f).ceil().clamp(l.ceil().clamp(1.0, 2.0), 40.0 * f)
    };
    let medio = |x: i32, y: i32| [x as f32 + 0.5, y as f32 + 0.5];
    let mut s = Fuente::nueva(c, borde);
    // Primera pasada: un tramo corto, tan largo como la separacion entre muestras de la segunda.
    let mut v = vec![[0f32; 4]; s.v.len()];
    v.par_chunks_mut(c.w).enumerate().for_each(|(y, fila)| {
        if no.load(Relaxed) {
            return;
        }
        for (x, sale) in fila.iter_mut().enumerate() {
            let q = medio(x as i32, y as i32);
            let k = muestras(q);
            for i in 0..k as i32 {
                let p = mover(q, ((i as f32 + 0.5) / k - 0.5) / k);
                s.sumar(sale, p[0], p[1]);
            }
            sale.iter_mut().for_each(|v| *v /= k);
        }
    });
    s.v = v;
    calcular(area, no, |x, y| {
        let q = medio(x, y);
        let k = muestras(q);
        promedio(&s, k as i32, |i| mover(q, desde + (i as f32 + 0.5) / k))
    })
}

pub fn movimiento(
    c: &Capa,
    area: Area,
    angulo: f32,
    distancia: f32,
    centrado: bool,
    calidad: u32,
    borde: Borde,
    no: &AtomicBool,
) -> Recorte {
    let (dy, dx) = angulo.to_radians().sin_cos();
    let desde = if centrado { -0.5 } else { 0.0 };
    camino(
        c,
        area,
        calidad,
        borde,
        no,
        desde,
        |_| distancia,
        |q, t| [q[0] + dx * distancia * t, q[1] - dy * distancia * t],
    )
}

/// Centro en pixeles a partir de -100..100 %.
fn centro(c: &Capa, p: [f32; 2]) -> [f32; 2] {
    [c.w as f32 * (0.5 + p[0] / 200.0), c.h as f32 * (0.5 + p[1] / 200.0)]
}

pub fn radial(
    c: &Capa,
    area: Area,
    angulo: f32,
    pos: [f32; 2],
    centrado: bool,
    calidad: u32,
    borde: Borde,
    no: &AtomicBool,
) -> Recorte {
    let o = centro(c, pos);
    let total = angulo.to_radians();
    let desde = if centrado { -0.5 } else { 0.0 };
    let largo = |q: [f32; 2]| (q[0] - o[0]).hypot(q[1] - o[1]) * total;
    camino(c, area, calidad, borde, no, desde, largo, |q, t| {
        let d = [q[0] - o[0], q[1] - o[1]];
        let (sn, cs) = (total * t).sin_cos();
        [o[0] + d[0] * cs - d[1] * sn, o[1] + d[0] * sn + d[1] * cs]
    })
}

pub fn zoom(
    c: &Capa,
    area: Area,
    cantidad: f32,
    pos: [f32; 2],
    direccion: Direccion,
    calidad: u32,
    borde: Borde,
    no: &AtomicBool,
) -> Recorte {
    let o = centro(c, pos);
    let k = 1.0 - cantidad / 100.0 * 0.5;
    // Hacia fuera cada pixel toma de entre el y el centro; hacia dentro, de mas lejos.
    let desde = match direccion {
        Direccion::Fuera => 0.0,
        Direccion::Dentro => -1.0,
        Direccion::Ambas => -0.5,
    };
    let tramo = k.powf(desde) - k.powf(desde + 1.0);
    let largo = |q: [f32; 2]| (q[0] - o[0]).hypot(q[1] - o[1]) * tramo;
    camino(c, area, calidad, borde, no, desde, largo, |q, t| {
        let e = k.powf(t);
        [o[0] + (q[0] - o[0]) * e, o[1] + (q[1] - o[1]) * e]
    })
}

pub fn fragmentos(c: &Capa, area: Area, cantidad: i32, distancia: f32, giro: f32, no: &AtomicBool) -> Recorte {
    let s = Fuente::nueva(c, Borde::Extender);
    let v: Vec<[f32; 2]> = (0..cantidad.max(1))
        .map(|i| (giro.to_radians() + i as f32 / cantidad as f32 * TAU).sin_cos())
        .map(|(sn, cs)| [cs * distancia, -sn * distancia])
        .collect();
    calcular(area, no, |x, y| {
        promedio(&s, v.len() as i32, |i| [x as f32 + 0.5 + v[i as usize][0], y as f32 + 0.5 + v[i as usize][1]])
    })
}

/// Primer y ultimo pixel que la forma del diafragma cubre en la fila `dy`, contando desde su centro.
/// `r` llega hasta los vertices. Con `giro` 0 los poligonos tienen un lado abajo.
fn tramo(r: f32, dy: i32, lados: u32, giro: f32) -> Option<(i32, i32)> {
    let y = dy as f32;
    if lados < 3 {
        let v = r * r - y * y;
        return (v >= 0.0).then(|| (-v.sqrt() as i32, v.sqrt() as i32));
    }
    let apotema = r * (PI / lados as f32).cos();
    let (mut a, mut b) = (-r, r);
    // Cada lado recorta la fila por la izquierda o por la derecha, segun hacia donde mire.
    for i in 0..lados {
        let (sn, cs) = ((giro - 90.0).to_radians() + i as f32 / lados as f32 * TAU).sin_cos();
        let resto = apotema + sn * y;
        if cs > 1e-4 {
            b = b.min(resto / cs);
        } else if cs < -1e-4 {
            a = a.max(resto / cs);
        } else if resto < 0.0 {
            return None;
        }
    }
    let (a, b) = ((a - 1e-3).ceil() as i32, (b + 1e-3).floor() as i32);
    (a <= b).then_some((a, b))
}

/// Desenfoque de lente: promedia un disco o un poligono. Con `brillo` (0 a 100) las luces pesan mas
/// y toman esa forma. Con `calidad` menor que 10 se saltan filas: mas rapido y rayado.
pub fn lente(
    c: &Capa,
    area: Area,
    radio: f32,
    brillo: f32,
    lados: u32,
    giro: f32,
    calidad: u32,
    borde: Borde,
    no: &AtomicBool,
) -> Recorte {
    let g = 1.0 + brillo / 100.0 * 5.0;
    let m = radio.ceil() as i32;
    let zona = area.crecer(m + 1);
    let w = zona.ancho();
    let mut s = Fuente::nueva(c, borde);
    if g > 1.0 {
        s.v.par_iter_mut().for_each(|p| {
            let a = p[3].max(1e-3);
            (0..3).for_each(|i| p[i] = (p[i] / a).powf(g) * p[3]);
        });
    }
    // Suma acumulada de cada fila: un tramo horizontal cuesta una resta.
    let mut acum = vec![[0f32; 4]; (w + 1) * zona.alto()];
    acum.par_chunks_mut(w + 1).enumerate().for_each(|(j, fila)| {
        let mut t = [0f64; 4];
        for i in 0..w {
            let p = s.px(zona.x0 + i as i32, zona.y0 + j as i32);
            (0..4).for_each(|k| t[k] += p[k] as f64);
            fila[i + 1] = t.map(|v| v as f32);
        }
    });
    let forma: Vec<_> =
        (-m..=m).filter_map(|dy| tramo(radio + 0.3, dy, lados, giro).map(|(a, b)| (dy, a, b))).collect();
    // Filas repartidas por igual a lo alto de la forma.
    let n = ((forma.len() * calidad.clamp(1, 10) as usize + 5) / 10).max(2).min(forma.len());
    let filas: Vec<_> = (0..n).map(|k| forma[(2 * k + 1) * forma.len() / (2 * n)]).collect();
    let total: i32 = filas.iter().map(|(_, a, b)| b - a + 1).sum();
    calcular(area, no, |x, y| {
        let mut t = [0f32; 4];
        let i = x - zona.x0;
        for &(dy, a, b) in &filas {
            // La forma se lee del reves para que las luces salgan derechas.
            let fila = (y - dy - zona.y0) as usize * (w + 1);
            let (p, q) = (&acum[fila + (i - a + 1) as usize], &acum[fila + (i - b) as usize]);
            (0..4).for_each(|k| t[k] += p[k] - q[k]);
        }
        let mut t = t.map(|v| v / total as f32);
        if g > 1.0 {
            let a = t[3].max(1e-3);
            (0..3).for_each(|i| t[i] = (t[i] / a).max(0.0).powf(1.0 / g) * t[3]);
        }
        despremultiplicar(t)
    })
}

/// Cuantos pixeles vecinos hay de cada valor, por canal. El color de lo transparente no cuenta.
struct Histograma {
    n: [[u32; 256]; 4],
    color: u32,
    total: u32,
}

impl Histograma {
    fn cambiar(&mut self, p: Px, d: u32) {
        self.n[3][p[3] as usize] = self.n[3][p[3] as usize].wrapping_add(d);
        self.total = self.total.wrapping_add(d);
        if p[3] > 0 {
            (0..3).for_each(|i| self.n[i][p[i] as usize] = self.n[i][p[i] as usize].wrapping_add(d));
            self.color = self.color.wrapping_add(d);
        }
    }

    /// Valor que deja `parte` (0 a 1) de los vecinos por debajo.
    fn percentil(&self, parte: f32) -> Px {
        let mut r = NADA;
        for (i, n) in self.n.iter().enumerate() {
            let total = if i < 3 { self.color } else { self.total };
            let meta = ((total as f32 * parte) as u32).min(total.saturating_sub(1));
            let mut s = 0;
            r[i] = n.iter().position(|v| (s += v, s > meta).1).unwrap_or(0) as u8;
        }
        r
    }
}

/// Recorre `area` con el histograma del cuadrado de lado `2 * radio + 1` alrededor de cada pixel.
fn con_histograma(
    c: &Capa,
    area: Area,
    radio: i32,
    no: &AtomicBool,
    f: impl Fn(&Histograma, Px) -> Px + Sync,
) -> Recorte {
    let origen = c.pixeles();
    let (w, h) = (c.w as i32, c.h as i32);
    let mut pix = vec![NADA; area.ancho() * area.alto()];
    pix.par_chunks_mut(area.ancho().max(1)).enumerate().for_each(|(j, fila)| {
        let y = area.y0 + j as i32;
        let (y0, y1) = ((y - radio).max(0), (y + radio).min(h - 1));
        let mut m = Histograma { n: [[0; 256]; 4], color: 0, total: 0 };
        let columna = |m: &mut Histograma, x: i32, d: u32| {
            if x >= 0 && x < w {
                (y0..=y1).for_each(|y| m.cambiar(origen[(y * w + x) as usize], d));
            }
        };
        (area.x0 - radio..area.x0 + radio).for_each(|x| columna(&mut m, x, 1));
        for (i, p) in fila.iter_mut().enumerate() {
            if no.load(Relaxed) {
                return;
            }
            let x = area.x0 + i as i32;
            columna(&mut m, x + radio, 1);
            *p = f(&m, origen[(y * w + x) as usize]);
            columna(&mut m, x - radio, u32::MAX);
        }
    });
    Recorte { area, pix }
}

pub fn mediana(c: &Capa, area: Area, radio: i32, percentil: f32, no: &AtomicBool) -> Recorte {
    con_histograma(c, area, radio, no, |m, _| m.percentil(percentil / 100.0))
}

/// Desenfoca las superficies y respeta los bordes: solo promedia vecinos de color parecido.
pub fn superficie(c: &Capa, area: Area, radio: i32, umbral: f32, no: &AtomicBool) -> Recorte {
    let peso: Vec<u64> = (0..256).map(|d| ((1.0 - d as f32 / (2.5 * umbral)).max(0.0) * 1024.0) as u64).collect();
    let alcance = peso.iter().rposition(|p| *p > 0).unwrap_or(0) as i32;
    con_histograma(c, area, radio, no, |m, p| {
        if p[3] == 0 {
            return p;
        }
        let mut r = p;
        for i in 0..3 {
            let v = p[i] as i32;
            let (mut suma, mut total) = (0u64, 0u64);
            for k in (v - alcance).max(0)..=(v + alcance).min(255) {
                let q = m.n[i][k as usize] as u64 * peso[(k - v).unsigned_abs() as usize];
                suma += q * k as u64;
                total += q;
            }
            r[i] = ((suma + total / 2) / total.max(1)) as u8;
        }
        r
    })
}

pub fn reducir_ruido(c: &Capa, area: Area, radio: i32, fuerza: f32, no: &AtomicBool) -> Recorte {
    con_histograma(c, area, radio, no, |m, p| {
        if p[3] == 0 {
            return p;
        }
        let q = m.percentil(0.5);
        let d = (0..3).map(|i| p[i].abs_diff(q[i]) as f32).sum::<f32>() / 765.0;
        // Lo muy distinto suele ser un detalle y no ruido: se toca menos.
        let k = fuerza / 100.0 * (1.0 - 0.75 * d);
        let mut r = p;
        (0..3).for_each(|i| r[i] = (p[i] as f32 + (q[i] as f32 - p[i] as f32) * k + 0.5) as u8);
        r
    })
}

/// Numero de 0 a 1 que depende solo de la posicion y la semilla: la vista previa no parpadea.
#[inline]
fn azar(x: i32, y: i32, canal: u32, semilla: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ canal.wrapping_mul(0xC2B2_AE3D)
        ^ semilla.wrapping_mul(0x27D4_EB2F);
    for k in [0x85EB_CA6B_u32, 0xC2B2_AE35] {
        h ^= h >> 15;
        h = h.wrapping_mul(k);
    }
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

/// Todo de 0 a 100. `saturacion` 0 es ruido gris; `cobertura` es la parte de pixeles afectados.
pub fn ruido(x: i32, y: i32, p: Px, intensidad: f32, saturacion: f32, cobertura: f32, semilla: u32) -> Px {
    if p[3] == 0 || azar(x, y, 9, semilla) * 100.0 >= cobertura {
        return p;
    }
    // Suma de uniformes: casi una campana, entre -1 y 1.
    let campana = |c: u32| (0..3).map(|k| azar(x, y, c * 3 + k + 16, semilla)).sum::<f32>() / 1.5 - 1.0;
    let gris = campana(3);
    let mut r = p;
    for i in 0..3 {
        let n = gris + (campana(i as u32) - gris) * saturacion / 100.0;
        r[i] = (p[i] as f32 + n * intensidad * 2.55 + 0.5).clamp(0.0, 255.0) as u8;
    }
    r
}
