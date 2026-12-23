//! Photoshop (.psd y .psb): las capas si se pueden reproducir bien, y si no la imagen que
//! Photoshop guarda ya compuesta.
use super::{Res, medir, una_capa};
use crate::fallos::danada;
use crate::mezcla::div255;
use crate::{Capa, Documento, Mezcla, NADA, Px};
use rayon::prelude::*;
use std::io::Read;

struct Lector<'a> {
    b: &'a [u8],
    /// PSB, la variante para imagenes enormes: varios largos ocupan el doble.
    grande: bool,
}

impl<'a> Lector<'a> {
    fn tomar(&mut self, n: usize) -> Res<&'a [u8]> {
        let (a, b) = self.b.split_at_checked(n).ok_or_else(|| danada(""))?;
        self.b = b;
        Ok(a)
    }
    fn num(&mut self, n: usize) -> Res<usize> {
        Ok(self.tomar(n)?.iter().fold(0, |s, b| s << 8 | *b as usize))
    }
    fn i32(&mut self) -> Res<i32> {
        Ok(self.num(4)? as u32 as i32)
    }
    fn largo(&mut self) -> Res<usize> {
        self.num(if self.grande { 8 } else { 4 })
    }
    /// Un trozo precedido por su largo.
    fn parte(&mut self, n: usize) -> Res<Lector<'a>> {
        let n = self.num(n)?;
        Ok(Lector { b: self.tomar(n)?, grande: self.grande })
    }
    fn parte_larga(&mut self) -> Res<Lector<'a>> {
        self.parte(if self.grande { 8 } else { 4 })
    }
    /// Bloques con etiqueta: `8BIM`, clave, largo y datos.
    fn etiqueta(&mut self) -> Option<(&'a [u8], Lector<'a>)> {
        let firma = self.tomar(4).ok()?;
        if firma != b"8BIM" && firma != b"8B64" {
            return None;
        }
        let clave = self.tomar(4).ok()?;
        let dobles = [b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2"];
        let doble = self.grande && dobles.iter().any(|d| *d == clave);
        let p = self.parte(if doble { 8 } else { 4 }).ok()?;
        _ = self.tomar(p.b.len() % 2);
        Some((clave, p))
    }
}

struct Archivo {
    w: usize,
    h: usize,
    bytes: usize,
    modo: usize,
    paleta: Vec<u8>,
}

#[derive(Default)]
struct Registro {
    /// Arriba, izquierda, abajo, derecha.
    caja: [i32; 4],
    canales: Vec<(i16, usize)>,
    modo: [u8; 4],
    opacidad: u8,
    recorta: bool,
    oculta: bool,
    nombre: String,
    mascara: Option<([i32; 4], u8)>,
    /// 1 y 2: carpeta; 3: donde termina.
    grupo: usize,
}

fn lados([y0, x0, y1, x1]: [i32; 4]) -> Res<(usize, usize)> {
    let (w, h) = (x1.checked_sub(x0), y1.checked_sub(y0));
    match (w.and_then(|v| usize::try_from(v).ok()), h.and_then(|v| usize::try_from(v).ok())) {
        (Some(w), Some(h)) if w <= 30000 && h <= 30000 => Ok((w, h)),
        _ => Err(danada("")),
    }
}

/// Descomprime PackBits en `sale`.
fn packbits(mut b: &[u8], sale: &mut [u8]) {
    let mut i = 0;
    while let [n, resto @ ..] = b
        && i < sale.len()
    {
        b = resto;
        let n = *n as i8 as i32;
        if n >= 0 {
            let k = (n as usize + 1).min(b.len()).min(sale.len() - i);
            sale[i..i + k].copy_from_slice(&b[..k]);
            b = &b[k..];
            i += k;
        } else if n != -128 {
            let [v, resto @ ..] = b else { return };
            let k = (1 - n as isize) as usize;
            let fin = (i + k).min(sale.len());
            sale[i..fin].fill(*v);
            b = resto;
            i = fin;
        }
    }
}

/// Lee `planos` planos seguidos de `w` x `h` y los deja en 8 bits.
fn planos(mut l: Lector, w: usize, h: usize, planos: usize, bytes: usize) -> Res<Vec<u8>> {
    let (fila, filas) = (w * bytes, h * planos);
    let tipo = l.num(2)?;
    if filas == 0 || fila == 0 {
        return Ok(vec![]);
    }
    let mut v = match tipo {
        0 => l.tomar(fila * filas)?.to_vec(),
        1 => {
            let n = if l.grande { 4 } else { 2 };
            let largos = (0..filas).map(|_| l.num(n)).collect::<Res<Vec<_>>>()?;
            let trozos = largos.into_iter().map(|n| l.tomar(n)).collect::<Res<Vec<_>>>()?;
            let mut v = vec![0; fila * filas];
            v.par_chunks_mut(fila).zip(trozos).for_each(|(s, e)| packbits(e, s));
            v
        }
        2 | 3 => {
            let mut v = vec![0; fila * filas];
            flate2::read::ZlibDecoder::new(l.b).read_exact(&mut v).map_err(danada)?;
            if tipo == 3 {
                // Cada valor es la diferencia con el anterior de su fila.
                v.par_chunks_mut(fila).for_each(|f| {
                    let mut antes = 0u16;
                    for p in f.chunks_mut(bytes) {
                        let d = p.iter().fold(0, |s, b| s << 8 | *b as u16);
                        antes = antes.wrapping_add(d);
                        if let [a, b] = p { [*a, *b] = antes.to_be_bytes() } else { p[0] = antes as u8 }
                    }
                });
            }
            v
        }
        _ => return Err(danada("")),
    };
    if bytes == 2 {
        // Photoshop usa 0..32768 solo por dentro; en el archivo llega hasta 65535.
        v = v.par_chunks(2).map(|p| ((u16::from_be_bytes([p[0], p[1]]) as u32 * 255 + 32767) / 65535) as u8).collect();
    }
    Ok(v)
}

impl Archivo {
    /// Cuantos canales son de color.
    fn colores(&self) -> usize {
        match self.modo {
            3 => 3,
            4 => 4,
            _ => 1,
        }
    }

    fn color(&self, c: impl Fn(usize) -> u8) -> [u8; 3] {
        match self.modo {
            3 => [c(0), c(1), c(2)],
            // La tinta va invertida: 255 es nada.
            4 => [0, 1, 2].map(|i| div255(c(i) as u32 * c(3) as u32) as u8),
            2 => [0, 256, 512].map(|i| self.paleta[i + c(0) as usize]),
            _ => [c(0); 3],
        }
    }

    fn registro(&self, l: &mut Lector) -> Res<Registro> {
        let mut r = Registro::default();
        for v in &mut r.caja {
            *v = l.i32()?;
        }
        for _ in 0..l.num(2)? {
            r.canales.push((l.num(2)? as u16 as i16, l.largo()?));
        }
        l.tomar(4)?;
        r.modo = l.tomar(4)?.try_into().unwrap();
        r.opacidad = l.num(1)? as u8;
        r.recorta = l.num(1)? != 0;
        r.oculta = l.num(1)? & 2 != 0;
        l.tomar(1)?;
        let mut x = l.parte(4)?;
        let mut m = x.parte(4)?;
        if m.b.len() >= 18 {
            let caja = [m.i32()?, m.i32()?, m.i32()?, m.i32()?];
            let (fuera, marcas) = (m.num(1)? as u8, m.num(1)?);
            r.mascara = (marcas & 2 == 0).then_some((caja, fuera));
        }
        x.parte(4)?;
        let n = x.num(1)?;
        r.nombre = String::from_utf8_lossy(x.tomar(n)?).into();
        _ = x.tomar((4 - (n + 1) % 4) % 4);
        while let Some((clave, mut d)) = x.etiqueta() {
            match clave {
                b"luni" => {
                    let n = d.num(4)?;
                    let v: Vec<u16> = d.b.chunks_exact(2).take(n).map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
                    r.nombre = String::from_utf16_lossy(&v).trim_end_matches('\0').into();
                }
                b"lsct" | b"lsdk" => r.grupo = d.num(4)?,
                _ => {}
            }
        }
        Ok(r)
    }

    /// Las capas, de abajo hacia arriba. `None` si alguna usa algo que aqui no existe.
    fn capas(&self, mut l: Lector) -> Res<Option<Vec<Capa>>> {
        if l.b.is_empty() {
            return Ok(None);
        }
        let n = (l.num(2)? as u16 as i16).unsigned_abs() as usize;
        let regs = (0..n).map(|_| self.registro(&mut l)).collect::<Res<Vec<_>>>()?;
        let mut datos = vec![];
        for r in &regs {
            let c = r.canales.iter().map(|c| Ok((c.0, Lector { b: l.tomar(c.1)?, grande: l.grande })));
            datos.push(c.collect::<Res<Vec<_>>>()?);
        }
        let mut capas = vec![];
        // De arriba hacia abajo cada carpeta llega antes que lo que contiene.
        let mut carpetas: Vec<bool> = vec![];
        for (r, d) in regs.iter().zip(datos).rev() {
            let visible = !r.oculta && carpetas.iter().all(|v| *v);
            match r.grupo {
                1 | 2 if r.opacidad != 255 && !r.oculta => return Ok(None),
                1 | 2 => carpetas.push(!r.oculta),
                3 => _ = carpetas.pop(),
                _ => {
                    let Some(modo) = modo(&r.modo).filter(|_| !r.recorta) else { return Ok(None) };
                    let mut c = self.capa(r, d)?;
                    (c.mezcla, c.opacidad, c.visible) = (modo, r.opacidad, visible);
                    capas.push(c);
                }
            }
        }
        capas.reverse();
        Ok((!capas.is_empty()).then_some(capas))
    }

    fn capa(&self, r: &Registro, datos: Vec<(i16, Lector)>) -> Res<Capa> {
        let (w, h) = lados(r.caja)?;
        let mut color = vec![vec![]; self.colores()];
        let (mut alfa, mut mascara) = (vec![], None);
        for (id, l) in datos {
            match id {
                -2 if r.mascara.is_some() => {
                    let (caja, fuera) = r.mascara.unwrap();
                    let (mw, mh) = lados(caja)?;
                    mascara = Some((planos(l, mw, mh, 1, self.bytes)?, caja, mw, fuera));
                }
                -1 => alfa = planos(l, w, h, 1, self.bytes)?,
                i if (0..self.colores() as i16).contains(&i) => color[i as usize] = planos(l, w, h, 1, self.bytes)?,
                _ => {}
            }
        }
        if color.iter().any(|c| c.len() != w * h) {
            return Err(danada(""));
        }
        let [y0, x0, ..] = r.caja;
        let mut pix = vec![NADA; self.w * self.h];
        pix.par_chunks_mut(self.w).enumerate().for_each(|(y, fila)| {
            let Some(cy) = usize::try_from(y as i32 - y0).ok().filter(|v| *v < h) else { return };
            for (x, p) in fila.iter_mut().enumerate() {
                let Some(cx) = usize::try_from(x as i32 - x0).ok().filter(|v| *v < w) else { continue };
                let i = cy * w + cx;
                let mut a = alfa.get(i).copied().unwrap_or(255);
                if let Some((m, [my, mx, ..], mw, fuera)) = &mascara {
                    let (qx, qy) = (x as i32 - mx, y as i32 - my);
                    let dentro = qx >= 0 && qy >= 0 && (qx as usize) < *mw;
                    let v = dentro.then(|| m.get(qy as usize * mw + qx as usize)).flatten().unwrap_or(fuera);
                    a = div255(a as u32 * *v as u32) as u8;
                }
                if a > 0 {
                    let [r, g, b] = self.color(|k| color[k][i]);
                    *p = [r, g, b, a];
                }
            }
        });
        Ok(Capa::desde_pixeles(r.nombre.as_str(), self.w, self.h, &pix))
    }
}

fn modo(clave: &[u8; 4]) -> Option<Mezcla> {
    Some(match clave {
        // ImageMagick lo escribe al reves.
        b"norm" | b"mron" => Mezcla::Normal,
        b"mul " => Mezcla::Multiplicar,
        b"scrn" => Mezcla::Trama,
        b"over" => Mezcla::Superponer,
        b"dark" => Mezcla::Oscurecer,
        b"lite" => Mezcla::Aclarar,
        b"lddg" => Mezcla::Sumar,
        b"diff" => Mezcla::Diferencia,
        b"idiv" => Mezcla::Quemar,
        b"div " => Mezcla::Sobreexponer,
        _ => return None,
    })
}

/// Compara lo que se ve sobre blanco; tolera el redondeo de cada programa.
fn parecidas(a: &[Px], b: &[Px]) -> bool {
    let blanco = |p: &Px, i: usize| (p[i] as i32 * p[3] as i32 + 255 * (255 - p[3] as i32)) / 255;
    let mal = |(a, b): &(&Px, &Px)| (0..3).any(|i| (blanco(a, i) - blanco(b, i)).abs() > 12);
    a.iter().zip(b).filter(mal).count() * 200 <= a.len()
}

pub fn leer(datos: &[u8]) -> Res<Documento> {
    let mut l = Lector { b: datos, grande: false };
    l.tomar(4)?;
    l.grande = l.num(2)? == 2;
    l.tomar(6)?;
    let (canales, h, w) = (l.num(2)?, l.num(4)?, l.num(4)?);
    let (w, h) = medir(w, h)?;
    let (bits, modo) = (l.num(2)?, l.num(2)?);
    let paleta = l.parte(4)?.b.to_vec();
    if !matches!(bits, 8 | 16) || !matches!(modo, 1..=4 | 8) || (modo == 2 && paleta.len() < 768) {
        return Err(
            "Usa una variante de PSD que no se puede leer: solo se admiten RGB, grises y CMYK de 8 o 16 bits.".into()
        );
    }
    let a = Archivo { w, h, bytes: bits / 8, modo, paleta };
    if canales < a.colores() || canales > 56 {
        return Err(danada(""));
    }

    let (mut ppp, mut compuesta) = (None, true);
    let mut rec = l.parte(4)?;
    while rec.tomar(4).is_ok_and(|f| f == b"8BIM") {
        let id = rec.num(2)?;
        let n = rec.num(1)?;
        rec.tomar(n + (n + 1) % 2)?;
        let mut d = rec.parte(4)?;
        _ = rec.tomar(d.b.len() % 2);
        match id {
            0x03ED => ppp = Some(d.num(4)? as f32 / 65536.0),
            // Sin "maxima compatibilidad" la imagen compuesta esta vacia.
            0x0421 if d.b.len() > 4 => compuesta = d.b[4] != 0,
            _ => {}
        }
    }

    let mut s = l.parte_larga()?;
    let mut capas = Ok(None);
    if !s.b.is_empty() {
        capas = s.parte_larga().and_then(|p| a.capas(p));
        // En 16 bits las capas van en un bloque aparte.
        if matches!(capas, Ok(None)) && s.parte(4).is_ok() {
            while let Some((clave, d)) = s.etiqueta() {
                if clave == b"Lr16" {
                    capas = a.capas(d);
                }
            }
        }
    }

    let n = canales.min(a.colores() + 1);
    let v = planos(Lector { b: l.b, grande: l.grande }, w, h, canales, a.bytes);
    let junta: Res<Vec<Px>> = v.map(|v| {
        let hay_alfa = n > a.colores() && !matches!(capas, Ok(None));
        let px = |i: usize| {
            let [r, g, b] = a.color(|k| v[k * w * h + i]);
            let t = if hay_alfa { v[a.colores() * w * h + i] } else { 255 };
            // Viene mezclada con blanco: se le quita.
            let sin = |c: u8| match t {
                0 => 0,
                t => ((c as i32 - 255 + t as i32) * 255 / t as i32).clamp(0, 255) as u8,
            };
            if t == 0 { NADA } else { [sin(r), sin(g), sin(b), t] }
        };
        (0..w * h).into_par_iter().map(px).collect()
    });
    let mut d = match (capas, junta) {
        (Ok(Some(c)), Err(_)) => Documento::de_capas(w, h, c),
        (Ok(Some(c)), Ok(j)) => {
            let d = Documento::de_capas(w, h, c);
            if !compuesta || parecidas(&d.componer().pixeles(), &j) { d } else { una_capa(w, h, &j) }
        }
        (_, j) => una_capa(w, h, &j?),
    };
    d.ppp = ppp.filter(|v| (1.0..=10000.0).contains(v)).unwrap_or(d.ppp);
    Ok(d)
}
