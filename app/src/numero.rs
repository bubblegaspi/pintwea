//! Cajitas de numeros en pixeles: se escriben, se arrastran, o cambian con las flechas y la rueda.
use eframe::egui::{DragValue, Event, Id, Key, Modifiers, MouseWheelUnit, Response, Ui, Vec2, emath::Numeric, vec2};
use std::ops::RangeInclusive;

/// Tope de los tamanos en pixeles: lo que entra en 16 bits, cuatro veces el lado mas grande de una imagen.
pub const MAX_PX: f32 = u16::MAX as f32;
/// Lo que hay que deslizar en un panel tactil para que cuente como un paso de la rueda.
const PASO_TACTIL: f32 = 24.0;

/// Cuanto piden sumar las flechas y la rueda a la cajita que se agrega justo despues: de uno en uno,
/// o de diez en diez con Control.
pub fn pasos(ui: &mut Ui) -> f64 {
    if !ui.is_enabled() {
        return 0.0;
    }
    let id = ui.next_auto_id();
    let mut n = 0.0;
    if ui.memory(|m| m.has_focus(id)) {
        ui.input_mut(|i| {
            for (m, k) in [(Modifiers::COMMAND, 10.0), (Modifiers::NONE, 1.0)] {
                n += k * i.count_and_consume_key(m, Key::ArrowUp) as f64;
                n -= k * i.count_and_consume_key(m, Key::ArrowDown) as f64;
            }
        });
    }
    if ui.ctx().read_response(id).is_some_and(|r| r.hovered()) {
        n += rueda(ui, id.with("rueda"));
    }
    n
}

fn rueda(ui: &mut Ui, id: Id) -> f64 {
    // Hay ruedas y paneles tactiles que mandan fracciones de paso: se juntan hasta completar uno.
    let mut resto = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    let mut n = 0.0;
    ui.input_mut(|i| {
        for e in &i.events {
            if let Event::MouseWheel { unit, delta, modifiers, .. } = e {
                resto += if *unit == MouseWheelUnit::Point { delta.y / PASO_TACTIL } else { delta.y };
                n += resto.trunc() as f64 * if modifiers.command { 10.0 } else { 1.0 };
                resto = resto.fract();
            }
        }
        // Que no se desplace ademas lo que hay alrededor.
        i.smooth_scroll_delta = Vec2::ZERO;
    });
    ui.data_mut(|d| d.insert_temp(id, resto));
    n
}

/// Cajita con «px».
pub fn px<N: Numeric>(ui: &mut Ui, v: &mut N, rango: RangeInclusive<N>) -> Response {
    caja(ui, v, rango, " px")
}

pub fn caja<N: Numeric>(ui: &mut Ui, v: &mut N, rango: RangeInclusive<N>, sufijo: &str) -> Response {
    let (antes, n) = (v.to_f64(), pasos(ui));
    if n != 0.0 {
        *v = N::from_f64((antes.round() + n).clamp(rango.start().to_f64(), rango.end().to_f64()));
    }
    // Siempre del mismo ancho: lo de al lado no baila al pasar de 99 a 100.
    let tam = vec2(66.0, ui.spacing().interact_size.y);
    let mut r = ui.add(DragValue::new(v).range(rango).max_decimals(0).suffix(sufijo).min_size(tam));
    if v.to_f64() != antes {
        r.mark_changed();
    }
    r
}
