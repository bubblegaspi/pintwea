//! AVIF: imagen AV1 (`rav1d`) dentro de un envoltorio HEIF (`avif-parse`).
use super::{Res, medir, una_capa};
use crate::fallos::danada;
use crate::mezcla::despremultiplicar;
use crate::{Documento, Px};
use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::headers::*;
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib::*;
use rayon::prelude::*;
use std::mem::MaybeUninit;
use std::ptr::{NonNull, copy_nonoverlapping};

struct Decodificador(Option<Dav1dContext>);

impl Drop for Decodificador {
    fn drop(&mut self) {
        // SAFETY: el contexto lo creo `dav1d_open` y no se vuelve a usar.
        unsafe { dav1d_close(Some(NonNull::from(&mut self.0))) };
    }
}

struct Imagen(Dav1dPicture);

impl Drop for Imagen {
    fn drop(&mut self) {
        // SAFETY: la imagen es valida (o vacia) y no se vuelve a usar.
        unsafe { dav1d_picture_unref(Some(NonNull::from(&mut self.0))) };
    }
}

impl Decodificador {
    fn nuevo() -> Res<Self> {
        let mut op = MaybeUninit::<Dav1dSettings>::uninit();
        let mut c = Self(None);
        // SAFETY: `dav1d_default_settings` rellena todos los campos antes de usarlos.
        let r = unsafe {
            dav1d_default_settings(NonNull::from(&mut op).cast());
            let op = op.assume_init_mut();
            op.n_threads = rayon::current_num_threads().min(32) as _;
            op.max_frame_delay = 1;
            dav1d_open(Some(NonNull::from(&mut c.0)), Some(NonNull::from(op)))
        };
        if r.0 == 0 { Ok(c) } else { Err("No se pudo preparar el lector de AVIF.".into()) }
    }

    fn siguiente(&self) -> Option<Imagen> {
        let mut p = Imagen(Dav1dPicture::default());
        // SAFETY: el contexto sigue abierto y `p` es una imagen vacia valida.
        let r = unsafe { dav1d_get_picture(self.0, Some(NonNull::from(&mut p.0))) };
        (r.0 == 0).then_some(p)
    }

    fn leer(&self, av1: &[u8]) -> Res<Imagen> {
        let mut d = Dav1dData::default();
        // SAFETY: el buffer que se pide mide justo `av1.len()`.
        unsafe {
            let b = NonNull::new(dav1d_data_create(Some(NonNull::from(&mut d)), av1.len()));
            let b = b.ok_or("No hay memoria suficiente para abrir la imagen.")?;
            copy_nonoverlapping(av1.as_ptr(), b.as_ptr(), av1.len());
        }
        // Una imagen progresiva da varias; la ultima es la completa.
        let mut ultima = None;
        let bien = loop {
            // SAFETY: `d` y el contexto son validos; al aceptarlo, el decodificador se queda el buffer.
            if unsafe { dav1d_send_data(self.0, Some(NonNull::from(&mut d))) }.0 == 0 {
                break true;
            }
            match self.siguiente() {
                Some(i) => ultima = Some(i),
                None => break false,
            }
        };
        // SAFETY: `d` es valido, este o no vacio.
        unsafe { dav1d_data_unref(Some(NonNull::from(&mut d))) };
        while bien && let Some(i) = self.siguiente() {
            ultima = Some(i);
        }
        ultima.ok_or_else(|| danada(""))
    }
}

/// Un plano de la imagen, de 8 bits o de 10/12 en dos bytes.
struct Plano<'a> {
    b: &'a [u8],
    paso: usize,
    w: usize,
    h: usize,
    ancho: bool,
}

impl Plano<'_> {
    #[inline]
    fn en(&self, x: usize, y: usize) -> f32 {
        let (x, y) = (x.min(self.w - 1), y.min(self.h - 1));
        if self.ancho {
            let i = y * self.paso + x * 2;
            u16::from_ne_bytes([self.b[i], self.b[i + 1]]) as f32
        } else {
            self.b[y * self.paso + x] as f32
        }
    }

    /// Color submuestreado: `x`, `y` son del plano grande; se interpola entre los vecinos.
    #[inline]
    fn suave(&self, x: usize, y: usize, sx: usize, sy: usize) -> f32 {
        let eje = |v: usize, s: usize| {
            if s == 0 {
                return (v, v, 0.0);
            }
            let c = v / 2;
            if v.is_multiple_of(2) { (c.saturating_sub(1), c, 0.75) } else { (c, c + 1, 0.25) }
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (eje(x, sx), eje(y, sy));
        let fila = |y| self.en(x0, y) * (1.0 - fx) + self.en(x1, y) * fx;
        if y0 == y1 { fila(y0) } else { fila(y0) * (1.0 - fy) + fila(y1) * fy }
    }
}

impl Imagen {
    fn medidas(&self) -> Res<(usize, usize)> {
        medir(self.0.p.w, self.0.p.h)
    }

    fn submuestreo(&self) -> (usize, usize) {
        match self.0.p.layout {
            DAV1D_PIXEL_LAYOUT_I420 => (1, 1),
            DAV1D_PIXEL_LAYOUT_I422 => (1, 0),
            _ => (0, 0),
        }
    }

    fn plano(&self, n: usize) -> Res<Plano<'_>> {
        let (w, h) = self.medidas()?;
        let (sx, sy) = if n == 0 { (0, 0) } else { self.submuestreo() };
        let (w, h) = ((w + sx) >> sx, (h + sy) >> sy);
        let ancho = self.0.p.bpc > 8;
        let paso = usize::try_from(self.0.stride[n.min(1)]).unwrap_or(0);
        let datos = self.0.data[n].filter(|_| paso >= w << ancho as usize).ok_or_else(|| danada(""))?;
        // SAFETY: cada plano tiene `h` filas de `paso` bytes y vive tanto como la imagen.
        let b = unsafe { std::slice::from_raw_parts(datos.as_ptr().cast::<u8>(), paso * h) };
        Ok(Plano { b, paso, w, h, ancho })
    }

    fn cabecera(&self) -> Option<&Dav1dSequenceHeader> {
        // SAFETY: la cabecera pertenece a la imagen y vive tanto como ella.
        self.0.seq_hdr.map(|c| unsafe { c.as_ref() })
    }

    /// Lo que se resta y por lo que se multiplica para llevar (luz, color) a 0..1 y -0,5..0,5.
    fn rango(&self) -> [(f32, f32); 2] {
        let k = (1u32 << (self.0.p.bpc - 8)) as f32;
        let tope = (1u32 << self.0.p.bpc) as f32 - 1.0;
        if self.cabecera().is_some_and(|c| c.color_range != 0) {
            [(0.0, 1.0 / tope), (128.0 * k, 1.0 / tope)]
        } else {
            [(16.0 * k, 1.0 / (219.0 * k)), (128.0 * k, 1.0 / (224.0 * k))]
        }
    }
}

pub fn leer(mut datos: &[u8]) -> Res<Documento> {
    let a = avif_parse::read_avif(&mut datos).map_err(danada)?;
    let dec = Decodificador::nuevo()?;
    let img = dec.leer(&a.primary_item)?;
    let (w, h) = img.medidas()?;
    let alfa = a.alpha_item.as_ref().map(|d| dec.leer(d)).transpose()?;
    if alfa.as_ref().is_some_and(|i| i.medidas() != Ok((w, h))) {
        return Err(danada(""));
    }
    let alfa = alfa.as_ref().map(|i| Ok::<_, String>((i.plano(0)?, i.rango()[0]))).transpose()?;
    let luz = img.plano(0)?;
    let gris = img.0.p.layout == DAV1D_PIXEL_LAYOUT_I400;
    let color = if gris { None } else { Some((img.plano(1)?, img.plano(2)?)) };
    let (sx, sy) = img.submuestreo();
    let [(y0, ky), (c0, kc)] = img.rango();
    let matriz = img.cabecera().map_or(DAV1D_MC_BT601, |c| c.mtrx);
    // Peso del rojo y del azul en la luz.
    let (kr, kb) = match matriz {
        DAV1D_MC_BT709 => (0.2126, 0.0722),
        DAV1D_MC_BT2020_NCL | DAV1D_MC_BT2020_CL => (0.2627, 0.0593),
        DAV1D_MC_SMPTE240 => (0.212, 0.087),
        _ => (0.299, 0.114),
    };
    let kg = 1.0 - kr - kb;

    let mut pix: Vec<Px> = vec![[0; 4]; w * h];
    pix.par_chunks_mut(w).enumerate().for_each(|(y, fila)| {
        for (x, p) in fila.iter_mut().enumerate() {
            let l = (luz.en(x, y) - y0) * ky;
            let c = match &color {
                None => [l; 3],
                // En RGB los planos son verde, azul y rojo.
                Some((u, v)) if matriz == DAV1D_MC_IDENTITY => [(v.en(x, y) - y0) * ky, l, (u.en(x, y) - y0) * ky],
                Some((u, v)) => {
                    let u = (u.suave(x, y, sx, sy) - c0) * kc;
                    let v = (v.suave(x, y, sx, sy) - c0) * kc;
                    if matriz == DAV1D_MC_SMPTE_YCGCO {
                        [l - u + v, l + u, l - u - v]
                    } else {
                        let (r, b) = (l + 2.0 * (1.0 - kr) * v, l + 2.0 * (1.0 - kb) * u);
                        [r, (l - kr * r - kb * b) / kg, b]
                    }
                }
            };
            let c = c.map(|c| c.clamp(0.0, 1.0) * 255.0);
            let t = alfa.as_ref().map_or(1.0, |(a, (a0, ka))| ((a.en(x, y) - a0) * ka).clamp(0.0, 1.0)) * 255.0;
            *p = if a.premultiplied_alpha {
                despremultiplicar([c[0], c[1], c[2], t])
            } else {
                [c[0], c[1], c[2], t].map(|v| (v + 0.5) as u8)
            };
        }
    });
    Ok(una_capa(w, h, &pix))
}
