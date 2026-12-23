use crate::mezcla::{con_alfa, despremultiplicar, premultiplicar, sobre};
use crate::{Area, Capa, Documento, Mascara, Mezcla, NADA, Px};
use rayon::prelude::*;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// Cuantos cuartos de vuelta son, si el angulo es un multiplo de 90 grados.
pub fn cuarto(angulo: f32) -> Option<i32> {
    let k = angulo / FRAC_PI_2;
    ((k - k.round()).abs() < 1e-4).then(|| k.round() as i32)
}

#[derive(Clone)]
enum Forma {
    /// Toda la caja esta seleccionada.
    Llena,
    Mapa(Arc<Vec<u8>>),
}

/// Pixeles levantados del lienzo que se pueden mover, escalar y girar sin perder calidad:
/// siempre se dibujan desde el original.
#[derive(Clone)]
pub struct Flotante {
    base: Capa,
    /// Compartidos: copiar un flotante mientras se arrastra no copia la imagen.
    pix: Arc<Vec<Px>>,
    pre: Arc<Vec<[f32; 4]>>,
    pub w: usize,
    pub h: usize,
    forma: Option<Forma>,
    pub centro: [f32; 2],
    pub escala: [f32; 2],
    /// Radianes.
    pub angulo: f32,
}

impl Flotante {
    /// Levanta lo seleccionado (o todo el contenido de la capa activa si no hay seleccion).
    pub fn levantar(doc: &Documento) -> Option<Self> {
        let capa = doc.capa();
        let sel = doc.seleccion.as_deref();
        let a = match sel {
            Some(s) => s.caja()?,
            None => capa.contenido()?,
        };
        let mut pix = capa.extraer(a);
        let forma = sel.map(|s| {
            let v: Vec<u8> = (a.y0..a.y1).flat_map(|y| (a.x0..a.x1).map(move |x| s.en(x, y))).collect();
            pix.iter_mut().zip(&v).for_each(|(p, &m)| *p = con_alfa(*p, m));
            v
        });
        let mut base = capa.clone();
        base.aplicar(capa, a, None, |x, y, p| con_alfa(p, 255 - sel.map_or(255, |s| s.en(x, y))));
        Some(Self::armar(base, pix, a, forma))
    }

    /// Imagen pegada, encima de la capa activa.
    pub fn pegar(doc: &Documento, w: usize, h: usize, pix: Vec<Px>, x: i32, y: i32) -> Self {
        let a = Area::new(x, y, x + w as i32, y + h as i32);
        Self::armar(doc.capa().clone(), pix, a, Some(vec![255; w * h]))
    }

    fn armar(base: Capa, pix: Vec<Px>, a: Area, forma: Option<Vec<u8>>) -> Self {
        let (w, h) = (a.ancho(), a.alto());
        Self {
            base,
            pre: Arc::new(pix.par_iter().map(|&p| premultiplicar(p)).collect()),
            pix: Arc::new(pix),
            w,
            h,
            forma: forma.map(|f| if f.iter().all(|&v| v == 255) { Forma::Llena } else { Forma::Mapa(Arc::new(f)) }),
            centro: [a.x0 as f32 + w as f32 / 2.0, a.y0 as f32 + h as f32 / 2.0],
            escala: [1.0; 2],
            angulo: 0.0,
        }
    }

    /// Punto del flotante en el lienzo; `u`,`v` van de -1 a 1 (esquinas).
    pub fn punto(&self, u: f32, v: f32) -> [f32; 2] {
        let (s, c) = self.angulo.sin_cos();
        let q = [u * self.w as f32 / 2.0 * self.escala[0], v * self.h as f32 / 2.0 * self.escala[1]];
        [self.centro[0] + q[0] * c - q[1] * s, self.centro[1] + q[0] * s + q[1] * c]
    }

    /// Mueve el tirador (`u`,`v`) hasta `p` dejando quieto el lado opuesto.
    pub fn estirar(&mut self, u: f32, v: f32, p: [f32; 2], proporcional: bool) {
        let ancla = self.punto(-u, -v);
        let (s, c) = self.angulo.sin_cos();
        let d = [p[0] - ancla[0], p[1] - ancla[1]];
        let local = [d[0] * c + d[1] * s, -d[0] * s + d[1] * c];
        let minimo = |e: f32, n: usize| if e.abs() * (n as f32) < 1.0 { (1.0 / n as f32).copysign(e) } else { e };
        let mut e = self.escala;
        if u != 0.0 {
            e[0] = minimo(local[0] / (u * self.w as f32), self.w);
        }
        if v != 0.0 {
            e[1] = minimo(local[1] / (v * self.h as f32), self.h);
        }
        if proporcional && u != 0.0 && v != 0.0 {
            let k = (e[0] / self.escala[0]).abs().max((e[1] / self.escala[1]).abs());
            e = [(self.escala[0] * k).copysign(e[0]), (self.escala[1] * k).copysign(e[1])];
        }
        self.escala = e;
        let q = [u * self.w as f32 / 2.0 * e[0], v * self.h as f32 / 2.0 * e[1]];
        self.centro = [ancla[0] + q[0] * c - q[1] * s, ancla[1] + q[0] * s + q[1] * c];
    }

    fn recto(&self) -> bool {
        self.escala == [1.0; 2] && self.angulo == 0.0
    }

    /// Sin escalar y girado en cuartos: los pixeles pueden caer justo en los del lienzo.
    pub fn nitido(&self) -> bool {
        self.escala.map(f32::abs) == [1.0; 2] && cuarto(self.angulo).is_some()
    }

    /// Pone el giro. Los multiplos de 90 quedan exactos y la imagen encajada en la cuadricula.
    pub fn girar(&mut self, angulo: f32) {
        let Some(k) = cuarto(angulo) else {
            self.angulo = angulo;
            return;
        };
        self.angulo = ((k + 1).rem_euclid(4) - 1) as f32 * FRAC_PI_2;
        if self.nitido() {
            // Con ancho y alto de distinta paridad, girar sobre el centro deja medio pixel.
            let caja = self.limites();
            self.centro = [0, 1].map(|i| self.centro[i] + (caja[i][0] + 0.25).round() - caja[i][0]);
        }
    }

    /// Minimo y maximo que ocupa en cada eje.
    pub fn limites(&self) -> [[f32; 2]; 2] {
        let esquinas = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(u, v)| self.punto(u, v));
        [0, 1].map(|i| {
            let ejes = esquinas.map(|p| p[i]);
            [ejes.into_iter().fold(f32::MAX, f32::min), ejes.into_iter().fold(f32::MIN, f32::max)]
        })
    }

    /// Redibuja la capa activa y la seleccion con la posicion actual.
    pub fn dibujar(&self, doc: &mut Documento) {
        let area = self.dibujar_pixeles(doc);
        self.dibujar_seleccion(doc, area);
    }

    fn area(&self) -> Area {
        let [x, y] = self.limites();
        Area::new(x[0].floor() as i32 - 1, y[0].floor() as i32 - 1, x[1].ceil() as i32 + 1, y[1].ceil() as i32 + 1)
    }

    /// Color de un pixel del lienzo segun `leer`, que da los valores del original.
    #[inline]
    fn muestrear<const N: usize>(&self, x: i32, y: i32, leer: impl Fn(usize) -> [f32; N]) -> [f32; N] {
        let (w, h) = (self.w as i32, self.h as i32);
        let (s, c) = self.angulo.sin_cos();
        // Del lienzo al original.
        let inversa = |x: f32, y: f32| {
            let d = [x - self.centro[0], y - self.centro[1]];
            [
                (d[0] * c + d[1] * s) / self.escala[0] + w as f32 / 2.0,
                (-d[0] * s + d[1] * c) / self.escala[1] + h as f32 / 2.0,
            ]
        };
        // Al reducir se toman varias muestras por pixel para que no salga dentado.
        let n = |e: f32| (1.0 / e.abs()).ceil().clamp(1.0, 6.0) as i32;
        let n = n(self.escala[0]).max(n(self.escala[1]));
        // Si esta girado, el borde necesita mas muestras que el interior.
        let torcido = s.abs() > 1e-4 && c.abs() > 1e-4;
        let margen = self.escala.map(|e| 1.5 / e.abs());
        let (fw, fh) = (w as f32, h as f32);
        let n = if torcido {
            let q = inversa(x as f32 + 0.5, y as f32 + 0.5);
            if q[0] < -margen[0] || q[1] < -margen[1] || q[0] > fw + margen[0] || q[1] > fh + margen[1] {
                return [0.0; N];
            }
            let interior = q[0] > margen[0] && q[1] > margen[1] && q[0] < fw - margen[0] && q[1] < fh - margen[1];
            if interior { n } else { n.max(4) }
        } else {
            n
        };
        let mut t = [0f32; N];
        for j in 0..n * n {
            let sub = |k: i32| (k as f32 + 0.5) / n as f32;
            let q = inversa(x as f32 + sub(j % n), y as f32 + sub(j / n));
            if q[0] < 0.0 || q[1] < 0.0 || q[0] >= fw || q[1] >= fh {
                continue;
            }
            let (fx, fy) = (q[0] - 0.5, q[1] - 0.5);
            let (ix, iy) = (fx.floor(), fy.floor());
            let (tx, ty) = (fx - ix, fy - iy);
            for (dx, dy, k) in
                [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
            {
                // El borde repite su ultimo pixel: asi no aparece un halo transparente.
                let (px, py) = ((ix as i32 + dx).clamp(0, w - 1), (iy as i32 + dy).clamp(0, h - 1));
                let p = leer((py * w + px) as usize);
                (0..N).for_each(|c| t[c] += p[c] * k);
            }
        }
        t.map(|v| v / (n * n) as f32)
    }

    /// Solo la imagen, sin tocar la seleccion: es lo que hace falta mientras se arrastra.
    pub fn dibujar_pixeles(&self, doc: &mut Documento) -> Area {
        let area = self.area();
        let recto = self.recto();
        let (x0, y0) = self.esquina();
        let capa = doc.capa_mut();
        capa.bloques.clone_from(&self.base.bloques);
        capa.aplicar(&self.base, area, None, |x, y, p| {
            let q = if recto {
                self.indice(x - x0, y - y0).map_or(NADA, |i| self.pix[i])
            } else {
                despremultiplicar(self.muestrear(x, y, |i| self.pre[i]))
            };
            sobre(p, q, Mezcla::Normal)
        });
        area
    }

    fn dibujar_seleccion(&self, doc: &mut Documento, area: Area) {
        let Some(forma) = &self.forma else { return };
        let recto = self.recto();
        let (x0, y0) = self.esquina();
        let valor = |i: usize| match forma {
            Forma::Llena => 255,
            Forma::Mapa(m) => m[i],
        };
        let mut m = Mascara::nueva(doc.w, doc.h, 0);
        let z = area.cortar(doc.area());
        if !z.vacia() {
            m.d.par_chunks_mut(doc.w).enumerate().skip(z.y0 as usize).take(z.alto()).for_each(|(y, fila)| {
                for x in z.x0..z.x1 {
                    fila[x as usize] = if recto {
                        self.indice(x - x0, y as i32 - y0).map_or(0, valor)
                    } else {
                        (self.muestrear(x, y as i32, |i| [valor(i) as f32])[0] + 0.5) as u8
                    };
                }
            });
        }
        doc.seleccion = Some(Arc::new(m));
    }

    fn indice(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w as i32 && y < self.h as i32).then(|| y as usize * self.w + x as usize)
    }

    fn esquina(&self) -> (i32, i32) {
        ((self.centro[0] - self.w as f32 / 2.0).round() as i32, (self.centro[1] - self.h as f32 / 2.0).round() as i32)
    }
}
