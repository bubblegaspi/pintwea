use crate::mezcla::{con_alfa, despremultiplicar, premultiplicar, sobre};
use crate::{Area, Bloque, Capa, Combinar, LADO, Mascara, Mezcla, NADA, Px};
use rayon::prelude::*;
use std::sync::Arc;

/// Tope por lado, para no pedir memoria absurda.
pub const MAX_LADO: usize = 16384;
/// Resolucion de una imagen que no dice otra cosa, en pixeles por pulgada.
pub const PPP: f32 = 96.0;

#[derive(Clone)]
pub struct Documento {
    pub w: usize,
    pub h: usize,
    /// De abajo hacia arriba. Nunca esta vacio.
    pub capas: Vec<Capa>,
    pub activa: usize,
    pub seleccion: Option<Arc<Mascara>>,
    /// Pixeles por pulgada; solo importa al imprimir.
    pub ppp: f32,
}

impl Documento {
    pub fn nuevo(w: usize, h: usize, fondo: Option<Px>) -> Self {
        let (w, h) = (w.clamp(1, MAX_LADO), h.clamp(1, MAX_LADO));
        let capa = match fondo {
            Some(c) => Capa::desde_pixeles("Fondo", w, h, &vec![c; w * h]),
            None => Capa::nueva("Fondo", w, h),
        };
        Self::de_capas(w, h, vec![capa])
    }

    pub fn de_capas(w: usize, h: usize, capas: Vec<Capa>) -> Self {
        assert!(!capas.is_empty());
        let activa = capas.len() - 1;
        Self { w, h, capas, activa, seleccion: None, ppp: PPP }
    }

    pub fn area(&self) -> Area {
        Area::new(0, 0, self.w as i32, self.h as i32)
    }
    pub fn capa(&self) -> &Capa {
        &self.capas[self.activa]
    }
    pub fn capa_mut(&mut self) -> &mut Capa {
        &mut self.capas[self.activa]
    }

    // ---- Composicion ----

    fn pila(&self, i: usize) -> impl Iterator<Item = (&Arc<Bloque>, u8, Mezcla)> {
        self.capas
            .iter()
            .filter(move |c| c.visible && c.opacidad > 0 && !c.bloque_vacio(i))
            .map(move |c| (&c.bloques[i], c.opacidad, c.mezcla))
    }

    /// `true` si el bloque `i` se ve igual en los dos documentos (que deben medir lo mismo).
    /// Compara punteros, asi que no mira los pixeles.
    pub fn mismo_bloque(&self, otro: &Documento, i: usize) -> bool {
        let (mut a, mut b) = (self.pila(i), otro.pila(i));
        loop {
            match (a.next(), b.next()) {
                (None, None) => return true,
                (Some(x), Some(y)) if Arc::ptr_eq(x.0, y.0) && x.1 == y.1 && x.2 == y.2 => {}
                _ => return false,
            }
        }
    }

    /// Resultado de juntar las capas visibles en el bloque `i`.
    pub fn componer_bloque(&self, i: usize) -> Bloque {
        let mut r = Bloque([NADA; LADO * LADO]);
        for (b, opacidad, mezcla) in self.pila(i) {
            for (d, s) in r.0.iter_mut().zip(&b.0) {
                *d = sobre(*d, if opacidad == 255 { *s } else { con_alfa(*s, opacidad) }, mezcla);
            }
        }
        r
    }

    /// Todas las capas visibles juntas en una sola.
    pub fn componer(&self) -> Capa {
        let mut c = Capa::nueva("Fondo", self.w, self.h);
        c.bloques.par_iter_mut().enumerate().for_each(|(i, b)| {
            if self.pila(i).next().is_some() {
                *b = Arc::new(self.componer_bloque(i));
            }
        });
        c
    }

    pub fn color_en(&self, x: i32, y: i32) -> Px {
        self.capas.iter().filter(|c| c.visible).fold(NADA, |p, c| sobre(p, con_alfa(c.px(x, y), c.opacidad), c.mezcla))
    }

    // ---- Seleccion ----

    pub fn seleccionar(&mut self, m: Mascara, modo: Combinar) {
        let nueva = match (&self.seleccion, modo) {
            (Some(s), _) => s.combinar(&m, modo),
            (None, Combinar::Restar) => m.invertir(),
            (None, _) => m,
        };
        self.seleccion = nueva.caja().map(|_| Arc::new(nueva));
    }

    pub fn invertir_seleccion(&mut self) {
        let m = match &self.seleccion {
            Some(s) => s.invertir(),
            None => return,
        };
        self.seleccion = m.caja().map(|_| Arc::new(m));
    }

    /// Lo seleccionado de la capa activa (o la capa entera), listo para el portapapeles.
    pub fn copiar(&self) -> Option<(usize, usize, Vec<Px>)> {
        let sel = self.seleccion.as_deref();
        let a = sel.map_or(Some(self.area()), |s| s.caja())?;
        let mut v = self.capa().extraer(a);
        if let Some(s) = sel {
            let w = a.ancho();
            v.par_iter_mut().enumerate().for_each(|(i, p)| {
                *p = con_alfa(*p, s.en(a.x0 + (i % w) as i32, a.y0 + (i / w) as i32));
            });
        }
        Some((a.ancho(), a.alto(), v))
    }

    // ---- Capas ----

    pub fn agregar_capa(&mut self) {
        let n = (self.capas.len() + 1..).find(|n| !self.capas.iter().any(|c| c.nombre == format!("Capa {n}")));
        let nueva = Capa::nueva(format!("Capa {}", n.unwrap()), self.w, self.h);
        self.activa += 1;
        self.capas.insert(self.activa, nueva);
    }

    pub fn duplicar_capa(&mut self) {
        let mut c = self.capa().clone();
        c.nombre += " (copia)";
        self.activa += 1;
        self.capas.insert(self.activa, c);
    }

    pub fn borrar_capa(&mut self) -> bool {
        if self.capas.len() < 2 {
            return false;
        }
        self.capas.remove(self.activa);
        self.activa = self.activa.saturating_sub(1);
        true
    }

    pub fn mover_capa(&mut self, de: usize, a: usize) -> bool {
        if de == a || de >= self.capas.len() || a >= self.capas.len() {
            return false;
        }
        let c = self.capas.remove(de);
        self.capas.insert(a, c);
        self.activa = a;
        true
    }

    /// Junta la capa activa con la de abajo.
    pub fn fusionar_abajo(&mut self) -> bool {
        if self.activa == 0 {
            return false;
        }
        let arriba = self.capas.remove(self.activa);
        self.activa -= 1;
        if arriba.visible {
            let abajo = self.capa().clone();
            let area = self.area();
            self.capa_mut().aplicar(&abajo, area, None, |x, y, p| {
                sobre(p, con_alfa(arriba.px(x, y), arriba.opacidad), arriba.mezcla)
            });
        }
        true
    }

    pub fn aplanar(&mut self) {
        self.capas = vec![self.componer()];
        self.activa = 0;
    }

    // ---- Tamano y giro ----

    /// Cambia el tamano del lienzo; la imagen queda desplazada (`dx`, `dy`).
    pub fn cambiar_lienzo(&mut self, w: usize, h: usize, dx: i32, dy: i32) {
        let (w, h) = (w.clamp(1, MAX_LADO), h.clamp(1, MAX_LADO));
        let a = Area::new(-dx, -dy, w as i32 - dx, h as i32 - dy);
        self.rehacer(w, h, |c| c.extraer(a));
    }

    /// Agranda el lienzo hacia la derecha y abajo. Si la capa del fondo no tiene transparencias, el
    /// espacio nuevo se rellena con `relleno` para que siga sin tenerlas.
    pub fn agrandar(&mut self, w: usize, h: usize, relleno: Px) {
        let (w0, h0) = (self.w, self.h);
        let tapa = self.fondo_opaco();
        self.cambiar_lienzo(w.max(w0), h.max(h0), 0, 0);
        if tapa {
            let c = &mut self.capas[0];
            let mut v = c.pixeles();
            for (y, fila) in v.chunks_mut(c.w).enumerate() {
                fila[if y < h0 { w0 } else { 0 }..].fill(relleno);
            }
            c.bloques = Capa::desde_pixeles("", c.w, c.h, &v).bloques;
        }
    }

    pub fn fondo_opaco(&self) -> bool {
        self.capas[0].pixeles().iter().all(|p| p[3] == 255)
    }

    pub fn recortar_a_seleccion(&mut self) -> bool {
        let Some(a) = self.seleccion.as_ref().and_then(|s| s.caja()) else { return false };
        self.cambiar_lienzo(a.ancho(), a.alto(), -a.x0, -a.y0);
        true
    }

    /// Escala toda la imagen. `suave` = Lanczos; si no, vecino mas cercano (pixel art).
    pub fn redimensionar(&mut self, w: usize, h: usize, suave: bool) {
        use image::{ImageBuffer, Rgba, imageops};
        let (w, h) = (w.clamp(1, MAX_LADO), h.clamp(1, MAX_LADO));
        let filtro = if suave { imageops::FilterType::Lanczos3 } else { imageops::FilterType::Nearest };
        let (w0, h0) = (self.w as u32, self.h as u32);
        self.rehacer(w, h, |c| {
            let v: Vec<f32> = c.pixeles().iter().flat_map(|&p| premultiplicar(p).map(|v| v / 255.0)).collect();
            let i: ImageBuffer<Rgba<f32>, _> = ImageBuffer::from_raw(w0, h0, v).unwrap();
            imageops::resize(&i, w as u32, h as u32, filtro)
                .pixels()
                .map(|p| despremultiplicar(p.0.map(|v| v * 255.0)))
                .collect()
        });
    }

    /// Gira 90 grados a la derecha.
    pub fn girar_derecha(&mut self) {
        let (w, h) = (self.w, self.h);
        self.rehacer(h, w, |c| {
            let p = c.pixeles();
            (0..w * h).map(|i| p[(h - 1 - i % h) * w + i / h]).collect()
        });
    }

    pub fn girar_izquierda(&mut self) {
        let (w, h) = (self.w, self.h);
        self.rehacer(h, w, |c| {
            let p = c.pixeles();
            (0..w * h).map(|i| p[(i % h) * w + (w - 1 - i / h)]).collect()
        });
    }

    pub fn voltear(&mut self, horizontal: bool) {
        let (w, h) = (self.w, self.h);
        self.rehacer(w, h, |c| {
            let mut p = c.pixeles();
            if horizontal {
                p.chunks_mut(w).for_each(|f| f.reverse());
            } else {
                p = p.chunks(w).rev().flatten().copied().collect();
            }
            p
        });
    }

    fn rehacer(&mut self, w: usize, h: usize, f: impl Fn(&Capa) -> Vec<Px> + Sync) {
        self.capas = self.capas.par_iter().map(|c| c.con_pixeles(w, h, &f(c))).collect();
        (self.w, self.h) = (w, h);
        self.seleccion = None;
    }
}
