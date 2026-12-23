//! Con que se empieza: un lienzo en blanco, la ultima imagen o ninguna.
use crate::app::{App, Orden};
use crate::iconos_menu::{de_orden, icono};
use eframe::egui::{self, Button, RichText, Ui, UiBuilder, vec2};
use nucleo::Documento;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Inicio {
    #[default]
    Blanco,
    Ultima,
    Nada,
}

impl Inicio {
    pub const TODOS: [Inicio; 3] = [Inicio::Blanco, Inicio::Ultima, Inicio::Nada];

    pub fn nombre(self) -> &'static str {
        match self {
            Inicio::Blanco => "Un lienzo en blanco",
            Inicio::Ultima => "La última imagen",
            Inicio::Nada => "Ninguna imagen",
        }
    }

    pub fn clave(self) -> &'static str {
        match self {
            Inicio::Blanco => "blanco",
            Inicio::Ultima => "ultima",
            Inicio::Nada => "nada",
        }
    }
}

impl Orden {
    /// Tiene sentido aunque no haya ninguna imagen abierta.
    pub fn sin_imagen(self) -> bool {
        use Orden::*;
        matches!(self, Nuevo | Abrir | Pegar | Salir | Atajos | Preferencias | PantallaCompleta)
    }
}

impl App {
    /// Se llama una vez, con los ajustes ya leidos.
    pub fn empezar(&mut self, ctx: &egui::Context, rutas: Vec<PathBuf>) {
        self.empezar_de_cero();
        let ultima = self.memoria.recientes.first().filter(|r| r.is_file()).cloned();
        if rutas.is_empty()
            && self.memoria.ajustes.pref.inicio == Inicio::Ultima
            && let Some(r) = ultima
        {
            self.abrir(ctx, r);
        }
        for r in rutas {
            self.abrir(ctx, r);
        }
    }

    /// Lo que queda al cerrar la ultima imagen. Siempre hay una pestana: sin ninguna imagen es una
    /// vacia que no se muestra y que se va con la primera que llegue.
    pub fn empezar_de_cero(&mut self) {
        let p = &self.memoria.ajustes.pref;
        let nada = p.inicio == Inicio::Nada;
        let fondo = (!nada && !p.transparente).then_some([255; 4]);
        let doc = Documento::nuevo(p.lienzo[0], p.lienzo[1], fondo);
        self.agregar("Sin título".into(), None, doc);
        self.sin_imagen = nada;
    }

    /// Lo que se ve en lugar del lienzo cuando no hay imagenes.
    pub fn invitar(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        ui.painter().rect_filled(r, 0.0, ui.visuals().extreme_bg_color);
        let zona = egui::Rect::from_center_size(r.center(), vec2(300.0, 90.0));
        let mut orden = None;
        ui.scope_builder(UiBuilder::new().max_rect(zona), |ui| {
            if self.dialogo.is_some() {
                ui.disable();
            }
            ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("No hay ninguna imagen abierta").size(16.0)));
            ui.horizontal(|ui| {
                for (texto, o) in [("Crear una…", Orden::Nuevo), ("Abrir una…", Orden::Abrir)] {
                    let b = Button::new((icono(de_orden(o)), texto));
                    if ui.add_sized([146.0, 30.0], b).clicked() {
                        orden = Some(o);
                    }
                }
            });
            ui.vertical_centered(|ui| ui.label(RichText::new("También puedes soltarla aquí o pegarla").weak()));
        });
        if let Some(o) = orden {
            self.ejecutar(ui.ctx(), o);
        }
    }
}
