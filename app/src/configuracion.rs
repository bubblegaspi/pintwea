//! La ventana «Preferencias». Lo que se elige se ve en el acto y se recuerda entre sesiones;
//! «Cancelar» lo deja como estaba al abrirla.
use crate::app::{App, Fin, Orden};
use crate::color::{Barras, Partes};
use crate::iconos::Glifo;
use crate::iconos_menu::{self, Dibujo, icono};
use crate::inicio::Inicio;
use crate::numero;
use crate::recordar::Ajustes;
use crate::suave;
use crate::tema::Tema;
use crate::vista::ZOOM_MAX;
use eframe::egui::{
    self, Align, Button, ComboBox, Key, Layout, Modifiers, Popup, RichText, Sense, Ui, UiBuilder, emath::Numeric, vec2,
};

use std::ops::RangeInclusive;
use std::str::FromStr;

#[derive(Clone, PartialEq, Debug)]
pub struct Preferencias {
    pub tema: Tema,
    /// Lineas entre los pixeles, y desde que zoom (en %).
    pub cuadricula: bool,
    pub cuadricula_desde: u32,
    pub color: Partes,
    pub inicio: Inicio,
    /// Tamano del lienzo en blanco, y si no lleva fondo.
    pub lienzo: [usize; 2],
    pub transparente: bool,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self {
            tema: Tema::default(),
            cuadricula: true,
            cuadricula_desde: 1000,
            color: Partes::default(),
            inicio: Inicio::default(),
            lienzo: [1280, 720],
            transparente: false,
        }
    }
}

/// Uno mas grande haria lento cada arranque; para eso esta «Imagen nueva».
const LADO: RangeInclusive<usize> = 1..=8192;
/// Mas abajo las lineas taparian la imagen.
const CUADRICULA: RangeInclusive<u32> = 300..=(ZOOM_MAX * 100.0) as u32;

impl Preferencias {
    /// Para el archivo de ajustes.
    pub fn lineas(&self) -> Vec<(&'static str, String)> {
        vec![
            ("tema", self.tema.clave().into()),
            ("cuadricula", self.cuadricula.to_string()),
            ("cuadricula_desde", self.cuadricula_desde.to_string()),
            ("color_barras", self.color.barras.clave().into()),
            ("color_paleta", self.color.paleta.to_string()),
            ("color_recientes", self.color.recientes.to_string()),
            ("inicio", self.inicio.clave().into()),
            ("lienzo_ancho", self.lienzo[0].to_string()),
            ("lienzo_alto", self.lienzo[1].to_string()),
            ("lienzo_transparente", self.transparente.to_string()),
        ]
    }

    /// Lo que no se entiende se queda como viene.
    pub fn leer(&mut self, k: &str, v: &str) {
        match k {
            "tema" => self.tema = Tema::de_clave(v),
            "cuadricula" => poner(&mut self.cuadricula, v, |_| true),
            "cuadricula_desde" => poner(&mut self.cuadricula_desde, v, |n| CUADRICULA.contains(n)),
            "color_barras" => {
                self.color.barras = Barras::TODAS.into_iter().find(|b| b.clave() == v).unwrap_or_default();
            }
            "color_paleta" => poner(&mut self.color.paleta, v, |_| true),
            "color_recientes" => poner(&mut self.color.recientes, v, |_| true),
            "inicio" => self.inicio = Inicio::TODOS.into_iter().find(|i| i.clave() == v).unwrap_or_default(),
            "lienzo_ancho" => poner(&mut self.lienzo[0], v, |n| LADO.contains(n)),
            "lienzo_alto" => poner(&mut self.lienzo[1], v, |n| LADO.contains(n)),
            "lienzo_transparente" => poner(&mut self.transparente, v, |_| true),
            _ => {}
        }
    }
}

fn poner<T: FromStr>(a: &mut T, v: &str, sirve: impl Fn(&T) -> bool) {
    if let Some(v) = v.parse().ok().filter(sirve) {
        *a = v;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seccion {
    Apariencia,
    Lienzo,
    Color,
    Inicio,
}

impl Seccion {
    pub const TODAS: [Seccion; 4] = [Seccion::Apariencia, Seccion::Lienzo, Seccion::Color, Seccion::Inicio];

    pub fn nombre(self) -> &'static str {
        match self {
            Seccion::Apariencia => "Apariencia",
            Seccion::Lienzo => "Lienzo",
            Seccion::Color => "Color",
            Seccion::Inicio => "Al abrir",
        }
    }
}

pub const ANCHO: f32 = 520.0;
const ALTO: f32 = 190.0;
const LISTA: f32 = 120.0;
const ETIQUETA: f32 = 180.0;
const CAMPO: f32 = 190.0;

pub struct Ventana {
    antes: Preferencias,
    altos: [Option<f32>; 2],
    pub seccion: Seccion,
}

impl Ventana {
    pub fn abrir(a: &Ajustes) -> Self {
        Self { antes: a.pref.clone(), altos: [a.alto_color, a.alto_color_mas], seccion: Seccion::Apariencia }
    }

    pub fn volver(self, a: &mut Ajustes) {
        a.pref = self.antes;
        [a.alto_color, a.alto_color_mas] = self.altos;
    }

    pub fn cuerpo(&mut self, ui: &mut Ui, a: &mut Ajustes) -> Fin {
        let habia_menu = Popup::is_any_open(ui.ctx());
        ui.heading("Preferencias");
        ui.separator();
        // Siempre del mismo alto, para que la ventana no salte al cambiar de seccion.
        let zona = vec2(ui.available_width(), ALTO);
        ui.allocate_ui_with_layout(zona, Layout::left_to_right(Align::Min), |ui| {
            ui.set_min_height(ALTO);
            ui.vertical(|ui| {
                ui.set_width(LISTA);
                ui.spacing_mut().item_spacing.y = 2.0;
                for s in Seccion::TODAS {
                    let (r, resp) = ui.allocate_exact_size(vec2(LISTA, 28.0), Sense::click());
                    let elegida = s == self.seccion;
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, elegida, s.nombre()));
                    let v = suave::visuales(ui, &resp, elegida, false);
                    ui.painter().rect_filled(r, 3.0, v.weak_bg_fill);
                    let (lugar, fuente) = (r.left_center() + vec2(8.0, 0.0), egui::FontId::proportional(13.5));
                    ui.painter().text(lugar, egui::Align2::LEFT_CENTER, s.nombre(), fuente, v.text_color());
                    if resp.clicked() {
                        self.seccion = s;
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| match self.seccion {
                Seccion::Apariencia => apariencia(ui, &mut a.pref),
                Seccion::Lienzo => lienzo(ui, &mut a.pref),
                Seccion::Color => color(ui, a),
                Seccion::Inicio => inicio(ui, &mut a.pref),
            });
        });
        ui.separator();
        let mut fin = Fin::Seguir;
        ui.horizontal(|ui| {
            let fabrica = Preferencias::default();
            let b = ui.add_enabled(a.pref != fabrica, Button::new("Restablecer todo"));
            let ayuda = "Vuelven los valores de fábrica. No toca las imágenes recientes ni el tamaño de la ventana";
            if b.on_hover_text(ayuda).clicked() {
                a.pref = fabrica;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let cancelar = ui.button("Cancelar").on_hover_text("Dejar todo como estaba");
                let aceptar = ui.add(suave::principal("Aceptar"));
                if cancelar.clicked() {
                    fin = Fin::Cancelar;
                } else if aceptar.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    fin = Fin::Aceptar;
                }
            });
        });
        // Con una lista abierta, Escape y Enter son de la lista.
        if habia_menu {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return Fin::Seguir;
        }
        fin
    }
}

fn apariencia(ui: &mut Ui, p: &mut Preferencias) {
    lista(ui, "Tema", &mut p.tema, &Tema::OPCIONES.map(|t| (t, t.nombre())));
}

fn lienzo(ui: &mut Ui, p: &mut Preferencias) {
    ui.checkbox(&mut p.cuadricula, "Cuadrícula de píxeles al acercarse mucho");
    ui.add_enabled_ui(p.cuadricula, |ui| {
        numero(ui, "Mostrarla desde un zoom de", &mut p.cuadricula_desde, CUADRICULA, " %");
    });
}

fn color(ui: &mut Ui, a: &mut Ajustes) {
    let antes = a.pref.color;
    let c = &mut a.pref.color;
    ui.label("Lo que se muestra en el panel de color:");
    lista(ui, "Barras de color", &mut c.barras, &Barras::TODAS.map(|b| (b, b.nombre())));
    ui.checkbox(&mut c.paleta, "Paleta rápida");
    ui.checkbox(&mut c.recientes, "Colores usados hace poco");
    if *c != antes {
        // El alto elegido a mano era para lo que se mostraba antes.
        (a.alto_color, a.alto_color_mas) = (None, None);
    }
}

fn inicio(ui: &mut Ui, p: &mut Preferencias) {
    let antes = (p.lienzo, p.transparente);
    lista(ui, "Empezar con", &mut p.inicio, &Inicio::TODOS.map(|i| (i, i.nombre())));
    numero(ui, "Ancho del lienzo", &mut p.lienzo[0], LADO, " px");
    numero(ui, "Alto del lienzo", &mut p.lienzo[1], LADO, " px");
    lista(ui, "Fondo del lienzo", &mut p.transparente, &[(false, "Blanco"), (true, "Transparente")]);
    let nota = "El lienzo es también el que propone «Imagen nueva». Lo demás se nota la próxima vez que abras Pintwea.";
    ui.label(RichText::new(nota).weak());
    if (p.lienzo, p.transparente) != antes {
        crate::nueva::olvidar(ui.ctx());
    }
}

fn fila<R>(ui: &mut Ui, etiqueta: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(ETIQUETA, ui.spacing().interact_size.y), Sense::hover());
        ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center))).label(etiqueta);
        f(ui)
    })
    .inner
}

fn numero<N: Numeric>(ui: &mut Ui, etiqueta: &str, v: &mut N, rango: RangeInclusive<N>, sufijo: &str) {
    fila(ui, etiqueta, |ui| numero::caja(ui, v, rango, sufijo).accessible_name(etiqueta));
}

fn lista<T: PartialEq + Clone>(ui: &mut Ui, etiqueta: &str, v: &mut T, opciones: &[(T, &str)]) {
    fila(ui, etiqueta, |ui| {
        let actual = opciones.iter().find(|o| o.0 == *v).map_or("", |o| o.1);
        let c = ComboBox::from_id_salt(etiqueta).selected_text(actual).width(CAMPO);
        let r = c.show_ui(ui, |ui| {
            for (o, nombre) in opciones {
                ui.selectable_value(v, o.clone(), *nombre);
            }
        });
        r.response.accessible_name(etiqueta);
    });
}

impl App {
    pub fn menu_configuracion(&mut self, ui: &mut Ui) {
        ui.menu_button("Configuración", |ui| {
            iconos_menu::preparar(ui, 214.0);
            let b = Button::new((icono(iconos_menu::de_orden(Orden::Preferencias)), "Preferencias…"));
            if ui.add(b.shortcut_text("Ctrl+,")).clicked() {
                self.ejecutar(ui.ctx(), Orden::Preferencias);
            }
            ui.menu_button((icono(Glifo::Menu(Dibujo::Tema)), "Tema"), |ui| {
                ui.set_min_width(130.0);
                for t in Tema::OPCIONES {
                    ui.selectable_value(&mut self.memoria.ajustes.pref.tema, t, t.nombre());
                }
            });
        });
    }
}
