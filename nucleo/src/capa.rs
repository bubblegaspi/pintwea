use crate::mezcla::interpolar;
use crate::{Mascara, Mezcla, NADA, Px};
use rayon::prelude::*;
use std::sync::{Arc, OnceLock};

/// Lado en pixeles de cada bloque.
pub const LADO: usize = 64;

#[derive(Clone)]
pub struct Bloque(pub [Px; LADO * LADO]);

impl Bloque {
    /// Bloque transparente compartido por todo lo que esta vacio.
    pub fn vacio() -> Arc<Bloque> {
        static VACIO: OnceLock<Arc<Bloque>> = OnceLock::new();
        VACIO.get_or_init(|| Arc::new(Bloque([NADA; LADO * LADO]))).clone()
    }
}

/// Rectangulo en pixeles; `x1`/`y1` quedan fuera.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Area {
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }
    pub fn ancho(&self) -> usize {
        (self.x1 - self.x0).max(0) as usize
    }
    pub fn alto(&self) -> usize {
        (self.y1 - self.y0).max(0) as usize
    }
    pub fn vacia(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn cortar(self, o: Area) -> Area {
        Area::new(self.x0.max(o.x0), self.y0.max(o.y0), self.x1.min(o.x1), self.y1.min(o.y1))
    }
    pub fn crecer(self, m: i32) -> Area {
        Area::new(self.x0 - m, self.y0 - m, self.x1 + m, self.y1 + m)
    }
    pub fn contiene(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

/// Una capa: los bloques se comparten entre copias y solo se duplican al escribir,
/// por eso clonar una capa (o todo el documento) es casi gratis.
#[derive(Clone)]
pub struct Capa {
    pub nombre: String,
    pub visible: bool,
    pub opacidad: u8,
    pub mezcla: Mezcla,
    pub w: usize,
    pub h: usize,
    pub bloques: Vec<Arc<Bloque>>,
}

impl Capa {
    pub fn nueva(nombre: impl Into<String>, w: usize, h: usize) -> Self {
        let n = w.div_ceil(LADO) * h.div_ceil(LADO);
        Self {
            nombre: nombre.into(),
            visible: true,
            opacidad: 255,
            mezcla: Mezcla::Normal,
            w,
            h,
            bloques: vec![Bloque::vacio(); n],
        }
    }

    /// Capa con los mismos ajustes que `self` pero con otro contenido.
    pub fn con_pixeles(&self, w: usize, h: usize, pix: &[Px]) -> Self {
        assert_eq!(pix.len(), w * h);
        let mut c = Capa::nueva(self.nombre.clone(), w, h);
        (c.visible, c.opacidad, c.mezcla) = (self.visible, self.opacidad, self.mezcla);
        let bw = c.bw();
        c.bloques.par_iter_mut().enumerate().for_each(|(i, b)| {
            let (x0, y0) = (i % bw * LADO, i / bw * LADO);
            let n = LADO.min(w - x0);
            let mut nuevo = Bloque([NADA; LADO * LADO]);
            let mut algo = false;
            for y in y0..(y0 + LADO).min(h) {
                let fila = &pix[y * w + x0..][..n];
                algo |= fila.iter().any(|p| p[3] != 0);
                nuevo.0[(y - y0) * LADO..][..n].copy_from_slice(fila);
            }
            if algo {
                *b = Arc::new(nuevo);
            }
        });
        c
    }

    pub fn desde_pixeles(nombre: impl Into<String>, w: usize, h: usize, pix: &[Px]) -> Self {
        Capa::nueva(nombre, 1, 1).con_pixeles(w, h, pix)
    }

    pub fn bw(&self) -> usize {
        self.w.div_ceil(LADO)
    }

    pub fn area(&self) -> Area {
        Area::new(0, 0, self.w as i32, self.h as i32)
    }

    /// Zona que ocupa el bloque `i`, sin recortar al borde del lienzo.
    pub fn area_bloque(&self, i: usize) -> Area {
        let (x, y) = ((i % self.bw() * LADO) as i32, (i / self.bw() * LADO) as i32);
        Area::new(x, y, x + LADO as i32, y + LADO as i32)
    }

    #[inline]
    pub fn px(&self, x: i32, y: i32) -> Px {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return NADA;
        }
        let (x, y) = (x as usize, y as usize);
        self.bloques[y / LADO * self.bw() + x / LADO].0[y % LADO * LADO + x % LADO]
    }

    pub fn bloque_vacio(&self, i: usize) -> bool {
        Arc::ptr_eq(&self.bloques[i], &Bloque::vacio())
    }

    /// Copia una zona a un buffer corrido. Fuera del lienzo es transparente.
    pub fn extraer(&self, a: Area) -> Vec<Px> {
        let w = a.ancho();
        let mut v = vec![NADA; w * a.alto()];
        let c = a.cortar(self.area());
        if c.vacia() {
            return v;
        }
        v.par_chunks_mut(w).enumerate().for_each(|(j, fila)| {
            let y = a.y0 + j as i32;
            if y < c.y0 || y >= c.y1 {
                return;
            }
            let mut x = c.x0 as usize;
            while x < c.x1 as usize {
                let n = (LADO - x % LADO).min(c.x1 as usize - x);
                let b = &self.bloques[y as usize / LADO * self.bw() + x / LADO].0;
                let d = (x as i32 - a.x0) as usize;
                fila[d..d + n].copy_from_slice(&b[y as usize % LADO * LADO + x % LADO..][..n]);
                x += n;
            }
        });
        v
    }

    pub fn pixeles(&self) -> Vec<Px> {
        self.extraer(self.area())
    }

    pub fn bloques_en(&self, a: Area) -> Vec<usize> {
        let a = a.cortar(self.area());
        if a.vacia() {
            return vec![];
        }
        let l = LADO as i32;
        let bw = self.bw();
        (a.y0 / l..=(a.y1 - 1) / l)
            .flat_map(|by| (a.x0 / l..=(a.x1 - 1) / l).map(move |bx| by as usize * bw + bx as usize))
            .collect()
    }

    /// Operacion basica de escritura: para cada pixel de `area`, `f(x, y, pixel_de_base)` da el
    /// valor nuevo, que se aplica segun la seleccion. Va en paralelo por bloques.
    pub fn aplicar(
        &mut self,
        base: &Capa,
        area: Area,
        sel: Option<&Mascara>,
        f: impl Fn(i32, i32, Px) -> Px + Sync,
    ) {
        let area = area.cortar(self.area());
        let nuevos: Vec<_> = self
            .bloques_en(area)
            .into_par_iter()
            .filter_map(|i| {
                let ab = self.area_bloque(i);
                let z = ab.cortar(area);
                let origen = &base.bloques[i].0;
                let mut nuevo: Option<Arc<Bloque>> = None;
                for y in z.y0..z.y1 {
                    for x in z.x0..z.x1 {
                        let k = (y - ab.y0) as usize * LADO + (x - ab.x0) as usize;
                        let s = sel.map_or(255, |s| s.en(x, y));
                        let p = if s == 0 { origen[k] } else { interpolar(origen[k], f(x, y, origen[k]), s) };
                        let actual = nuevo.as_ref().unwrap_or(&self.bloques[i]);
                        if actual.0[k] != p {
                            let b = nuevo.get_or_insert_with(|| Arc::new((*self.bloques[i]).clone()));
                            Arc::get_mut(b).unwrap().0[k] = p;
                        }
                    }
                }
                nuevo.map(|b| (i, b))
            })
            .collect();
        for (i, b) in nuevos {
            self.bloques[i] = b;
        }
    }

    /// Caja minima que contiene todo lo que no es transparente.
    pub fn contenido(&self) -> Option<Area> {
        (0..self.bloques.len())
            .into_par_iter()
            .filter(|&i| !self.bloque_vacio(i))
            .filter_map(|i| {
                let ab = self.area_bloque(i);
                let mut r: Option<Area> = None;
                for (k, _) in self.bloques[i].0.iter().enumerate().filter(|(_, p)| p[3] != 0) {
                    let (x, y) = (ab.x0 + (k % LADO) as i32, ab.y0 + (k / LADO) as i32);
                    r = Some(unir(r, Area::new(x, y, x + 1, y + 1)));
                }
                r
            })
            .reduce_with(|a, b| unir(Some(a), b))
    }
}

fn unir(a: Option<Area>, b: Area) -> Area {
    a.map_or(b, |a| Area::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)))
}
