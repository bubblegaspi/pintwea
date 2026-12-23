//! Calidad al guardar un JPG, con vista previa de como queda y cuanto ocupa.
use eframe::egui::{
    self, Color32, ColorImage, CursorIcon, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Ui, Vec2, pos2, vec2,
};
use nucleo::{Documento, archivo};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

pub const CAJA: Vec2 = vec2(520.0, 320.0);

struct Prueba {
    calidad: u8,
    peso: usize,
    rgb: Vec<u8>,
}

pub struct Jpg {
    pub id: u64,
    pub paso: u64,
    pub doc: Documento,
    pub ruta: PathBuf,
    pub calidad: u8,
    /// La imagen sin comprimir.
    rgb: Arc<Vec<u8>>,
    transparente: bool,
    prueba: Option<Prueba>,
    calculo: Option<Receiver<Option<Prueba>>>,
    /// Punto de la imagen en la esquina de la vista previa.
    esquina: [f32; 2],
    dibujo: Option<(TextureHandle, [usize; 4], u8)>,
}

impl Jpg {
    /// Junta las capas: llamar desde un hilo.
    pub fn nuevo(id: u64, paso: u64, doc: Documento, ruta: PathBuf, calidad: u8) -> Self {
        let rgb = Arc::new(archivo::sobre_blanco(&doc));
        let transparente = !doc.componer().pixeles().par_iter().all(|p| p[3] == 255);
        let medio = |l: usize, c: f32| ((l as f32 - c) / 2.0).max(0.0);
        let esquina = [medio(doc.w, CAJA.x), medio(doc.h, CAJA.y)];
        Self { id, paso, doc, ruta, calidad, rgb, transparente, prueba: None, calculo: None, esquina, dibujo: None }
    }

    /// Cuanto ocupa con esa calidad, si ya se probo.
    #[cfg(test)]
    pub fn peso_de(&self, calidad: u8) -> Option<usize> {
        self.prueba.as_ref().filter(|p| p.calidad == calidad).map(|p| p.peso)
    }

    /// Comprime en otro hilo cada vez que cambia la calidad.
    fn probar(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.calculo.as_ref().and_then(|c| c.try_recv().ok()) {
            self.calculo = None;
            self.prueba = r.or(self.prueba.take());
        }
        if self.calculo.is_none() && self.prueba.as_ref().is_none_or(|p| p.calidad != self.calidad) {
            let (tx, rx) = channel();
            self.calculo = Some(rx);
            let (ctx, rgb, calidad) = (ctx.clone(), self.rgb.clone(), self.calidad);
            let (w, h, ppp) = (self.doc.w, self.doc.h, self.doc.ppp);
            rayon::spawn(move || {
                let v = archivo::jpg(&rgb, w, h, ppp, calidad).ok();
                let p = v.and_then(|v| Some(Prueba { calidad, peso: v.len(), rgb: archivo::leer_jpg(&v)? }));
                _ = tx.send(p);
                ctx.request_repaint();
            });
        }
    }

    pub fn mostrar(&mut self, ui: &mut Ui) {
        self.probar(ui.ctx());
        ui.heading("Guardar como JPG");
        self.vista(ui);
        ui.horizontal(|ui| {
            ui.label("Calidad");
            ui.spacing_mut().slider_width = 330.0;
            ui.add(egui::Slider::new(&mut self.calidad, 1..=100));
        });
        ui.horizontal(|ui| {
            let peso = self.prueba.as_ref().map_or("…".into(), |p| peso(p.peso));
            ui.label(RichText::new("Tamaño del archivo").weak());
            ui.label(peso);
            if self.prueba.as_ref().is_some_and(|p| p.calidad != self.calidad) {
                ui.spinner();
            }
        });
        let mut avisos = vec![];
        if self.doc.capas.len() > 1 {
            avisos.push("Las capas se guardan juntas.");
        }
        if self.transparente {
            avisos.push("Lo transparente queda blanco.");
        }
        if !avisos.is_empty() {
            ui.label(RichText::new(avisos.join(" ")).weak());
        }
    }

    /// Un trozo de la imagen a tamano real, que se puede arrastrar.
    fn vista(&mut self, ui: &mut Ui) {
        let (r, resp) = ui.allocate_exact_size(CAJA, Sense::drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Vista previa del JPG"));
        let e = ui.ctx().pixels_per_point();
        let (w, h) = (self.doc.w, self.doc.h);
        let cabe = [(CAJA.x * e) as usize, (CAJA.y * e) as usize];
        let (tw, th) = (w.min(cabe[0]), h.min(cabe[1]));
        let mueve = resp.drag_delta() * e;
        self.esquina[0] = (self.esquina[0] - mueve.x).clamp(0.0, (w - tw) as f32);
        self.esquina[1] = (self.esquina[1] - mueve.y).clamp(0.0, (h - th) as f32);
        ui.painter().rect_filled(r, 0.0, Color32::from_gray(30));
        if let Some(p) = &self.prueba {
            let zona = [self.esquina[0] as usize, self.esquina[1] as usize, tw, th];
            if self.dibujo.as_ref().is_none_or(|d| d.1 != zona || d.2 != p.calidad) {
                let [x0, y0, ..] = zona;
                let fila = |y: usize| p.rgb[(y * w + x0) * 3..][..tw * 3].as_chunks::<3>().0;
                let px = (y0..y0 + th).flat_map(fila).map(|c| Color32::from_rgb(c[0], c[1], c[2]));
                let img = ColorImage::new([tw, th], px.collect());
                match &mut self.dibujo {
                    Some(d) => {
                        d.0.set(img, TextureOptions::NEAREST);
                        (d.1, d.2) = (zona, p.calidad);
                    }
                    d => *d = Some((ui.ctx().load_texture("jpg", img, TextureOptions::NEAREST), zona, p.calidad)),
                }
            }
            let t = &self.dibujo.as_ref().unwrap().0;
            let m = Rect::from_center_size(r.center(), vec2(tw as f32, th as f32) / e);
            ui.painter().image(t.id(), m, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(75)), StrokeKind::Inside);
        if w > tw || h > th {
            resp.on_hover_and_drag_cursor(CursorIcon::Grab).on_hover_text("Arrastra para ver otra parte");
        }
    }
}

fn peso(n: usize) -> String {
    match n as f64 / 1024.0 {
        k if k < 1000.0 => format!("{:.0} KB", k.max(1.0)),
        k => format!("{:.1} MB", k / 1024.0).replace('.', ","),
    }
}
