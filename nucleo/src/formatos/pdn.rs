//! Lector de los archivos de Paint.NET (.pdn).
//!
//! Son `PDN3`, una cabecera XML con una miniatura, un grafo de objetos de .NET (MS-NRBF) que
//! describe el documento, y despues los pixeles de cada capa en trozos comprimidos con gzip.
//! El grafo se lee solo como datos: no se crea ningun tipo ni se ejecuta nada.
use super::{Res, medir};
use crate::fallos::danada;
use crate::{Capa, Documento, Mezcla, Px};
use flate2::read::GzDecoder;
use rayon::prelude::*;
use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;

/// Tope para listas y textos: un archivo danado no debe pedir memoria absurda.
const TOPE: usize = 1 << 20;

#[derive(Clone, Debug)]
enum Valor {
    Nada,
    Nulos(usize),
    Entero(i64),
    Real,
    Texto(Rc<str>),
    Lista(Rc<Vec<Valor>>),
    Objeto(i32),
    Ref(i32),
    Biblioteca,
    Fin,
}

#[derive(Clone, Copy)]
enum Tipo {
    Primitivo(u8),
    Registro,
}

struct Clase {
    nombre: Rc<str>,
    campos: Vec<Rc<str>>,
    tipos: Vec<Tipo>,
}

struct Objeto {
    clase: Rc<Clase>,
    valores: Vec<Valor>,
}

/// Lector del formato binario de .NET.
struct Grafo<'a> {
    b: &'a [u8],
    raiz: i32,
    clases: HashMap<i32, Rc<Clase>>,
    objetos: HashMap<i32, Objeto>,
    otros: HashMap<i32, Valor>,
    hondo: usize,
}

fn mal<T>() -> Res<T> {
    Err(danada(""))
}

impl<'a> Grafo<'a> {
    fn leer(b: &'a [u8]) -> Res<Self> {
        let mut g =
            Self { b, raiz: 0, clases: HashMap::new(), objetos: HashMap::new(), otros: HashMap::new(), hondo: 0 };
        while !matches!(g.registro()?, Valor::Fin) {}
        Ok(g)
    }

    fn tomar(&mut self, n: usize) -> Res<&'a [u8]> {
        let (a, b) = self.b.split_at_checked(n).ok_or_else(|| danada(""))?;
        self.b = b;
        Ok(a)
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.tomar(1)?[0])
    }
    fn i32(&mut self) -> Res<i32> {
        Ok(i32::from_le_bytes(self.tomar(4)?.try_into().unwrap()))
    }
    fn cuantos(&mut self) -> Res<usize> {
        usize::try_from(self.i32()?).ok().filter(|n| *n <= TOPE).ok_or_else(|| danada(""))
    }
    /// El largo va de a 7 bits.
    fn texto(&mut self) -> Res<Rc<str>> {
        let mut n = 0usize;
        for i in 0..5 {
            let c = self.u8()?;
            n |= ((c & 127) as usize) << (7 * i);
            if c < 128 {
                break;
            }
        }
        Ok(String::from_utf8_lossy(self.tomar(n)?).into())
    }

    fn primitivo(&mut self, t: u8) -> Res<Valor> {
        let n = match t {
            1 | 2 | 10 => 1,
            7 | 14 => 2,
            8 | 11 | 15 => 4,
            6 | 9 | 12 | 13 | 16 => 8,
            // Un caracter en UTF-8.
            3 => {
                let c = self.u8()?;
                self.tomar(if c < 0x80 { 0 } else { c.leading_ones() as usize - 1 })?;
                return Ok(Valor::Real);
            }
            5 | 18 => return Ok(Valor::Texto(self.texto()?)),
            17 => return Ok(Valor::Nada),
            _ => return mal(),
        };
        let v = self.tomar(n)?;
        if matches!(t, 6 | 11) {
            return Ok(Valor::Real);
        }
        let mut e = [0; 8];
        e[..n].copy_from_slice(v);
        let e = i64::from_le_bytes(e);
        // Los que tienen signo se extienden.
        let s = 64 - 8 * n as u32;
        Ok(Valor::Entero(if matches!(t, 7..=10) { e << s >> s } else { e }))
    }

    fn tipo(&mut self, t: u8) -> Res<Tipo> {
        Ok(match t {
            0 => Tipo::Primitivo(self.u8()?),
            1 | 2 | 5 | 6 => Tipo::Registro,
            3 => {
                self.texto()?;
                Tipo::Registro
            }
            4 => {
                self.texto()?;
                self.i32()?;
                Tipo::Registro
            }
            7 => {
                self.u8()?;
                Tipo::Registro
            }
            _ => return mal(),
        })
    }

    fn clase(&mut self, con_tipos: bool, biblioteca: bool) -> Res<Valor> {
        let id = self.i32()?;
        let nombre = self.texto()?;
        let n = self.cuantos()?;
        let campos = (0..n).map(|_| self.texto()).collect::<Res<Vec<_>>>()?;
        let tipos = if con_tipos {
            let t = self.tomar(n)?;
            t.iter().map(|t| self.tipo(*t)).collect::<Res<_>>()?
        } else {
            vec![Tipo::Registro; n]
        };
        if biblioteca {
            self.i32()?;
        }
        let c = Rc::new(Clase { nombre, campos, tipos });
        self.clases.insert(id, c.clone());
        self.miembros(id, c)
    }

    fn miembros(&mut self, id: i32, clase: Rc<Clase>) -> Res<Valor> {
        let valores = self.valores(&clase.tipos)?;
        self.objetos.insert(id, Objeto { clase, valores });
        Ok(Valor::Objeto(id))
    }

    fn valores(&mut self, tipos: &[Tipo]) -> Res<Vec<Valor>> {
        let mut v = Vec::with_capacity(tipos.len());
        while v.len() < tipos.len() {
            let x = match tipos[v.len()] {
                Tipo::Primitivo(t) => self.primitivo(t)?,
                Tipo::Registro => self.registro()?,
            };
            match x {
                Valor::Biblioteca => {}
                Valor::Fin => return mal(),
                Valor::Nulos(n) if n <= tipos.len() - v.len() => v.extend(std::iter::repeat_n(Valor::Nada, n)),
                Valor::Nulos(_) => return mal(),
                x => v.push(x),
            }
        }
        Ok(v)
    }

    fn lista(&mut self, id: i32, n: usize, t: Tipo) -> Res<Valor> {
        let v = Valor::Lista(Rc::new(self.valores(&vec![t; n])?));
        self.otros.insert(id, v.clone());
        Ok(v)
    }

    fn registro(&mut self) -> Res<Valor> {
        self.hondo += 1;
        if self.hondo > 200 {
            return mal();
        }
        let v = self.un_registro();
        self.hondo -= 1;
        v
    }

    fn un_registro(&mut self) -> Res<Valor> {
        match self.u8()? {
            0 => {
                self.raiz = self.i32()?;
                self.tomar(12)?;
                Ok(Valor::Nada)
            }
            1 => {
                let (id, de) = (self.i32()?, self.i32()?);
                let c = self.clases.get(&de).cloned().ok_or_else(|| danada(""))?;
                // Las clases repetidas tambien se pueden citar por este objeto.
                self.miembros(id, c)
            }
            2 => self.clase(false, false),
            3 => self.clase(false, true),
            4 => self.clase(true, false),
            5 => self.clase(true, true),
            6 => {
                let id = self.i32()?;
                let v = Valor::Texto(self.texto()?);
                self.otros.insert(id, v.clone());
                Ok(v)
            }
            7 => {
                let id = self.i32()?;
                let (forma, ejes) = (self.u8()?, self.cuantos()?);
                let mut n = 1usize;
                for _ in 0..ejes {
                    n = n.saturating_mul(self.cuantos()?);
                }
                if forma >= 3 {
                    self.tomar(ejes * 4)?;
                }
                let t = self.u8()?;
                let t = self.tipo(t)?;
                if n > TOPE { mal() } else { self.lista(id, n, t) }
            }
            8 => {
                let t = self.u8()?;
                self.primitivo(t)
            }
            9 => Ok(Valor::Ref(self.i32()?)),
            10 => Ok(Valor::Nada),
            11 => Ok(Valor::Fin),
            12 => {
                self.i32()?;
                self.texto()?;
                Ok(Valor::Biblioteca)
            }
            13 => Ok(Valor::Nulos(self.u8()? as usize)),
            14 => Ok(Valor::Nulos(self.cuantos()?)),
            15 => {
                let (id, n) = (self.i32()?, self.cuantos()?);
                let t = self.u8()?;
                self.lista(id, n, Tipo::Primitivo(t))
            }
            16 | 17 => {
                let (id, n) = (self.i32()?, self.cuantos()?);
                self.lista(id, n, Tipo::Registro)
            }
            _ => mal(),
        }
    }

    /// Sigue las referencias hasta el valor.
    fn ver(&self, v: &Valor) -> Valor {
        match v {
            Valor::Ref(id) => self.otros.get(id).cloned().unwrap_or(Valor::Objeto(*id)),
            v => v.clone(),
        }
    }

    fn objeto(&self, v: &Valor) -> Option<&Objeto> {
        match self.ver(v) {
            Valor::Objeto(id) => self.objetos.get(&id),
            _ => None,
        }
    }

    /// Campo `a` de un objeto. Los heredados se llaman `Clase+campo`.
    fn campo(&self, o: &Objeto, a: &str) -> Option<Valor> {
        let i = o.clase.campos.iter().position(|c| c.rsplit('+').next() == Some(a))?;
        Some(self.ver(&o.valores[i]))
    }

    fn hijo(&self, o: &Objeto, a: &str) -> Res<&Objeto> {
        self.campo(o, a).and_then(|v| self.objeto(&v)).ok_or_else(|| danada(""))
    }

    fn entero(&self, o: &Objeto, a: &str) -> Res<i64> {
        match self.campo(o, a) {
            Some(Valor::Entero(n)) => Ok(n),
            _ => mal(),
        }
    }
}

const MODOS: [(&str, Mezcla); 14] = [
    ("Normal", Mezcla::Normal),
    ("Multiply", Mezcla::Multiplicar),
    ("Additive", Mezcla::Sumar),
    ("ColorBurn", Mezcla::Quemar),
    ("ColorDodge", Mezcla::Sobreexponer),
    ("Reflect", Mezcla::Reflejo),
    ("Glow", Mezcla::Brillo),
    ("Overlay", Mezcla::Superponer),
    ("Difference", Mezcla::Diferencia),
    ("Negation", Mezcla::Negacion),
    ("Lighten", Mezcla::Aclarar),
    ("Darken", Mezcla::Oscurecer),
    ("Screen", Mezcla::Trama),
    ("Xor", Mezcla::Xor),
];

/// Las versiones nuevas guardan un numero; las viejas, una clase por modo.
fn mezcla(g: &Grafo, capa: &Objeto, prop: &Objeto) -> Mezcla {
    if let Ok(m) = g.hijo(prop, "blendMode").and_then(|m| g.entero(m, "value__")) {
        return MODOS.get(m as usize).map_or(Mezcla::Normal, |m| m.1);
    }
    let Ok(op) = g.hijo(capa, "properties").and_then(|p| g.hijo(p, "blendOp")) else { return Mezcla::Normal };
    let n = op.clase.nombre.rsplit(['+', '.']).next().unwrap_or("").trim_end_matches("BlendOp");
    MODOS.iter().find(|m| m.0 == n).map_or(Mezcla::Normal, |m| m.1)
}

/// Pixeles de una capa: trozos numerados, en cualquier orden, sueltos o con gzip.
fn superficie(g: &mut Grafo, largo: usize) -> Res<Vec<u8>> {
    let crudo = g.u8()? == 1;
    let u32_be = |g: &mut Grafo| Ok::<_, String>(u32::from_be_bytes(g.tomar(4)?.try_into().unwrap()) as usize);
    let trozo = u32_be(g)?;
    if trozo == 0 {
        return mal();
    }
    let n = largo.div_ceil(trozo);
    let mut partes: Vec<Option<&[u8]>> = vec![None; n];
    for _ in 0..n {
        let (i, tam) = (u32_be(g)?, u32_be(g)?);
        let datos = g.tomar(tam)?;
        if i >= n || partes[i].replace(datos).is_some() {
            return mal();
        }
    }
    let mut v = vec![0; largo];
    v.par_chunks_mut(trozo).zip(partes).try_for_each(|(sale, entra)| {
        let entra = entra.unwrap_or_default();
        if crudo {
            sale.copy_from_slice(entra.get(..sale.len()).ok_or_else(|| danada(""))?);
            Ok(())
        } else {
            GzDecoder::new(entra).read_exact(sale).map_err(danada)
        }
    })?;
    Ok(v)
}

pub fn leer(datos: &[u8]) -> Res<Documento> {
    let cabecera = datos.get(4..7).ok_or_else(|| danada(""))?;
    let n = u32::from_le_bytes([cabecera[0], cabecera[1], cabecera[2], 0]) as usize;
    let resto = datos.get(7 + n..).and_then(|b| b.strip_prefix(&[0, 1])).ok_or_else(|| danada(""))?;
    let mut g = Grafo::leer(resto)?;
    let raiz = g.objetos.get(&g.raiz).ok_or_else(|| danada(""))?;
    let (w, h) = medir(g.entero(raiz, "width")?, g.entero(raiz, "height")?)?;
    let lista = g.hijo(raiz, "layers")?;
    let cuantas = g.entero(lista, "_size")? as usize;
    let Some(Valor::Lista(items)) = g.campo(lista, "_items") else { return mal() };

    let mut capas = vec![];
    for v in items.iter().take(cuantas) {
        let c = g.objeto(v).ok_or_else(|| danada(""))?;
        let prop = propiedades(&g, c).ok_or_else(|| danada(""))?;
        let sup = g.hijo(c, "surface")?;
        let (paso, memoria) = (g.entero(sup, "stride")? as usize, g.hijo(sup, "scan0")?);
        let largo = g.entero(memoria, "length64").or_else(|_| g.entero(memoria, "length"))? as usize;
        if largo != paso * h || !(paso == w * 4 || (w * 3..w * 3 + 4).contains(&paso)) {
            return mal();
        }
        let mut capa = Capa::nueva(
            match g.campo(prop, "name") {
                Some(Valor::Texto(t)) => t.to_string(),
                _ => "Capa".into(),
            },
            1,
            1,
        );
        capa.visible = g.entero(prop, "visible")? != 0;
        capa.opacidad = g.entero(prop, "opacity")? as u8;
        capa.mezcla = mezcla(&g, c, prop);
        capas.push((capa, paso, largo));
    }
    if capas.is_empty() {
        return Err("El archivo no tiene ninguna capa.".into());
    }
    // Los pixeles van despues del grafo, en el orden de las capas.
    let capas = capas.into_iter().map(|(c, paso, largo)| {
        let v = superficie(&mut g, largo)?;
        let por = if paso == w * 4 { 4 } else { 3 };
        let px = |p: &[u8]| -> Px { [p[2], p[1], p[0], p.get(3).copied().unwrap_or(255)] };
        let pix: Vec<Px> = v.par_chunks(paso).flat_map_iter(|f| f[..w * por].chunks(por).map(px)).collect();
        Ok(c.con_pixeles(w, h, &pix))
    });
    Ok(Documento::de_capas(w, h, capas.collect::<Res<_>>()?))
}

/// Una capa tiene dos campos `properties`: el de `Layer` lleva el nombre y la opacidad.
fn propiedades<'a>(g: &'a Grafo, c: &Objeto) -> Option<&'a Objeto> {
    (c.clase.campos.iter().zip(&c.valores))
        .filter(|(n, _)| n.rsplit('+').next() == Some("properties"))
        .filter_map(|(_, v)| g.objeto(v))
        .find(|p| g.campo(p, "opacity").is_some())
}
