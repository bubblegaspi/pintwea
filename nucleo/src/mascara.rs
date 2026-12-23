use crate::{Area, Px, filtros, mezcla::premultiplicar};
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Combinar {
    #[default]
    Reemplazar,
    Sumar,
    Restar,
    Cruzar,
}

/// Seleccion: 0 = fuera, 255 = dentro, valores intermedios = borde suave.
#[derive(Clone, PartialEq)]
pub struct Mascara {
    pub w: usize,
    pub h: usize,
    pub d: Vec<u8>,
}

impl Mascara {
    pub fn nueva(w: usize, h: usize, v: u8) -> Self {
        Self { w, h, d: vec![v; w * h] }
    }

    #[inline]
    pub fn en(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            0
        } else {
            self.d[y as usize * self.w + x as usize]
        }
    }

    pub fn rect(w: usize, h: usize, a: Area) -> Self {
        let mut m = Self::nueva(w, h, 0);
        let a = a.cortar(Area::new(0, 0, w as i32, h as i32));
        for y in a.y0..a.y1 {
            m.d[y as usize * w..][a.x0 as usize..a.x1 as usize].fill(255);
        }
        m
    }

    pub fn elipse(w: usize, h: usize, a: Area) -> Self {
        let (rx, ry) = (a.ancho() as f32 / 2.0, a.alto() as f32 / 2.0);
        let (cx, cy) = (a.x0 as f32 + rx, a.y0 as f32 + ry);
        let n = ((rx + ry) as usize).clamp(32, 2000);
        let p: Vec<_> = (0..n)
            .map(|i| {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                [cx + rx * t.cos(), cy + ry * t.sin()]
            })
            .collect();
        Self::poligono(w, h, &p)
    }

    /// Rellena un poligono cerrado (regla par-impar) con borde suave.
    pub fn poligono(w: usize, h: usize, p: &[[f32; 2]]) -> Self {
        const SUB: usize = 5;
        let mut m = Self::nueva(w, h, 0);
        if p.len() < 3 {
            return m;
        }
        m.d.par_chunks_mut(w).enumerate().for_each(|(y, fila)| {
            let mut acum: Vec<f32> = vec![];
            let mut cruces: Vec<f32> = vec![];
            for s in 0..SUB {
                let yy = y as f32 + (s as f32 + 0.5) / SUB as f32;
                cruces.clear();
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    if (a[1] <= yy) != (b[1] <= yy) {
                        cruces.push(a[0] + (yy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
                if cruces.is_empty() {
                    continue;
                }
                acum.resize(w, 0.0);
                cruces.sort_by(f32::total_cmp);
                for par in cruces.as_chunks::<2>().0 {
                    let (x0, x1) = (par[0].clamp(0.0, w as f32), par[1].clamp(0.0, w as f32));
                    for x in x0 as usize..(x1.ceil() as usize).min(w) {
                        acum[x] += (x1.min(x as f32 + 1.0) - x0.max(x as f32)).max(0.0);
                    }
                }
            }
            for (d, a) in fila.iter_mut().zip(&acum) {
                *d = (a / SUB as f32 * 255.0 + 0.5).min(255.0) as u8;
            }
        });
        m
    }

    /// Varita magica: pixeles parecidos al de (`x`, `y`). `tolerancia` va de 0 a 255.
    pub fn similar(pix: &[Px], w: usize, h: usize, x: usize, y: usize, tolerancia: u8, contigua: bool) -> Self {
        let ref_ = premultiplicar(pix[y * w + x]);
        let tol = tolerancia as f32 + 0.5;
        let igual = |p: Px| premultiplicar(p).iter().zip(&ref_).all(|(a, b)| (a - b).abs() <= tol);
        if !contigua {
            return Self { w, h, d: pix.par_iter().map(|&p| if igual(p) { 255 } else { 0 }).collect() };
        }
        let mut m = Self::nueva(w, h, 0);
        let mut pila = vec![(x, y)];
        while let Some((x, y)) = pila.pop() {
            let fila = y * w;
            if m.d[fila + x] != 0 {
                continue;
            }
            let (mut a, mut b) = (x, x + 1);
            while a > 0 && m.d[fila + a - 1] == 0 && igual(pix[fila + a - 1]) {
                a -= 1;
            }
            while b < w && m.d[fila + b] == 0 && igual(pix[fila + b]) {
                b += 1;
            }
            m.d[fila + a..fila + b].fill(255);
            for ny in [y.wrapping_sub(1), y + 1] {
                if ny >= h {
                    continue;
                }
                let mut dentro = false;
                for nx in a..b {
                    let ok = m.d[ny * w + nx] == 0 && igual(pix[ny * w + nx]);
                    if ok && !dentro {
                        pila.push((nx, ny));
                    }
                    dentro = ok;
                }
            }
        }
        m
    }

    pub fn combinar(&self, otra: &Mascara, modo: Combinar) -> Mascara {
        let f = |a: u8, b: u8| match modo {
            Combinar::Reemplazar => b,
            Combinar::Sumar => a.max(b),
            Combinar::Restar => a.min(255 - b),
            Combinar::Cruzar => a.min(b),
        };
        Mascara { w: self.w, h: self.h, d: self.d.par_iter().zip(&otra.d).map(|(&a, &b)| f(a, b)).collect() }
    }

    pub fn invertir(&self) -> Mascara {
        Mascara { w: self.w, h: self.h, d: self.d.iter().map(|v| 255 - v).collect() }
    }

    /// Difumina el borde de la seleccion.
    pub fn suavizar(&self, sigma: f32) -> Mascara {
        let mut v: Vec<[f32; 4]> = self.d.par_iter().map(|&a| [a as f32, 0.0, 0.0, 0.0]).collect();
        filtros::gauss(&mut v, self.w, self.h, sigma);
        Mascara { w: self.w, h: self.h, d: v.par_iter().map(|p| (p[0] + 0.5).clamp(0.0, 255.0) as u8).collect() }
    }

    /// Caja minima de lo seleccionado; `None` si no hay nada.
    pub fn caja(&self) -> Option<Area> {
        self.d
            .par_chunks(self.w)
            .enumerate()
            .filter_map(|(y, f)| {
                let a = f.iter().position(|&v| v != 0)? as i32;
                let b = f.iter().rposition(|&v| v != 0)? as i32 + 1;
                Some(Area::new(a, y as i32, b, y as i32 + 1))
            })
            .reduce_with(|a, b| Area::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)))
    }

    /// Bordes de la zona seleccionada como tramos horizontales y verticales `[x0, y0, x1, y1]`.
    pub fn contorno(&self) -> Vec<[i32; 4]> {
        let (w, h) = (self.w as i32, self.h as i32);
        let dentro = |x: i32, y: i32| self.en(x, y) >= 128;
        // Recorre una linea de la cuadricula juntando los trozos seguidos.
        let tramos = |largo: i32, borde: &dyn Fn(i32) -> bool, sale: &mut dyn FnMut(i32, i32)| {
            let mut inicio = None;
            for k in 0..=largo {
                match (k < largo && borde(k), inicio) {
                    (true, None) => inicio = Some(k),
                    (false, Some(i)) => {
                        sale(i, k);
                        inicio = None;
                    }
                    _ => {}
                }
            }
        };
        let mut r: Vec<[i32; 4]> = (0..=h)
            .into_par_iter()
            .flat_map_iter(|y| {
                let mut v = vec![];
                tramos(w, &|x| dentro(x, y - 1) != dentro(x, y), &mut |a, b| v.push([a, y, b, y]));
                v
            })
            .collect();
        r.par_extend((0..=w).into_par_iter().flat_map_iter(|x| {
            let mut v = vec![];
            tramos(h, &|y| dentro(x - 1, y) != dentro(x, y), &mut |a, b| v.push([x, a, x, b]));
            v
        }));
        r
    }
}
