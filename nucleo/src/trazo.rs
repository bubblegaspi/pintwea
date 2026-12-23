use crate::filtros::{Borde, desenfocar};
use crate::mezcla::{con_alfa, div255, interpolar, sobre};
use crate::{Area, Bloque, Capa, LADO, Mascara, Mezcla, Px};
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tinta {
    Color(Px),
    Borrar,
    /// Pincel que desenfoca lo que hay debajo.
    Difuminar {
        sigma: f32,
    },
    /// Copia el pixel que esta a (`dx`,`dy`) de distancia (tampon de clonar). Lo transparente
    /// no cambia nada y fuera de la imagen no hay nada que copiar.
    Clonar {
        dx: i32,
        dy: i32,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Punta {
    pub diametro: f32,
    /// 0 = muy suave, 1 = borde duro.
    pub dureza: f32,
    /// 0..=255, tope de todo el trazo.
    pub opacidad: u8,
    /// Sin suavizado el borde queda a pixel entero.
    pub suavizado: bool,
}

type Cobertura = Box<[u8; LADO * LADO]>;

/// Un trazo en curso. Guarda cuanto cubre el trazo cada pixel y siempre pinta a partir de la
/// capa original, asi pasar dos veces por el mismo sitio no acumula opacidad.
pub struct Trazo {
    base: Capa,
    /// De donde clona, si no es de la propia capa como estaba antes del trazo.
    fuente: Option<Capa>,
    tinta: Tinta,
    punta: Punta,
    cobertura: Vec<Option<Cobertura>>,
    borroso: Vec<Option<Box<Bloque>>>,
    ultimo: Option<[f32; 2]>,
}

impl Trazo {
    pub fn nuevo(capa: &Capa, tinta: Tinta, punta: Punta) -> Self {
        let n = capa.bloques.len();
        Self {
            base: capa.clone(),
            fuente: None,
            tinta,
            punta,
            cobertura: vec![None; n],
            borroso: vec![None; n],
            ultimo: None,
        }
    }

    pub fn con_fuente(mut self, fuente: Capa) -> Self {
        self.fuente = Some(fuente);
        self
    }

    /// Extiende el trazo hasta `p` (coordenadas del lienzo, con decimales).
    pub fn hasta(&mut self, capa: &mut Capa, sel: Option<&Mascara>, p: [f32; 2]) {
        let a = self.ultimo.replace(p).unwrap_or(p);
        self.segmento(capa, sel, a, p);
    }

    /// Descarta lo pintado y deja solo la recta de `a` a `b` (herramienta linea).
    pub fn recta(&mut self, capa: &mut Capa, sel: Option<&Mascara>, a: [f32; 2], b: [f32; 2]) {
        capa.bloques.clone_from(&self.base.bloques);
        self.cobertura.fill(None);
        self.segmento(capa, sel, a, b);
    }

    fn segmento(&mut self, capa: &mut Capa, sel: Option<&Mascara>, a: [f32; 2], b: [f32; 2]) {
        let r = (self.punta.diametro / 2.0).max(0.5);
        let fuera = r + 0.5;
        // Con dureza 1 el borde mide un pixel; con 0 baja desde el centro.
        let dentro = (r * self.punta.dureza).min(r - 0.5);
        let suavizado = self.punta.suavizado;
        let perfil = move |d: f32| -> u8 {
            if !suavizado {
                return if d <= r { 255 } else { 0 };
            }
            let t = ((fuera - d) / (fuera - dentro)).clamp(0.0, 1.0);
            let t = if fuera - dentro > 1.5 { t * t * (3.0 - 2.0 * t) } else { t };
            (t * 255.0 + 0.5) as u8
        };
        let v = [b[0] - a[0], b[1] - a[1]];
        let largo2 = v[0] * v[0] + v[1] * v[1];
        let distancia = move |x: f32, y: f32| {
            let q = [x - a[0], y - a[1]];
            let t = if largo2 > 0.0 { ((q[0] * v[0] + q[1] * v[1]) / largo2).clamp(0.0, 1.0) } else { 0.0 };
            (q[0] - t * v[0]).hypot(q[1] - t * v[1])
        };
        let caja = Area::new(
            (a[0].min(b[0]) - fuera).floor() as i32,
            (a[1].min(b[1]) - fuera).floor() as i32,
            (a[0].max(b[0]) + fuera).ceil() as i32,
            (a[1].max(b[1]) + fuera).ceil() as i32,
        );
        self.pintar(
            capa,
            sel,
            caja,
            |x, y| perfil(distancia(x as f32 + 0.5, y as f32 + 0.5)),
            |z| {
                let m = LADO as f32 / 2.0;
                distancia(z.x0 as f32 + m, z.y0 as f32 + m) <= fuera + m * 1.5
            },
        );
    }

    /// Lapiz: linea de un pixel, sin suavizar.
    pub fn lapiz(&mut self, capa: &mut Capa, sel: Option<&Mascara>, p: [f32; 2]) {
        let a = self.ultimo.replace(p).unwrap_or(p);
        let (mut x, mut y) = (a[0].floor() as i32, a[1].floor() as i32);
        let (x1, y1) = (p[0].floor() as i32, p[1].floor() as i32);
        let caja = Area::new(x.min(x1), y.min(y1), x.max(x1) + 1, y.max(y1) + 1);
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
        let mut e = dx + dy;
        let mut puntos = std::collections::HashSet::new();
        loop {
            puntos.insert((x, y));
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * e;
            if e2 >= dy {
                e += dy;
                x += sx;
            }
            if e2 <= dx {
                e += dx;
                y += sy;
            }
        }
        self.pintar(capa, sel, caja, |x, y| if puntos.contains(&(x, y)) { 255 } else { 0 }, |_| true);
    }

    fn pintar(
        &mut self,
        capa: &mut Capa,
        sel: Option<&Mascara>,
        caja: Area,
        cubre: impl Fn(i32, i32) -> u8 + Sync,
        toca: impl Fn(Area) -> bool,
    ) {
        let caja = caja.cortar(capa.area());
        let trabajo: Vec<_> = capa
            .bloques_en(caja)
            .into_iter()
            .filter(|&i| toca(capa.area_bloque(i)))
            .map(|i| {
                let c = self.cobertura[i].take().unwrap_or_else(|| Box::new([0; LADO * LADO]));
                (i, c, self.borroso[i].take(), capa.bloques[i].clone())
            })
            .collect();
        let (base, tinta, opacidad) = (&self.base, self.tinta, self.punta.opacidad);
        let fuente = self.fuente.as_ref().unwrap_or(base);
        let hecho: Vec<_> = trabajo
            .into_par_iter()
            .map(|(i, mut cob, mut borroso, mut bloque)| {
                let ab = base.area_bloque(i);
                let z = ab.cortar(caja);
                for y in z.y0..z.y1 {
                    for x in z.x0..z.x1 {
                        let k = (y - ab.y0) as usize * LADO + (x - ab.x0) as usize;
                        let c = cubre(x, y);
                        if c <= cob[k] {
                            continue;
                        }
                        cob[k] = c;
                        let mut f = div255(c as u32 * opacidad as u32);
                        if let Some(s) = sel {
                            f = div255(f * s.en(x, y) as u32);
                        }
                        let f = f as u8;
                        if f == 0 {
                            continue;
                        }
                        let p = base.bloques[i].0[k];
                        let nuevo = match tinta {
                            Tinta::Color(c) => sobre(p, con_alfa(c, f), Mezcla::Normal),
                            Tinta::Borrar => con_alfa(p, 255 - f),
                            Tinta::Clonar { dx, dy } => {
                                sobre(p, con_alfa(fuente.px(x + dx, y + dy), f), Mezcla::Normal)
                            }
                            Tinta::Difuminar { sigma } => {
                                let b = borroso.get_or_insert_with(|| bloque_borroso(base, i, sigma));
                                interpolar(p, b.0[k], f)
                            }
                        };
                        Arc::make_mut(&mut bloque).0[k] = nuevo;
                    }
                }
                (i, cob, borroso, bloque)
            })
            .collect();
        for (i, c, b, bloque) in hecho {
            self.cobertura[i] = Some(c);
            self.borroso[i] = b;
            capa.bloques[i] = bloque;
        }
    }
}

fn bloque_borroso(base: &Capa, i: usize, sigma: f32) -> Box<Bloque> {
    let ab = base.area_bloque(i);
    let r = desenfocar(base, ab.cortar(base.area()), sigma, Borde::Extender);
    let mut b = Box::new(Bloque([crate::NADA; LADO * LADO]));
    let z = ab.cortar(base.area());
    for y in z.y0..z.y1 {
        for x in z.x0..z.x1 {
            b.0[(y - ab.y0) as usize * LADO + (x - ab.x0) as usize] = r.en(x, y);
        }
    }
    b
}
