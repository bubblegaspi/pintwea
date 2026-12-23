//! Los temas: colores de toda la interfaz. Lo que se dibuja a mano los saca de `Visuals`.
use crate::app::{ACENTO, App};
use crate::iconos::Glifo;
use crate::iconos_menu::{self, Dibujo, icono};
use eframe::egui::{self, Color32, Stroke, Ui, Visuals, vec2};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tema {
    Claro,
    #[default]
    Oscuro,
    MuyOscuro,
}

/// Grises sin tinte: un fondo con color engana al elegir colores.
struct Grises {
    panel: u8,
    ventana: u8,
    marco: u8,
    /// Alrededor de la imagen y en el fondo de los diales.
    lienzo: u8,
    escribir: u8,
    tenue: u8,
    /// Barras deslizantes y casillas.
    barra: u8,
    /// Relleno, borde y texto de lo que no se toca, lo quieto, bajo el mouse, apretado y abierto.
    controles: [[u8; 3]; 5],
}

impl Tema {
    pub const TODOS: [Tema; 3] = [Tema::Claro, Tema::Oscuro, Tema::MuyOscuro];

    pub fn nombre(self) -> &'static str {
        match self {
            Tema::Claro => "Claro",
            Tema::Oscuro => "Oscuro",
            Tema::MuyOscuro => "Muy oscuro",
        }
    }

    /// Como se guarda en los ajustes.
    pub fn clave(self) -> &'static str {
        match self {
            Tema::Claro => "claro",
            Tema::Oscuro => "oscuro",
            Tema::MuyOscuro => "muy_oscuro",
        }
    }

    pub fn de_clave(s: &str) -> Self {
        Self::TODOS.into_iter().find(|t| t.clave() == s).unwrap_or_default()
    }

    fn grises(self) -> Grises {
        match self {
            Tema::Claro => Grises {
                panel: 243,
                ventana: 250,
                marco: 196,
                lienzo: 205,
                escribir: 255,
                tenue: 235,
                barra: 208,
                controles: [[243, 212, 60], [226, 208, 40], [214, 176, 15], [198, 150, 0], [216, 184, 15]],
            },
            Tema::Oscuro => Grises {
                panel: 43,
                ventana: 50,
                marco: 78,
                lienzo: 30,
                escribir: 30,
                tenue: 48,
                barra: 62,
                controles: [[43, 66, 210], [62, 62, 222], [76, 104, 245], [90, 125, 255], [70, 96, 245]],
            },
            Tema::MuyOscuro => Grises {
                panel: 20,
                ventana: 26,
                marco: 56,
                lienzo: 9,
                escribir: 10,
                tenue: 25,
                barra: 42,
                controles: [[20, 42, 198], [38, 38, 212], [52, 78, 240], [66, 98, 255], [46, 70, 240]],
            },
        }
    }

    fn visuales(self) -> Visuals {
        let (claro, c, g) = (self == Tema::Claro, self.grises(), Color32::from_gray);
        let mut v = if claro { Visuals::light() } else { Visuals::dark() };
        v.panel_fill = g(c.panel);
        v.window_fill = g(c.ventana);
        v.window_stroke = Stroke::new(1.0, g(c.marco));
        v.extreme_bg_color = g(c.lienzo);
        v.text_edit_bg_color = Some(g(c.escribir));
        v.faint_bg_color = g(c.tenue);
        v.warn_fg_color = if claro { Color32::from_rgb(150, 85, 0) } else { Color32::from_rgb(250, 200, 110) };
        v.selection.bg_fill = ACENTO;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.window_corner_radius = 4.into();
        v.menu_corner_radius = 4.into();
        let w = &mut v.widgets;
        let estados = [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open];
        for (e, [relleno, borde, texto]) in estados.into_iter().zip(c.controles) {
            e.weak_bg_fill = g(relleno);
            e.bg_fill = g(relleno);
            e.bg_stroke = Stroke::new(1.0, g(borde));
            e.fg_stroke.color = g(texto);
            e.corner_radius = 3.into();
            e.expansion = 0.0;
        }
        w.inactive.bg_fill = g(c.barra);
        // Bajo el mouse, el borde toma algo del acento.
        w.hovered.bg_stroke.color = w.hovered.bg_stroke.color.lerp_to_gamma(ACENTO, 0.5);
        v.slider_trailing_fill = true;
        v.popup_shadow = egui::Shadow::NONE;
        v.window_shadow = egui::Shadow::NONE;
        v
    }

    pub fn aplicar(self, ctx: &egui::Context) {
        let v = self.visuales();
        ctx.set_theme(if v.dark_mode { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| s.visuals = v.clone());
    }
}

/// Lo que no cambia de un tema a otro. Se llama una vez al abrir.
pub fn preparar(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("Inter".into(), egui::FontData::from_static(include_bytes!("../assets/Inter.ttf")).into());
    f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "Inter".into());
    ctx.set_fonts(f);
    crate::suave::preparar(ctx);
    // Ctrl + y Ctrl - son para la imagen, no para la interfaz.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(8.0, 4.0);
        s.spacing.slider_width = 110.0;
        // Lo que mide un boton: asi todo lo de una fila tiene el mismo alto y queda centrado.
        s.spacing.interact_size.y = 24.0;
    });
    Tema::default().aplicar(ctx);
}

impl App {
    pub fn menu_configuracion(&mut self, ui: &mut Ui) {
        ui.menu_button("Configuración", |ui| {
            iconos_menu::preparar(ui, 174.0);
            ui.menu_button((icono(Glifo::Menu(Dibujo::Tema)), "Tema"), |ui| {
                ui.set_min_width(130.0);
                let tema = &mut self.memoria.ajustes.tema;
                for t in Tema::TODOS {
                    if ui.selectable_value(tema, t, t.nombre()).changed() {
                        t.aplicar(ui.ctx());
                    }
                }
            });
        });
    }
}
