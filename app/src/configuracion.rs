//! La ventana «Preferencias». Lo que se elige se ve en el acto y se recuerda entre sesiones;
//! «Cancelar» lo deja como estaba al abrirla.
use crate::app::{App, Fin, Orden};
use crate::iconos::Glifo;
use crate::iconos_menu::{self, Dibujo, icono};
use crate::recordar::Ajustes;
use crate::suave;
use crate::tema::Tema;
use eframe::egui::{self, Align, Button, ComboBox, Key, Layout, Modifiers, Popup, Sense, Ui, UiBuilder, vec2};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Preferencias {
    pub tema: Tema,
}

impl Preferencias {
    /// Para el archivo de ajustes.
    pub fn lineas(&self) -> Vec<(&'static str, String)> {
        vec![("tema", self.tema.clave().into())]
    }

    /// Lo que no se entiende se queda como viene.
    pub fn leer(&mut self, k: &str, v: &str) {
        if k == "tema" {
            self.tema = Tema::de_clave(v);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seccion {
    Apariencia,
}

impl Seccion {
    pub const TODAS: [Seccion; 1] = [Seccion::Apariencia];

    pub fn nombre(self) -> &'static str {
        match self {
            Seccion::Apariencia => "Apariencia",
        }
    }
}

pub const ANCHO: f32 = 520.0;
const ALTO: f32 = 190.0;
const LISTA: f32 = 120.0;
const ETIQUETA: f32 = 150.0;
const CAMPO: f32 = 190.0;

pub struct Ventana {
    antes: Preferencias,
    pub seccion: Seccion,
}

impl Ventana {
    pub fn abrir(a: &Ajustes) -> Self {
        Self { antes: a.pref.clone(), seccion: Seccion::Apariencia }
    }

    pub fn volver(self, a: &mut Ajustes) {
        a.pref = self.antes;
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

fn fila<R>(ui: &mut Ui, etiqueta: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(ETIQUETA, ui.spacing().interact_size.y), Sense::hover());
        ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center))).label(etiqueta);
        f(ui)
    })
    .inner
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
