//! Lo que se ve del documento: zoom, desplazamiento y texturas en la tarjeta grafica.
use eframe::egui::{
    self, Color32, ColorImage, Mesh, Pos2, Rect, Shape, TextureHandle, TextureOptions, epaint::Vertex, pos2, vec2,
};
use nucleo::{Area, Documento, LADO, Mascara};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// Bloques por lado de cada textura (8 x 64 = 512 pixeles).
const BT: usize = 8;
const TROZO: usize = BT * LADO;
pub const ZOOM_MIN: f32 = 0.02;
pub const ZOOM_MAX: f32 = 64.0;
const NIVELES: [f32; 25] = [
    0.02, 0.03, 0.05, 0.08, 0.12, 0.17, 0.25, 0.33, 0.5, 0.67, 0.8, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 12.0, 16.0,
    24.0, 32.0, 48.0, 64.0,
];

/// Tamano y pixeles.
type Trocito = ([usize; 2], Vec<Color32>);

struct Trozo {
    tex: TextureHandle,
    nivel: u32,
    lineal: bool,
    /// Un bit por bloque pendiente de subir.
    sucios: u64,
}

pub struct Vista {
    /// Pixeles fisicos de pantalla por pixel de la imagen.
    pub zoom: f32,
    /// Punto de la imagen que esta en el centro de la zona visible.
    pub centro: [f32; 2],
    pub ajustar: bool,
    /// Sigue ajustada a la ventana: si esta cambia de tamano, se vuelve a ajustar.
    ajustada: bool,
    rect: Rect,
    ppp: f32,
    mostrado: Option<Documento>,
    trozos: HashMap<(usize, usize), Trozo>,
    contorno: Option<(Arc<Mascara>, Vec<[i32; 4]>)>,
}

impl Vista {
    pub fn nueva() -> Self {
        Self {
            zoom: 1.0,
            centro: [0.0; 2],
            ajustar: true,
            ajustada: false,
            rect: Rect::NOTHING,
            ppp: 1.0,
            mostrado: None,
            trozos: HashMap::new(),
            contorno: None,
        }
    }

    /// Puntos de egui por pixel de la imagen.
    pub fn escala(&self) -> f32 {
        self.zoom / self.ppp
    }

    pub fn a_pantalla(&self, p: [f32; 2]) -> Pos2 {
        let e = self.escala();
        // La esquina de la imagen cae siempre en un pixel exacto, para que no se vea borrosa.
        let o = self.rect.center() - vec2(self.centro[0], self.centro[1]) * e;
        let r = |v: f32| (v * self.ppp).round() / self.ppp;
        pos2(r(o.x) + p[0] * e, r(o.y) + p[1] * e)
    }

    pub fn a_imagen(&self, p: Pos2) -> [f32; 2] {
        let o = self.a_pantalla([0.0, 0.0]);
        let e = self.escala();
        [(p.x - o.x) / e, (p.y - o.y) / e]
    }

    /// Como `a_imagen`, pero sin el redondeo a pixel con el que se dibuja.
    #[cfg(test)]
    pub fn a_imagen_exacto(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.rect.center()) / self.escala();
        [self.centro[0] + d.x, self.centro[1] + d.y]
    }

    /// Cambia el zoom dejando quieto el punto `fijo` de la pantalla.
    pub fn acercar(&mut self, factor: f32, fijo: Option<Pos2>) {
        self.poner_zoom(self.zoom * factor, fijo);
    }

    pub fn poner_zoom(&mut self, zoom: f32, fijo: Option<Pos2>) {
        // Se calcula con el centro exacto, no con la posicion redondeada a pixel que se dibuja:
        // si no, cada paso corre la imagen un poquito.
        let d = fijo.unwrap_or(self.rect.center()) - self.rect.center();
        let antes = self.escala();
        self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        self.ajustada = false;
        let k = 1.0 / antes - 1.0 / self.escala();
        self.centro = [self.centro[0] + d.x * k, self.centro[1] + d.y * k];
    }

    /// Pasa al nivel de zoom siguiente (`pasos` > 0) o anterior. A partir de 100 % son enteros,
    /// para que todos los pixeles se vean del mismo tamano.
    pub fn saltar_zoom(&mut self, pasos: i32, fijo: Option<Pos2>) {
        let mut z = self.zoom;
        for _ in 0..pasos.abs() {
            let otro = if pasos > 0 {
                NIVELES.iter().find(|&&n| n > z * 1.001)
            } else {
                NIVELES.iter().rev().find(|&&n| n < z * 0.999)
            };
            z = *otro.unwrap_or(&z);
        }
        self.poner_zoom(z, fijo);
    }

    pub fn desplazar(&mut self, d: egui::Vec2) {
        self.ajustada &= d == egui::Vec2::ZERO;
        let e = self.escala();
        self.centro = [self.centro[0] - d.x / e, self.centro[1] - d.y / e];
    }

    /// Llamar al empezar cada cuadro con la zona disponible.
    pub fn preparar(&mut self, rect: Rect, ppp: f32, doc: &Documento) {
        self.ajustar |= self.ajustada && rect.size() != self.rect.size();
        (self.rect, self.ppp) = (rect, ppp);
        let (w, h) = (doc.w as f32, doc.h as f32);
        if std::mem::take(&mut self.ajustar) {
            let k = ((rect.width() - 40.0) / w).min((rect.height() - 40.0) / h) * ppp;
            self.zoom = k.clamp(ZOOM_MIN, 1.0);
            self.centro = [w / 2.0, h / 2.0];
            self.ajustada = true;
        }
        // Se puede mover con libertad mientras quede un trozo de imagen a la vista.
        let limite = |c: f32, total: f32, hueco: f32| {
            let m = ((hueco / 2.0 - 40.0) / self.escala()).max(0.0);
            c.clamp(-m, total + m)
        };
        self.centro = [limite(self.centro[0], w, rect.width()), limite(self.centro[1], h, rect.height())];
    }

    fn sincronizar(&mut self, doc: &Documento) {
        match &self.mostrado {
            Some(m) if (m.w, m.h) == (doc.w, doc.h) => {
                let bw = doc.w.div_ceil(LADO);
                for i in 0..doc.capas[0].bloques.len() {
                    if !doc.mismo_bloque(m, i) {
                        let (bx, by) = (i % bw, i / bw);
                        if let Some(t) = self.trozos.get_mut(&(bx / BT, by / BT)) {
                            t.sucios |= 1 << (by % BT * BT + bx % BT);
                        }
                    }
                }
            }
            _ => self.trozos.clear(),
        }
        // Conservar esta copia mantiene vivos los bloques: un puntero igual es contenido igual.
        self.mostrado = Some(doc.clone());
    }

    pub fn dibujar(&mut self, ui: &egui::Ui, doc: &Documento, fondo: &Texturas) {
        self.sincronizar(doc);
        let p = ui.painter().with_clip_rect(self.rect);
        let marco = Rect::from_min_max(self.a_pantalla([0.0; 2]), self.a_pantalla([doc.w as f32, doc.h as f32]));
        let visible = marco.intersect(self.rect);
        if !visible.is_positive() {
            return;
        }
        // Cuadros grises detras de lo transparente.
        let k = self.ppp / 16.0;
        let mut m = Mesh::with_texture(fondo.cuadros.id());
        let uv =
            Rect::from_min_max(((visible.min - marco.min) * k).to_pos2(), ((visible.max - marco.min) * k).to_pos2());
        m.add_rect_with_uv(visible, uv, Color32::WHITE);
        p.add(Shape::mesh(m));

        let nivel = if self.zoom < 1.0 { ((1.0 / self.zoom).log2() + 1e-4) as u32 } else { 0 }.min(5);
        let (a, b) = (self.a_imagen(visible.min), self.a_imagen(visible.max));
        let t = |v: f32| (v.max(0.0) as usize) / TROZO;
        for cy in t(a[1])..=t(b[1]).min((doc.h - 1) / TROZO) {
            for cx in t(a[0])..=t(b[0]).min((doc.w - 1) / TROZO) {
                self.subir(ui.ctx(), doc, cx, cy, nivel);
                let tex = &self.trozos[&(cx, cy)].tex;
                let (x0, y0) = (cx * TROZO, cy * TROZO);
                let (x1, y1) = ((x0 + TROZO).min(doc.w), (y0 + TROZO).min(doc.h));
                let r = Rect::from_min_max(
                    self.a_pantalla([x0 as f32, y0 as f32]),
                    self.a_pantalla([x1 as f32, y1 as f32]),
                );
                let n = (1 << nivel) as f32;
                let s = tex.resolution_vec2() * n;
                let uv = pos2((x1 - x0) as f32 / s.x, (y1 - y0) as f32 / s.y);
                let mut m = Mesh::with_texture(tex.id());
                m.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, uv), Color32::WHITE);
                p.add(Shape::mesh(m));
            }
        }
        if self.trozos.len() > 256 {
            let (r, zona) = (t(a[0])..=t(b[0]), t(a[1])..=t(b[1]));
            self.trozos.retain(|k, _| r.contains(&k.0) && zona.contains(&k.1));
        }
    }

    fn subir(&mut self, ctx: &egui::Context, doc: &Documento, cx: usize, cy: usize, nivel: u32) {
        let bw = doc.w.div_ceil(LADO);
        let area =
            Area::new((cx * TROZO) as i32, (cy * TROZO) as i32, ((cx + 1) * TROZO) as i32, ((cy + 1) * TROZO) as i32)
                .cortar(doc.area());
        let n = 1usize << nivel;
        // Alejado se suaviza; de 100 % en adelante se ven los pixeles nitidos.
        let lineal = self.zoom < 0.999;
        let filtro = if lineal { egui::TextureFilter::Linear } else { egui::TextureFilter::Nearest };
        let op = TextureOptions { magnification: filtro, minification: filtro, ..Default::default() };
        let previo = self.trozos.get(&(cx, cy)).filter(|t| (t.nivel, t.lineal) == (nivel, lineal));
        let sucios = previo.map_or(u64::MAX, |t| t.sucios);
        if sucios == 0 {
            return;
        }
        let partes: Vec<([usize; 2], Trocito)> = doc.capas[0]
            .bloques_en(area)
            .into_par_iter()
            .filter_map(|i| {
                let (bx, by) = (i % bw, i / bw);
                let (lx, ly) = (bx % BT, by % BT);
                if sucios >> (ly * BT + lx) & 1 == 0 {
                    return None;
                }
                let z = doc.capas[0].area_bloque(i).cortar(area);
                let img = reducir(&doc.componer_bloque(i).0, z.ancho(), z.alto(), n);
                Some(([lx * LADO / n, ly * LADO / n], img))
            })
            .collect();
        if previo.is_some() && partes.len() < 24 {
            let t = self.trozos.get_mut(&(cx, cy)).unwrap();
            for (pos, img) in partes {
                t.tex.set_partial(pos, ColorImage::new(img.0, img.1), op);
            }
            t.sucios = 0;
            return;
        }
        // Muchos cambios: sale mejor subir la textura entera, asi que faltan los bloques limpios.
        let partes = if sucios == u64::MAX {
            partes
        } else {
            if let Some(t) = self.trozos.get_mut(&(cx, cy)) {
                t.sucios = u64::MAX;
            }
            return self.subir(ctx, doc, cx, cy, nivel);
        };
        let size = [area.ancho().div_ceil(n), area.alto().div_ceil(n)];
        let mut todo = vec![Color32::TRANSPARENT; size[0] * size[1]];
        for (pos, img) in partes {
            for (j, fila) in img.1.chunks(img.0[0]).enumerate() {
                todo[(pos[1] + j) * size[0] + pos[0]..][..fila.len()].copy_from_slice(fila);
            }
        }
        let todo = ColorImage::new(size, todo);
        match self.trozos.get_mut(&(cx, cy)) {
            Some(t) => {
                t.tex.set(todo, op);
                (t.nivel, t.lineal, t.sucios) = (nivel, lineal, 0);
            }
            None => {
                let tex = ctx.load_texture("trozo", todo, op);
                self.trozos.insert((cx, cy), Trozo { tex, nivel, lineal, sucios: 0 });
            }
        }
    }

    /// Lineas entre pixeles cuando el zoom es grande.
    pub fn cuadricula(&self, ui: &egui::Ui, doc: &Documento) {
        if self.zoom < 10.0 {
            return;
        }
        let p = ui.painter().with_clip_rect(self.rect);
        let (a, b) = (self.a_imagen(self.rect.min), self.a_imagen(self.rect.max));
        let trazo = egui::Stroke::new(1.0 / self.ppp, Color32::from_rgba_unmultiplied(128, 128, 128, 90));
        let lim = |a: f32, b: f32, n: usize| (a.max(0.0).ceil() as i32, b.min(n as f32).floor() as i32);
        let (x0, x1) = lim(a[0], b[0], doc.w);
        let (y0, y1) = lim(a[1], b[1], doc.h);
        let (min, max) = (self.a_pantalla([0.0; 2]), self.a_pantalla([doc.w as f32, doc.h as f32]));
        for x in x0..=x1 {
            p.vline(self.a_pantalla([x as f32, 0.0]).x, min.y..=max.y, trazo);
        }
        for y in y0..=y1 {
            p.hline(min.x..=max.x, self.a_pantalla([0.0, y as f32]).y, trazo);
        }
    }

    /// Borde animado de la seleccion ("hormigas").
    pub fn hormigas(&mut self, ui: &egui::Ui, sel: &Arc<Mascara>, tex: &Texturas) {
        if !self.contorno.as_ref().is_some_and(|(s, _)| Arc::ptr_eq(s, sel)) {
            self.contorno = Some((sel.clone(), sel.contorno()));
        }
        let fase = (ui.input(|i| i.time) * 10.0).rem_euclid(8.0) as f32;
        let (ppp, z) = (self.ppp, self.rect.expand(2.0));
        let o = self.a_pantalla([0.0; 2]);
        let e = self.escala();
        let mut m = Mesh::with_texture(tex.rayas.id());
        // La textura rayada avanza con x + y: los tramos sueltos encajan y basta un rectangulo por tramo.
        let u = |p: Pos2| pos2(((p.x - o.x + p.y - o.y) * ppp - fase) / 8.0, 0.5);
        for s in &self.contorno.as_ref().unwrap().1 {
            let a = pos2(o.x + s[0] as f32 * e, o.y + s[1] as f32 * e);
            let b = pos2(o.x + s[2] as f32 * e, o.y + s[3] as f32 * e);
            if b.x < z.min.x || a.x > z.max.x || b.y < z.min.y || a.y > z.max.y {
                continue;
            }
            let (a, b) = (a.max(z.min), b.min(z.max));
            let g = if s[1] == s[3] { vec2(0.0, 1.0 / ppp) } else { vec2(1.0 / ppp, 0.0) };
            let i = m.vertices.len() as u32;
            for (p, uv) in [(a, u(a)), (b, u(b)), (b + g, u(b)), (a + g, u(a))] {
                m.vertices.push(Vertex { pos: p, uv, color: Color32::WHITE });
            }
            m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        ui.painter().with_clip_rect(self.rect).add(Shape::mesh(m));
    }
}

/// Reduce un bloque promediando cuadros de `n` x `n` y lo pasa al formato de egui.
fn reducir(b: &[nucleo::Px], w: usize, h: usize, n: usize) -> Trocito {
    let c32 = |p: nucleo::Px| match p[3] {
        255 => Color32::from_rgb(p[0], p[1], p[2]),
        0 => Color32::TRANSPARENT,
        _ => Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]),
    };
    let (rw, rh) = (w.div_ceil(n), h.div_ceil(n));
    let mut v = Vec::with_capacity(rw * rh);
    for y in 0..rh {
        for x in 0..rw {
            if n == 1 {
                v.push(c32(b[y * LADO + x]));
                continue;
            }
            let (mut s, mut k) = ([0u32; 4], 0);
            for j in y * n..((y + 1) * n).min(h) {
                for i in x * n..((x + 1) * n).min(w) {
                    let p = b[j * LADO + i];
                    let a = p[3] as u32;
                    (0..3).for_each(|c| s[c] += p[c] as u32 * a);
                    s[3] += a;
                    k += 1;
                }
            }
            let c = |v: u32| (v / (255 * k)) as u8;
            v.push(Color32::from_rgba_premultiplied(c(s[0]), c(s[1]), c(s[2]), (s[3] / k) as u8));
        }
    }
    ([rw, rh], v)
}

/// Texturas repetidas comunes a todas las imagenes.
pub struct Texturas {
    pub cuadros: TextureHandle,
    rayas: TextureHandle,
}

impl Texturas {
    pub fn nuevas(ctx: &egui::Context) -> Self {
        let op = TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..TextureOptions::NEAREST };
        let c = |b: bool| if b { Color32::from_gray(255) } else { Color32::from_gray(204) };
        let cuadros = ColorImage::new([2, 2], vec![c(true), c(false), c(false), c(true)]);
        let r = |i| if i < 4 { Color32::BLACK } else { Color32::WHITE };
        let rayas = ColorImage::new([8, 1], (0..8).map(r).collect());
        Self { cuadros: ctx.load_texture("cuadros", cuadros, op), rayas: ctx.load_texture("rayas", rayas, op) }
    }
}
