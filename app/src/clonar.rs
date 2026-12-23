//! Tampon de clonar: Ctrl+clic elige el origen y al pintar se copia desde ahi.
//! Como en Paint.NET es alineado: la distancia al origen se fija con el primer trazo y
//! se mantiene en los siguientes hasta elegir otro origen.
use crate::pestana::Pestana;
use eframe::egui::{Color32, Painter, Stroke, vec2};
use nucleo::Capa;
use nucleo::trazo::{Punta, Tinta, Trazo};

pub struct Clon {
    /// Centro del pixel elegido.
    punto: [f32; 2],
    /// Capa en la que se hizo Ctrl+clic: de ella se copia, sea cual sea la activa.
    capa: usize,
    nombre: String,
    /// Del destino al origen, en pixeles enteros. `None` hasta el primer trazo.
    desfase: Option<[i32; 2]>,
}

impl Pestana {
    pub fn elegir_origen(&mut self, p: [f32; 2]) {
        let (capa, nombre) = (self.doc.activa, self.doc.capa().nombre.clone());
        self.clon = Some(Clon { punto: p.map(|v| v.floor() + 0.5), capa, nombre, desfase: None });
    }

    /// El trazo que copia, ya con el primer punto pintado.
    pub fn empezar_clon(&mut self, p: [f32; 2], punta: Punta, todo: bool) -> Result<Trazo, &'static str> {
        let Some(c) = &mut self.clon else {
            return Err("Primero elige de dónde copiar: Ctrl+clic sobre la imagen");
        };
        let fuente: Capa = if todo {
            self.doc.componer()
        } else {
            // Por si las capas cambiaron de orden despues de elegir el origen.
            let capas = &self.doc.capas;
            let mismo = |x: &&Capa| x.nombre == c.nombre;
            let capa = capas.get(c.capa).filter(mismo).or_else(|| capas.iter().find(mismo));
            capa.ok_or("La capa del origen ya no existe: elige otro con Ctrl+clic")?.clone()
        };
        let d = *c.desfase.get_or_insert_with(|| [0, 1].map(|i| (c.punto[i].floor() - p[i].floor()) as i32));
        let mut trazo = Trazo::nuevo(self.doc.capa(), Tinta::Clonar { dx: d[0], dy: d[1] }, punta).con_fuente(fuente);
        let sel = self.doc.seleccion.clone();
        trazo.hasta(self.doc.capa_mut(), sel.as_deref(), p);
        Ok(trazo)
    }

    /// Punto de la imagen del que se esta copiando: acompana al pincel una vez alineado.
    pub fn punto_origen(&self) -> Option<[f32; 2]> {
        let c = self.clon.as_ref()?;
        Some(match (c.desfase, self.cursor) {
            (Some(d), Some(p)) => [p[0] + d[0] as f32, p[1] + d[1] as f32],
            _ => c.punto,
        })
    }

    pub fn marca_origen(&self, p: &Painter) {
        let Some(q) = self.punto_origen() else { return };
        let q = self.vista.a_pantalla(q);
        for (ancho, color) in [(3.0, Color32::from_black_alpha(160)), (1.0, Color32::WHITE)] {
            let s = Stroke::new(ancho, color);
            p.circle_stroke(q, 5.0, s);
            for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                p.line_segment([q - d * 9.0, q + d * 9.0], s);
            }
        }
    }
}
