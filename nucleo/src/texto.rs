//! Texto: maquetado (letras, ligaduras, fuentes de reserva) y dibujo sobre una capa.
//! Todo se mide respecto del ancla: `x` segun la alineacion y la mitad de la primera linea.
use crate::mezcla::{div255, sobre};
use crate::{Area, Capa, Mascara, Mezcla, NADA, Px};
use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap, fontdb,
};
use std::collections::HashMap;
use std::sync::Arc;
use swash::scale::image::{Content, Image};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};
use unicode_segmentation::UnicodeSegmentation;

pub const TAM_MIN: f32 = 4.0;
pub const TAM_MAX: f32 = 2000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Alineacion {
    #[default]
    Izquierda,
    Centro,
    Derecha,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Estilo {
    pub familia: String,
    /// Alto de la letra (em) en pixeles.
    pub tam: f32,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
    pub alineacion: Alineacion,
    pub suavizado: bool,
}

impl Default for Estilo {
    fn default() -> Self {
        Self {
            familia: "Inter".into(),
            tam: 48.0,
            negrita: false,
            cursiva: false,
            subrayado: false,
            tachado: false,
            alineacion: Alineacion::Izquierda,
            suavizado: true,
        }
    }
}

pub struct Linea {
    /// Bytes del texto que ocupa, sin el salto de linea.
    pub inicio: usize,
    pub fin: usize,
    pub x: f32,
    pub ancho: f32,
    pub arriba: f32,
    pub alto: f32,
    /// Lugares donde puede ir el cursor: (byte del texto, x), ordenados por byte.
    pub paradas: Vec<(usize, f32)>,
}

impl Linea {
    pub fn x_de(&self, pos: usize) -> f32 {
        let i = self.paradas.partition_point(|p| p.0 < pos);
        self.paradas[i.min(self.paradas.len() - 1)].1
    }

    pub fn mas_cercano(&self, x: f32) -> usize {
        self.paradas.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).unwrap().0
    }
}

/// Texto ya maquetado.
pub struct Maquetado {
    pub lineas: Vec<Linea>,
    letras: Vec<(CacheKey, i32, i32)>,
    /// Subrayados y tachados.
    rayas: Vec<Area>,
}

impl Maquetado {
    pub fn linea_de(&self, pos: usize) -> usize {
        self.lineas.iter().position(|l| pos <= l.fin).unwrap_or(self.lineas.len() - 1)
    }

    /// Posicion del texto mas cercana a un punto.
    pub fn tocar(&self, x: f32, y: f32) -> usize {
        let l = &self.lineas[0];
        let i = ((y - l.arriba) / l.alto).floor().clamp(0.0, (self.lineas.len() - 1) as f32);
        self.lineas[i as usize].mas_cercano(x)
    }

    /// Cursor: (x, arriba, alto).
    pub fn cursor(&self, pos: usize) -> (f32, f32, f32) {
        let l = &self.lineas[self.linea_de(pos)];
        (l.x_de(pos), l.arriba, l.alto)
    }

    /// Rectangulo que ocupan las lineas: [x0, y0, x1, y1].
    pub fn caja(&self) -> [f32; 4] {
        let l = &self.lineas;
        let x0 = l.iter().map(|l| l.x).fold(f32::MAX, f32::min);
        let x1 = l.iter().map(|l| l.x + l.ancho).fold(f32::MIN, f32::max);
        [x0, l[0].arriba, x1, l[l.len() - 1].arriba + l[0].alto]
    }
}

/// Texto dibujado; `area` es respecto del ancla.
pub struct Dibujo {
    pub area: Area,
    px: Vec<Px>,
}

impl Dibujo {
    pub fn pixeles(&self) -> &[Px] {
        &self.px
    }

    #[inline]
    fn en(&self, x: i32, y: i32) -> Px {
        if !self.area.contiene(x, y) {
            return NADA;
        }
        self.px[(y - self.area.y0) as usize * self.area.ancho() + (x - self.area.x0) as usize]
    }

    /// Pone el texto sobre `capa`, partiendo de `base` (la capa sin texto) y respetando la
    /// seleccion. La zona pintada antes hay que restaurarla primero. Devuelve la zona pintada.
    pub fn estampar(&self, capa: &mut Capa, base: &Capa, ancla: [i32; 2], sel: Option<&Mascara>) -> Area {
        let [ax, ay] = ancla;
        let a = self.area;
        let area = Area::new(a.x0 + ax, a.y0 + ay, a.x1 + ax, a.y1 + ay).cortar(capa.area());
        capa.aplicar(base, area, sel, |x, y, p| sobre(p, self.en(x - ax, y - ay), Mezcla::Normal));
        area
    }
}

/// Devuelve los bloques de `area` a como estan en `base`.
pub fn restaurar(capa: &mut Capa, base: &Capa, area: Area) {
    for i in capa.bloques_en(area) {
        capa.bloques[i] = base.bloques[i].clone();
    }
}

/// Posicion anterior o siguiente a `pos`: por letra o por palabra.
pub fn saltar(texto: &str, pos: usize, adelante: bool, palabra: bool) -> usize {
    let es_palabra = |s: &str| s.chars().next().is_some_and(|c| c.is_alphanumeric());
    if palabra {
        let mut trozos = texto.split_word_bound_indices().filter(|(_, s)| es_palabra(s));
        if adelante {
            trozos.map(|(i, s)| i + s.len()).find(|&f| f > pos).unwrap_or(texto.len())
        } else {
            trozos.rfind(|&(i, _)| i < pos).map_or(0, |t| t.0)
        }
    } else if adelante {
        texto[pos..].graphemes(true).next().map_or(pos, |g| pos + g.len())
    } else {
        texto[..pos].graphemes(true).next_back().map_or(0, |g| pos - g.len())
    }
}

/// La palabra (o el hueco) que hay en `pos`.
pub fn palabra_en(texto: &str, pos: usize) -> (usize, usize) {
    let t = texto.split_word_bound_indices().map(|(i, s)| (i, i + s.len()));
    t.filter(|t| t.0 <= pos).last().unwrap_or((0, 0))
}

/// Fuentes instaladas y letras ya dibujadas.
pub struct Motor {
    fuentes: FontSystem,
    escala: ScaleContext,
    letras: HashMap<(CacheKey, bool), Option<Arc<Image>>>,
}

fn binaria(f: &'static [u8]) -> fontdb::Source {
    fontdb::Source::Binary(Arc::new(f))
}

impl Motor {
    /// Las del sistema mas las de `propias`. Tarda: llamarlo desde otro hilo.
    pub fn del_sistema(propias: &[&'static [u8]]) -> Self {
        Self::con(FontSystem::new_with_fonts(propias.iter().map(|f| binaria(f))))
    }

    /// Solo las de `propias`.
    pub fn solo(propias: &[&'static [u8]]) -> Self {
        let mut db = fontdb::Database::new();
        for f in propias {
            db.load_font_source(binaria(f));
        }
        Self::con(FontSystem::new_with_locale_and_db("es-ES".into(), db))
    }

    fn con(fuentes: FontSystem) -> Self {
        Self { fuentes, escala: ScaleContext::new(), letras: HashMap::new() }
    }

    /// Nombres de las familias disponibles, en orden alfabetico.
    pub fn familias(&self) -> Vec<String> {
        let mut v: Vec<String> =
            self.fuentes.db().faces().filter_map(|f| f.families.first().map(|n| n.0.clone())).collect();
        v.sort_by_key(|n| (n.to_lowercase(), n.clone()));
        v.dedup();
        v
    }

    fn variable(&mut self, id: fontdb::ID, peso: Weight) -> bool {
        let wght = swash::Tag::from_be_bytes(*b"wght");
        self.fuentes.get_font(id, peso).is_some_and(|f| f.as_swash().variations().find_by_tag(wght).is_some())
    }

    /// Peso que hay que pedir: el que tenga la familia mas cercano al deseado.
    fn peso(&mut self, familia: &str, negrita: bool) -> Weight {
        let ideal = if negrita { Weight::BOLD } else { Weight::NORMAL };
        let caras = self.fuentes.db().faces().filter(|f| f.families.iter().any(|n| n.0 == familia));
        let mejor = caras.map(|f| (f.weight.0.abs_diff(ideal.0), f.weight, f.id)).min_by_key(|c| (c.0, c.1.0));
        match mejor {
            Some((d, peso, id)) if d > 0 && !self.variable(id, ideal) => peso,
            _ => ideal,
        }
    }

    /// Negrita falsa: cuando la fuente no trae una de verdad.
    fn engordar(&mut self, id: fontdb::ID, peso: Weight) -> bool {
        let fina = self.fuentes.db().face(id).is_some_and(|f| f.weight < Weight::SEMIBOLD);
        fina && !self.variable(id, peso)
    }

    pub fn maquetar(&mut self, texto: &str, e: &Estilo) -> Maquetado {
        let tam = e.tam.clamp(TAM_MIN, TAM_MAX);
        let alto = (tam * 1.25).round().max(1.0);
        let peso = self.peso(&e.familia, e.negrita);
        let estilo = if e.cursiva { Style::Italic } else { Style::Normal };
        let attrs = Attrs::new().family(Family::Name(&e.familia)).weight(peso).style(estilo);
        let factor = match e.alineacion {
            Alineacion::Izquierda => 0.0,
            Alineacion::Centro => 0.5,
            Alineacion::Derecha => 1.0,
        };
        let grosor = (tam / 14.0).round().max(1.0) as i32;
        let mut buffer = Buffer::new(&mut self.fuentes, Metrics::new(tam, alto));
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        let mut r = Maquetado { lineas: vec![], letras: vec![], rayas: vec![] };
        let mut inicio = 0;
        for (n, linea) in texto.split('\n').enumerate() {
            let arriba = -(alto / 2.0).floor() + n as f32 * alto;
            buffer.set_text(linea, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut self.fuentes, false);
            let mut glifos = vec![];
            let (mut base, mut ancho) = ((alto * 0.5 + tam * 0.35).round(), 0.0);
            if let Some(run) = buffer.layout_runs().next() {
                (base, ancho) = ((run.line_y - run.line_top).round(), run.line_w);
                glifos = run.glyphs.to_vec();
            }
            let izq = glifos.iter().map(|g| g.x).fold(f32::MAX, f32::min).min(0.0);
            // La negrita falsa ensancha un poco cada letra.
            let extra: Vec<bool> =
                glifos.iter().map(|g| e.negrita && self.engordar(g.font_id, g.font_weight)).collect();
            let mas = tam / 35.0;
            ancho += extra.iter().filter(|&&x| x).count() as f32 * mas;
            let x = -(ancho * factor).round();
            let base = arriba + base;
            let mut paradas = vec![(inicio, x), (inicio + linea.len(), x + ancho)];
            let mut corrido = x - izq;
            for (g, engorda) in glifos.iter().zip(&extra) {
                let f = g.physical((corrido, base), 1.0);
                r.letras.push((f.cache_key, f.x, f.y));
                let racimo = &linea[g.start..g.end];
                let total = racimo.graphemes(true).count().max(1);
                let ancho_g = g.w + if *engorda { mas } else { 0.0 };
                for (j, (i, _)) in racimo.grapheme_indices(true).enumerate() {
                    let k = j as f32 / total as f32;
                    let k = if g.level.is_rtl() { 1.0 - k } else { k };
                    paradas.push((inicio + g.start + i, corrido + g.x + ancho_g * k));
                }
                if *engorda {
                    corrido += mas;
                }
            }
            // Si un byte sale dos veces vale la posicion del glifo, que es la ultima.
            paradas.sort_by_key(|p| p.0);
            paradas.reverse();
            paradas.dedup_by_key(|p| p.0);
            paradas.reverse();
            if ancho > 0.0 {
                let (x0, x1) = (x as i32, (x + ancho).ceil() as i32);
                let mut raya = |y: f32| {
                    let y = y.round() as i32;
                    r.rayas.push(Area::new(x0, y, x1, y + grosor));
                };
                if e.subrayado {
                    raya(base + tam * 0.1);
                }
                if e.tachado {
                    raya(base - tam * 0.3);
                }
            }
            r.lineas.push(Linea { inicio, fin: inicio + linea.len(), x, ancho, arriba, alto, paradas });
            inicio += linea.len() + 1;
        }
        r
    }

    fn letra(&mut self, k: CacheKey, engorda: bool) -> Option<Arc<Image>> {
        if self.letras.len() > 3000 {
            self.letras.clear();
        }
        let Self { fuentes, escala, letras } = self;
        let hacer = || {
            let font = fuentes.get_font(k.font_id, k.font_weight)?;
            let f = font.as_swash();
            let tam = f32::from_bits(k.font_size_bits);
            let mut b = escala.builder(f).size(tam).hint(!k.flags.contains(CacheKeyFlags::DISABLE_HINTING));
            let wght = swash::Tag::from_be_bytes(*b"wght");
            if let Some(v) = f.variations().find_by_tag(wght) {
                let peso = f32::from(k.font_weight.0).clamp(v.min_value(), v.max_value());
                b = b.normalized_coords(f.variations().normalized_coords([(wght, peso)]));
            }
            let torcida = k.flags.contains(CacheKeyFlags::FAKE_ITALIC);
            let fuentes = [Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline];
            Render::new(&fuentes)
                .format(Format::Alpha)
                .offset(Vector::new(k.x_bin.as_float(), k.y_bin.as_float()))
                .embolden(if engorda { tam / 35.0 } else { 0.0 })
                .transform(torcida.then(|| Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))))
                .render(&mut b.build(), k.glyph_id)
                .map(Arc::new)
        };
        letras.entry((k, engorda)).or_insert_with(hacer).clone()
    }

    /// Dibuja lo que caiga dentro de `recorte` (respecto del ancla).
    pub fn dibujar(&mut self, m: &Maquetado, e: &Estilo, color: Px, recorte: Area) -> Dibujo {
        let mut letras = vec![];
        let mut area: Option<Area> = None;
        let mut sumar = |a: Area| {
            let a = a.cortar(recorte);
            if !a.vacia() {
                area =
                    Some(area.map_or(a, |b| Area::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1))));
            }
        };
        for &(k, x, y) in &m.letras {
            let peso = k.font_weight;
            let engorda = e.negrita && self.engordar(k.font_id, peso);
            let Some(img) = self.letra(k, engorda) else { continue };
            let p = img.placement;
            let (x, y) = (x + p.left, y - p.top);
            let a = Area::new(x, y, x + p.width as i32, y + p.height as i32);
            if !a.cortar(recorte).vacia() {
                sumar(a);
                letras.push((img, a));
            }
        }
        m.rayas.iter().for_each(|&r| sumar(r));
        let area = area.unwrap_or_default();
        let (w, borde) = (area.ancho(), |v: u8| {
            if e.suavizado {
                v
            } else if v >= 128 {
                255
            } else {
                0
            }
        });
        // Primero la cobertura: donde dos letras se pisan no se suma el color.
        let mut tapa = vec![0u8; w * area.alto()];
        let mut poner = |x: i32, y: i32, v: u8| {
            let i = (y - area.y0) as usize * w + (x - area.x0) as usize;
            tapa[i] = tapa[i].max(v);
        };
        for (img, a) in letras.iter().filter(|l| l.0.content == Content::Mask) {
            let z = a.cortar(area);
            for y in z.y0..z.y1 {
                for x in z.x0..z.x1 {
                    poner(x, y, borde(img.data[(y - a.y0) as usize * a.ancho() + (x - a.x0) as usize]));
                }
            }
        }
        for r in &m.rayas {
            let z = r.cortar(area);
            for y in z.y0..z.y1 {
                (z.x0..z.x1).for_each(|x| poner(x, y, 255));
            }
        }
        let alfa = color[3] as u32;
        let mut px: Vec<Px> = tapa
            .iter()
            .map(|&v| match div255(alfa * v as u32) as u8 {
                0 => NADA,
                a => [color[0], color[1], color[2], a],
            })
            .collect();
        // Los emoji traen sus colores.
        for (img, a) in letras.iter().filter(|l| l.0.content == Content::Color) {
            let z = a.cortar(area);
            for y in z.y0..z.y1 {
                for x in z.x0..z.x1 {
                    let j = ((y - a.y0) as usize * a.ancho() + (x - a.x0) as usize) * 4;
                    let d = &img.data[j..j + 4];
                    let s = [d[0], d[1], d[2], div255(alfa * borde(d[3]) as u32) as u8];
                    let i = (y - area.y0) as usize * w + (x - area.x0) as usize;
                    px[i] = sobre(px[i], s, Mezcla::Normal);
                }
            }
        }
        Dibujo { area, px }
    }
}
