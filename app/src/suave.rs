//! Transiciones al pasar el mouse: entran casi al instante y se van despacio.
use crate::app::ACENTO;
use eframe::egui::class::{ClassName, HasClasses};
use eframe::egui::style::WidgetVisuals;
use eframe::egui::theme::{DefaultStyle, StyleProvider};
use eframe::egui::widget_style::{ButtonStyle, CheckboxStyle, StyleArgs, TextEditStyle, WidgetState};
use eframe::egui::{Button, Color32, Context, Id, Response, Stroke, Ui};
use std::collections::HashMap;

const ENTRA: f32 = 0.05;
const SALE: f32 = 0.18;
const PRINCIPAL: ClassName = ClassName::from_static("pintwea::principal");

type Colores = [Color32; 3];

fn mezcla(a: Colores, b: Colores, t: f32) -> Colores {
    [0, 1, 2].map(|i| a[i].lerp_to_gamma(b[i], t))
}

struct Paso {
    de: Colores,
    a: Colores,
    inicio: f64,
    dura: f32,
    pasada: u64,
}

impl Paso {
    /// Colores de este momento, y si ya llego.
    fn ahora(&self, hora: f64) -> (Colores, bool) {
        let t = ((hora - self.inicio) as f32 / self.dura).clamp(0.0, 1.0);
        (mezcla(self.de, self.a, t * (2.0 - t)), t >= 1.0)
    }
}

/// Lleva los colores de cada control de un estado a otro. egui no dice de que control se trata, asi
/// que se reconoce por su sitio: el panel en el que esta y cuantos se dibujaron antes en el. Si algo
/// aparece o desaparece, lo peor que puede pasar es una transicion de mas.
#[derive(Default)]
struct Suave {
    pasada: u64,
    cuenta: HashMap<Id, u32>,
    pasos: HashMap<(Id, u32), Paso>,
}

impl Suave {
    fn colores(&mut self, args: &StyleArgs<'_>, meta: Colores) -> Colores {
        let pasada = args.ctx.cumulative_pass_nr();
        if pasada != self.pasada {
            let ultima = std::mem::replace(&mut self.pasada, pasada);
            self.pasos.retain(|_, p| p.pasada == ultima);
            self.cuenta.clear();
        }
        let n = self.cuenta.entry(args.stack.unique_id).or_default();
        let clave = (args.stack.unique_id, *n);
        *n += 1;
        let hora = args.ctx.input(|i| i.time);
        let quieto = Paso { de: meta, a: meta, inicio: f64::NEG_INFINITY, dura: SALE, pasada };
        let p = self.pasos.entry(clave).or_insert(quieto);
        p.pasada = pasada;
        if p.a != meta {
            let dura = if args.state == WidgetState::Inactive { SALE } else { ENTRA };
            *p = Paso { de: p.ahora(hora).0, a: meta, inicio: hora, dura, pasada };
        }
        let (c, listo) = p.ahora(hora);
        if !listo {
            args.ctx.request_repaint();
        }
        c
    }
}

impl StyleProvider<ButtonStyle> for Suave {
    fn style(&mut self, args: &StyleArgs<'_>) -> ButtonStyle {
        let mut e: ButtonStyle = DefaultStyle.style(args);
        let a = &mut e.atom_layout;
        let luz = match args.state {
            WidgetState::Hovered => Some((Color32::WHITE, 0.14)),
            WidgetState::Active => Some((Color32::BLACK, 0.14)),
            _ => None,
        };
        if args.classes.has_class(&PRINCIPAL) {
            a.frame.fill = ACENTO;
            a.text_style.color = Color32::WHITE;
        }
        if a.frame.fill == ACENTO {
            a.frame.fill = luz.map_or(ACENTO, |(c, t)| ACENTO.lerp_to_gamma(c, t));
            a.frame.stroke.color = a.frame.fill;
        }
        let c = self.colores(args, [a.frame.fill, a.frame.stroke.color, a.text_style.color]);
        [a.frame.fill, a.frame.stroke.color, a.text_style.color] = c;
        e
    }
}

impl StyleProvider<CheckboxStyle> for Suave {
    fn style(&mut self, args: &StyleArgs<'_>) -> CheckboxStyle {
        let mut e: CheckboxStyle = DefaultStyle.style(args);
        let (f, t) = (&mut e.checkbox_frame, &mut e.atom_layout.text_style.color);
        [f.fill, f.stroke.color, *t] = self.colores(args, [f.fill, f.stroke.color, *t]);
        e.check_stroke.color = *t;
        e
    }
}

/// El campo en el que se escribe se marca con el acento: el blanco no se ve en el tema claro.
struct Campo;

impl StyleProvider<TextEditStyle> for Campo {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut e: TextEditStyle = DefaultStyle.style(args);
        if args.state == WidgetState::Active {
            e.atom_layout.frame.stroke.color = ACENTO;
        }
        e
    }
}

pub fn preparar(ctx: &Context) {
    ctx.replace_widget_theme::<ButtonStyle>(Suave::default());
    ctx.replace_widget_theme::<CheckboxStyle>(Suave::default());
    ctx.replace_widget_theme::<TextEditStyle>(Campo);
}

/// Boton que acepta un dialogo.
pub fn principal(texto: &str) -> Button<'_> {
    Button::new(texto).with_class(PRINCIPAL)
}

/// De 0 a 1, cuanto se nota el mouse sobre algo que se dibuja a mano.
pub fn encima(ui: &Ui, resp: &Response) -> f32 {
    let si = resp.hovered();
    ui.ctx().animate_bool_with_time(resp.id.with("encima"), si, if si { ENTRA } else { SALE })
}

/// Como `interact_selectable`, con transicion. Sin `fondo`, lo que no se toca no tiene relleno.
pub fn visuales(ui: &Ui, resp: &Response, elegido: bool, fondo: bool) -> WidgetVisuals {
    let mut v = ui.style().interact_selectable(resp, elegido);
    let t = encima(ui, resp);
    if elegido {
        v.weak_bg_fill = ACENTO.lerp_to_gamma(Color32::WHITE, 0.14 * t);
        v.fg_stroke.color = Color32::WHITE;
    } else if !resp.is_pointer_button_down_on() {
        let w = &ui.visuals().widgets;
        let quieto = if fondo { w.inactive.weak_bg_fill } else { w.hovered.weak_bg_fill.gamma_multiply(0.0) };
        v.weak_bg_fill = quieto.lerp_to_gamma(w.hovered.weak_bg_fill, t);
        let c = w.inactive.fg_stroke.color.lerp_to_gamma(w.hovered.fg_stroke.color, t);
        v.fg_stroke = Stroke::new(v.fg_stroke.width, c);
    }
    v
}
