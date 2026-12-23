use crate::efectos;
use crate::mezcla::{despremultiplicar, premultiplicar};
use crate::tonos::{self, Curvas, Niveles};
use crate::{Area, Capa, Mascara, NADA, Px};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Que ven los desenfoques mas alla del borde de la imagen.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Borde {
    /// Se repite el ultimo pixel.
    #[default]
    Extender,
    Reflejar,
    Transparente,
}

impl Borde {
    /// Posicion dentro de 0..n de la que se lee `i`. `Transparente` lo resuelve quien llama.
    #[inline]
    pub(crate) fn indice(self, i: isize, n: isize) -> usize {
        if self == Borde::Reflejar {
            let m = i.rem_euclid(2 * n);
            m.min(2 * n - 1 - m) as usize
        } else {
            i.clamp(0, n - 1) as usize
        }
    }
}

/// Hacia donde se estira el desenfoque de zoom.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Direccion {
    #[default]
    Fuera,
    Dentro,
    Ambas,
}

/// Desenfoque gaussiano (tres pasadas de caja, tarda lo mismo con cualquier radio).
/// Los bordes repiten el ultimo pixel.
pub fn gauss(v: &mut Vec<[f32; 4]>, w: usize, h: usize, sigma: f32) {
    gauss_con(v, w, h, sigma, Borde::Extender);
}

fn gauss_con(v: &mut Vec<[f32; 4]>, w: usize, h: usize, sigma: f32, borde: Borde) {
    if sigma <= 0.0 || w == 0 || h == 0 {
        return;
    }
    let radio = ((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0;
    filas(v, w, radio, borde);
    let mut t = trasponer(v, w, h);
    filas(&mut t, h, radio, borde);
    *v = trasponer(&t, h, w);
}

fn filas(v: &mut [[f32; 4]], w: usize, radio: f32, borde: Borde) {
    let m = radio.floor() as isize;
    let f = radio - m as f32;
    let k = 1.0 / (2.0 * radio + 1.0);
    // Con borde transparente se agrega sitio para lo que se derrama entre una pasada y otra.
    let margen = if borde == Borde::Transparente { 3 * (m as usize + 1) } else { 0 };
    let n = w + 2 * margen;
    v.par_chunks_mut(w).for_each_init(
        || (vec![[0f32; 4]; n], vec![[0f32; 4]; n]),
        |(tmp, ancha), original| {
            let fila: &mut [[f32; 4]] = if margen == 0 {
                &mut *original
            } else {
                ancha.fill([0.0; 4]);
                ancha[margen..margen + w].copy_from_slice(original);
                &mut ancha[..]
            };
            for _ in 0..3 {
                tmp.copy_from_slice(fila);
                // El borde se decide fuera del bucle: la caja corre lo mismo que sin opciones.
                if borde == Borde::Reflejar {
                    caja(fila, m, f, k, |i| tmp[borde.indice(i, n as isize)]);
                } else {
                    caja(fila, m, f, k, |i| tmp[i.clamp(0, n as isize - 1) as usize]);
                }
            }
            if margen > 0 {
                original.copy_from_slice(&ancha[margen..margen + w]);
            }
        },
    );
}

/// Una pasada de caja de radio `m + f`; `en(i)` da la entrada, tambien fuera de la fila.
#[inline]
fn caja(sale: &mut [[f32; 4]], m: isize, f: f32, k: f32, en: impl Fn(isize) -> [f32; 4]) {
    let mut suma = [0f64; 4];
    for i in -m..=m {
        let p = en(i);
        for c in 0..4 {
            suma[c] += p[c] as f64;
        }
    }
    for (i, sale) in sale.iter_mut().enumerate() {
        let i = i as isize;
        let (a, b, viejo) = (en(i - m - 1), en(i + m + 1), en(i - m));
        for c in 0..4 {
            sale[c] = (suma[c] as f32 + f * (a[c] + b[c])) * k;
            suma[c] += (b[c] - viejo[c]) as f64;
        }
    }
}

fn trasponer(v: &[[f32; 4]], w: usize, h: usize) -> Vec<[f32; 4]> {
    const B: usize = 32;
    let mut r = vec![[0f32; 4]; v.len()];
    r.par_chunks_mut(h * B).enumerate().for_each(|(j, franja)| {
        let x0 = j * B;
        for y0 in (0..h).step_by(B) {
            for (dx, fila) in franja.chunks_mut(h).enumerate() {
                for y in y0..(y0 + B).min(h) {
                    fila[y] = v[y * w + x0 + dx];
                }
            }
        }
    });
    r
}

/// Trozo de imagen con su posicion en el lienzo.
pub struct Recorte {
    pub area: Area,
    pub pix: Vec<Px>,
}

impl Recorte {
    #[inline]
    pub fn en(&self, x: i32, y: i32) -> Px {
        self.pix[(y - self.area.y0) as usize * self.area.ancho() + (x - self.area.x0) as usize]
    }
}

/// Desenfoca solo `area`, leyendo el margen necesario alrededor.
pub fn desenfocar(base: &Capa, area: Area, sigma: f32, borde: Borde) -> Recorte {
    let area = area.crecer((sigma * 3.0).ceil() as i32 + 2).cortar(base.area());
    let mut v: Vec<_> = base.extraer(area).par_iter().map(|&p| premultiplicar(p)).collect();
    gauss_con(&mut v, area.ancho(), area.alto(), sigma, borde);
    Recorte { area, pix: v.par_iter().map(|&p| despremultiplicar(p)).collect() }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ajuste {
    Desenfoque {
        radio: f32,
        borde: Borde,
    },
    Enfocar {
        radio: f32,
        cantidad: f32,
    },
    /// Angulo en grados.
    Movimiento {
        angulo: f32,
        distancia: f32,
        centrado: bool,
        /// De 1 a 10: cuantas muestras se toman. 5 es una por pixel de recorrido.
        calidad: u32,
        borde: Borde,
    },
    /// Los centros van de -100 a 100 desde el medio de la imagen.
    Radial {
        angulo: f32,
        centro: [f32; 2],
        /// Gira hacia los dos lados en lugar de uno solo.
        centrado: bool,
        calidad: u32,
        borde: Borde,
    },
    Zoom {
        cantidad: f32,
        centro: [f32; 2],
        direccion: Direccion,
        calidad: u32,
        borde: Borde,
    },
    Lente {
        radio: f32,
        brillo: f32,
        /// Lados del diafragma; menos de 3 es un circulo.
        lados: u32,
        /// Grados.
        giro: f32,
        /// De 1 a 10: parte de las filas de la forma que se leen. 10 son todas.
        calidad: u32,
        borde: Borde,
    },
    Superficie {
        radio: f32,
        umbral: f32,
    },
    Fragmentos {
        cantidad: f32,
        distancia: f32,
        giro: f32,
    },
    Mediana {
        radio: f32,
        percentil: f32,
    },
    /// Todo de 0 a 100.
    Ruido {
        intensidad: f32,
        saturacion: f32,
        cobertura: f32,
        semilla: u32,
    },
    ReducirRuido {
        radio: f32,
        fuerza: f32,
    },
    Pixelar {
        lado: i32,
    },
    /// Ambos de -100 a 100.
    BrilloContraste {
        brillo: f32,
        contraste: f32,
    },
    /// Tono en grados; saturacion y luz de -100 a 100.
    TonoSaturacion {
        tono: f32,
        saturacion: f32,
        luz: f32,
    },
    Invertir,
    Grises,
    Sepia,
    Curvas(Curvas),
    Niveles(Niveles),
}

impl Ajuste {
    pub fn nombre(&self) -> &'static str {
        match self {
            Ajuste::Desenfoque { .. } => "Desenfoque gaussiano",
            Ajuste::Enfocar { .. } => "Enfocar",
            Ajuste::Movimiento { .. } => "Desenfoque de movimiento",
            Ajuste::Radial { .. } => "Desenfoque radial",
            Ajuste::Zoom { .. } => "Desenfoque de zoom",
            Ajuste::Lente { .. } => "Desenfoque de lente",
            Ajuste::Superficie { .. } => "Desenfoque de superficie",
            Ajuste::Fragmentos { .. } => "Fragmentos",
            Ajuste::Mediana { .. } => "Mediana",
            Ajuste::Ruido { .. } => "Agregar ruido",
            Ajuste::ReducirRuido { .. } => "Reducir ruido",
            Ajuste::Pixelar { .. } => "Pixelar",
            Ajuste::BrilloContraste { .. } => "Brillo y contraste",
            Ajuste::TonoSaturacion { .. } => "Tono y saturación",
            Ajuste::Invertir => "Invertir colores",
            Ajuste::Grises => "Blanco y negro",
            Ajuste::Sepia => "Sepia",
            Ajuste::Curvas(_) => "Curvas",
            Ajuste::Niveles(_) => "Niveles",
        }
    }

    /// Escribe en `capa` el resultado de aplicar el ajuste a `base`.
    pub fn aplicar(&self, capa: &mut Capa, base: &Capa, sel: Option<&Mascara>) {
        self.aplicar_cancelable(capa, base, sel, &AtomicBool::new(false));
    }

    /// Si `no` pasa a `true` termina cuanto antes y el resultado no sirve.
    pub fn aplicar_cancelable(&self, capa: &mut Capa, base: &Capa, sel: Option<&Mascara>, no: &AtomicBool) {
        capa.bloques.clone_from(&base.bloques);
        let area = match sel {
            Some(s) => match s.caja() {
                Some(a) => a,
                None => return,
            },
            None => base.area(),
        };
        let u8_ = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u8;
        let color = |f: &(dyn Fn([f32; 3]) -> [f32; 3] + Sync), p: Px| -> Px {
            if p[3] == 0 {
                return p;
            }
            let c = f([p[0] as f32, p[1] as f32, p[2] as f32]);
            [u8_(c[0]), u8_(c[1]), u8_(c[2]), p[3]]
        };
        let gris = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        match *self {
            Ajuste::Desenfoque { radio, borde } => {
                // El radio que ve el usuario equivale a unas dos desviaciones.
                let r = desenfocar(base, area, radio / 2.0, borde);
                capa.aplicar(base, area, sel, |x, y, _| r.en(x, y));
            }
            Ajuste::Enfocar { radio, cantidad } => {
                let r = desenfocar(base, area, radio / 2.0, Borde::Extender);
                let k = cantidad / 100.0;
                capa.aplicar(base, area, sel, |x, y, p| {
                    let b = r.en(x, y);
                    let c = |i: usize| u8_(p[i] as f32 + (p[i] as f32 - b[i] as f32) * k);
                    if p[3] == 0 || b[3] == 0 { p } else { [c(0), c(1), c(2), p[3]] }
                });
            }
            Ajuste::Ruido { intensidad, saturacion, cobertura, semilla } => {
                capa.aplicar(base, area, sel, |x, y, p| {
                    efectos::ruido(x, y, p, intensidad, saturacion, cobertura, semilla)
                });
            }
            Ajuste::Movimiento { .. }
            | Ajuste::Radial { .. }
            | Ajuste::Zoom { .. }
            | Ajuste::Lente { .. }
            | Ajuste::Superficie { .. }
            | Ajuste::Fragmentos { .. }
            | Ajuste::Mediana { .. }
            | Ajuste::ReducirRuido { .. } => {
                let area = area.cortar(base.area());
                let entero = |v: f32| v.round() as i32;
                let r = match *self {
                    Ajuste::Movimiento { angulo, distancia, centrado, calidad, borde } => {
                        efectos::movimiento(base, area, angulo, distancia, centrado, calidad, borde, no)
                    }
                    Ajuste::Radial { angulo, centro, centrado, calidad, borde } => {
                        efectos::radial(base, area, angulo, centro, centrado, calidad, borde, no)
                    }
                    Ajuste::Zoom { cantidad, centro, direccion, calidad, borde } => {
                        efectos::zoom(base, area, cantidad, centro, direccion, calidad, borde, no)
                    }
                    Ajuste::Lente { radio, brillo, lados, giro, calidad, borde } => {
                        efectos::lente(base, area, radio, brillo, lados, giro, calidad, borde, no)
                    }
                    Ajuste::Superficie { radio, umbral } => efectos::superficie(base, area, entero(radio), umbral, no),
                    Ajuste::Fragmentos { cantidad, distancia, giro } => {
                        efectos::fragmentos(base, area, entero(cantidad), distancia, giro, no)
                    }
                    Ajuste::Mediana { radio, percentil } => efectos::mediana(base, area, entero(radio), percentil, no),
                    Ajuste::ReducirRuido { radio, fuerza } => {
                        efectos::reducir_ruido(base, area, entero(radio), fuerza, no)
                    }
                    _ => unreachable!(),
                };
                if !no.load(Relaxed) {
                    capa.aplicar(base, area, sel, |x, y, _| r.en(x, y));
                }
            }
            Ajuste::Pixelar { lado } => {
                let lado = lado.max(1);
                let bw = (base.w as i32 + lado - 1) / lado;
                let bh = (base.h as i32 + lado - 1) / lado;
                let medias: Vec<Px> = (0..bw * bh)
                    .into_par_iter()
                    .map(|i| {
                        let (x, y) = (i % bw * lado, i / bw * lado);
                        let z = Area::new(x, y, x + lado, y + lado).cortar(base.area());
                        let mut s = [0f32; 4];
                        for y in z.y0..z.y1 {
                            for x in z.x0..z.x1 {
                                let p = premultiplicar(base.px(x, y));
                                (0..4).for_each(|c| s[c] += p[c]);
                            }
                        }
                        let n = (z.ancho() * z.alto()) as f32;
                        despremultiplicar(s.map(|v| v / n))
                    })
                    .collect();
                capa.aplicar(base, area, sel, |x, y, _| medias[(y / lado * bw + x / lado) as usize]);
            }
            Ajuste::BrilloContraste { brillo, contraste } => {
                let k = if contraste >= 0.0 { 1.0 + contraste / 100.0 * 3.0 } else { 1.0 + contraste / 100.0 };
                let f = move |c: [f32; 3]| c.map(|v| (v - 127.5) * k + 127.5 + brillo * 1.28);
                capa.aplicar(base, area, sel, |_, _, p| color(&f, p));
            }
            Ajuste::TonoSaturacion { tono, saturacion, luz } => {
                let f = move |c: [f32; 3]| {
                    let (h, s, l) = a_hsl(c);
                    let s =
                        if saturacion > 0.0 { s * (1.0 + saturacion / 50.0) } else { s * (1.0 + saturacion / 100.0) };
                    let c = de_hsl((h + tono).rem_euclid(360.0), s.min(1.0), l);
                    let k = luz / 100.0;
                    c.map(|v| if k >= 0.0 { v + (255.0 - v) * k } else { v * (1.0 + k) })
                };
                capa.aplicar(base, area, sel, |_, _, p| color(&f, p));
            }
            Ajuste::Invertir => {
                capa.aplicar(base, area, sel, |_, _, p| {
                    if p[3] == 0 { NADA } else { [255 - p[0], 255 - p[1], 255 - p[2], p[3]] }
                });
            }
            Ajuste::Grises => capa.aplicar(base, area, sel, |_, _, p| color(&|c| [gris(c); 3], p)),
            Ajuste::Sepia => {
                capa.aplicar(base, area, sel, |_, _, p| {
                    color(&|c| [gris(c) * 1.07, gris(c) * 0.87, gris(c) * 0.68], p)
                });
            }
            Ajuste::Curvas(c) => tonos::aplicar(capa, base, area, sel, &c.tablas()),
            Ajuste::Niveles(n) => tonos::aplicar(capa, base, area, sel, &n.tablas()),
        }
    }
}

fn a_hsl(c: [f32; 3]) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn de_hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let v = match (h / 60.0) as i32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    v.map(|v| (v + m) * 255.0)
}
