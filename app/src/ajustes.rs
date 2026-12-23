//! Controles de cada ajuste y efecto, y sus valores iniciales.
use eframe::egui::{self, Color32, Rect, Sense, Slider, Stroke, StrokeKind, Ui, pos2, vec2};
use nucleo::filtros::{Ajuste, Borde, Direccion};
use nucleo::tonos::{Curvas, Niveles};

const DIRECCIONES: [(Direccion, &str); 3] =
    [(Direccion::Fuera, "Hacia fuera"), (Direccion::Dentro, "Hacia dentro"), (Direccion::Ambas, "Ambas")];
const FORMAS: [(u32, &str); 6] =
    [(0, "Círculo"), (3, "Triángulo"), (4, "Cuadrado"), (5, "Pentágono"), (6, "Hexágono"), (8, "Octágono")];
const MEDIO: [f32; 2] = [0.0, 0.0];
const EXTENDER: Borde = Borde::Extender;
const BORDES: [(Borde, &str); 3] =
    [(Borde::Extender, "Extender"), (Borde::Reflejar, "Reflejar"), (Borde::Transparente, "Transparente")];

pub const DESENFOQUES: [Ajuste; 8] = [
    Ajuste::Desenfoque { radio: 5.0, borde: EXTENDER },
    Ajuste::Movimiento { angulo: 25.0, distancia: 10.0, centrado: true, calidad: 5, borde: EXTENDER },
    Ajuste::Radial { angulo: 2.0, centro: MEDIO, centrado: true, calidad: 5, borde: EXTENDER },
    Ajuste::Zoom { cantidad: 10.0, centro: MEDIO, direccion: Direccion::Fuera, calidad: 5, borde: Borde::Extender },
    Ajuste::Lente { radio: 8.0, brillo: 0.0, lados: 0, giro: 0.0, calidad: 10, borde: EXTENDER },
    Ajuste::Superficie { radio: 6.0, umbral: 15.0 },
    Ajuste::Mediana { radio: 5.0, percentil: 50.0 },
    Ajuste::Fragmentos { cantidad: 4.0, distancia: 8.0, giro: 0.0 },
];

pub const RUIDOS: [Ajuste; 2] = [
    Ajuste::Ruido { intensidad: 25.0, saturacion: 40.0, cobertura: 100.0, semilla: 1 },
    Ajuste::ReducirRuido { radio: 6.0, fuerza: 50.0 },
];

pub const CURVAS: Ajuste = Ajuste::Curvas(Curvas::NUEVAS);
pub const NIVELES: Ajuste = Ajuste::Niveles(Niveles::NUEVOS);

const OTROS: [Ajuste; 6] = [
    CURVAS,
    NIVELES,
    Ajuste::Enfocar { radio: 3.0, cantidad: 80.0 },
    Ajuste::Pixelar { lado: 10 },
    Ajuste::BrilloContraste { brillo: 0.0, contraste: 0.0 },
    Ajuste::TonoSaturacion { tono: 0.0, saturacion: 0.0, luz: 0.0 },
];

/// Valores con los que se abre el ajuste del mismo tipo que `a`.
fn inicial(a: &Ajuste) -> Option<Ajuste> {
    let igual = |b: &Ajuste| std::mem::discriminant(a) == std::mem::discriminant(b);
    DESENFOQUES.into_iter().chain(RUIDOS).chain(OTROS).find(igual)
}

pub fn controles(ui: &mut Ui, a: &mut Ajuste) {
    match a {
        Ajuste::Desenfoque { radio, borde } => {
            fila_px(ui, "Radio", radio, 0.0..=200.0);
            bordes(ui, borde);
        }
        Ajuste::Movimiento { angulo, distancia, centrado, calidad, borde } => {
            dial(ui, "Ángulo", angulo);
            fila_px(ui, "Distancia", distancia, 1.0..=200.0);
            ui.checkbox(centrado, "Centrado").on_hover_text("Hacia los dos lados en lugar de uno solo");
            fila_calidad(ui, calidad);
            bordes(ui, borde);
        }
        Ajuste::Radial { angulo, centro, centrado, calidad, borde } => {
            fila(ui, "Ángulo", angulo, 0.0..=180.0);
            punto(ui, centro);
            ui.checkbox(centrado, "Centrado").on_hover_text("Girar hacia los dos lados en lugar de uno solo");
            fila_calidad(ui, calidad);
            bordes(ui, borde);
        }
        Ajuste::Zoom { cantidad, centro, direccion, calidad, borde } => {
            fila(ui, "Cantidad", cantidad, 0.0..=100.0);
            punto(ui, centro);
            lista(ui, "Dirección", direccion, &DIRECCIONES);
            fila_calidad(ui, calidad);
            // Hacia fuera, con el centro dentro de la imagen, nunca se mira mas alla del borde.
            ui.add_enabled_ui(*direccion != Direccion::Fuera, |ui| bordes(ui, borde));
        }
        Ajuste::Lente { radio, brillo, lados, giro, calidad, borde } => {
            fila_px(ui, "Radio", radio, 1.0..=100.0);
            fila(ui, "Realce de luces", brillo, 0.0..=100.0);
            lista(ui, "Forma", lados, &FORMAS);
            ui.add_enabled_ui(*lados >= 3, |ui| dial(ui, "Rotación", giro));
            fila_calidad(ui, calidad);
            bordes(ui, borde);
        }
        Ajuste::Superficie { radio, umbral } => {
            fila_px(ui, "Radio", radio, 1.0..=100.0);
            fila(ui, "Umbral", umbral, 1.0..=100.0);
        }
        Ajuste::Fragmentos { cantidad, distancia, giro } => {
            fila(ui, "Fragmentos", cantidad, 2.0..=50.0);
            fila_px(ui, "Distancia", distancia, 0.0..=100.0);
            dial(ui, "Rotación", giro);
        }
        Ajuste::Mediana { radio, percentil } => {
            fila_px(ui, "Radio", radio, 1.0..=100.0);
            fila(ui, "Percentil", percentil, 0.0..=100.0);
        }
        Ajuste::Ruido { intensidad, saturacion, cobertura, semilla } => {
            fila(ui, "Intensidad", intensidad, 0.0..=100.0);
            fila(ui, "Color del ruido", saturacion, 0.0..=100.0);
            fila(ui, "Cobertura", cobertura, 0.0..=100.0);
            if ui.button("Otro patrón").on_hover_text("Mismo ruido con otra distribución").clicked() {
                *semilla = semilla.wrapping_add(1);
            }
        }
        Ajuste::ReducirRuido { radio, fuerza } => {
            fila_px(ui, "Radio", radio, 1.0..=100.0);
            fila(ui, "Fuerza", fuerza, 0.0..=100.0);
        }
        Ajuste::Enfocar { radio, cantidad } => {
            fila_px(ui, "Radio", radio, 1.0..=50.0);
            fila(ui, "Cantidad", cantidad, 0.0..=300.0);
        }
        Ajuste::Pixelar { lado } => {
            let mut v = *lado as f32;
            fila_px(ui, "Tamaño", &mut v, 1.0..=200.0);
            *lado = v.round() as i32;
        }
        Ajuste::BrilloContraste { brillo, contraste } => {
            fila(ui, "Brillo", brillo, -100.0..=100.0);
            fila(ui, "Contraste", contraste, -100.0..=100.0);
        }
        Ajuste::TonoSaturacion { tono, saturacion, luz } => {
            fila(ui, "Tono", tono, -180.0..=180.0);
            fila(ui, "Saturación", saturacion, -100.0..=100.0);
            fila(ui, "Luz", luz, -100.0..=100.0);
        }
        _ => {}
    }
}

/// Boton para volver a los valores iniciales.
pub fn restablecer(ui: &mut Ui, a: &mut Ajuste) {
    let mut i = inicial(a);
    // Restablecer las curvas no cambia de mapa.
    if let (Ajuste::Curvas(a), Some(Ajuste::Curvas(i))) = (&*a, &mut i) {
        i.mapa = a.mapa;
    }
    if let Some(i) = i
        && ui.add_enabled(i != *a, egui::Button::new("Restablecer")).clicked()
    {
        *a = i;
    }
}

const NOMBRE: [f32; 2] = [104.0, 18.0];

fn etiqueta(ui: &mut Ui, t: &str) -> egui::Response {
    let disposicion = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(NOMBRE.into(), disposicion, |ui| {
        ui.set_min_width(NOMBRE[0]);
        ui.label(t)
    })
    .inner
}

fn fila(ui: &mut Ui, t: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        let l = etiqueta(ui, t);
        ui.spacing_mut().slider_width = 150.0;
        ui.add(Slider::new(v, r).fixed_decimals(0)).labelled_by(l.id);
    });
}

/// Como `fila`, pero en pixeles: el numero tambien cambia con las flechas y la rueda.
fn fila_px(ui: &mut Ui, t: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        let l = etiqueta(ui, t);
        ui.spacing_mut().slider_width = 150.0;
        ui.add(Slider::new(v, r.clone()).fixed_decimals(0).show_value(false)).labelled_by(l.id);
        crate::numero::px(ui, v, r).accessible_name(format!("{t}, valor"));
    });
}

fn lista<T: PartialEq + Copy>(ui: &mut Ui, t: &str, v: &mut T, opciones: &[(T, &str)]) {
    ui.horizontal(|ui| {
        let l = etiqueta(ui, t);
        let actual = opciones.iter().find(|o| o.0 == *v).map_or("", |o| o.1);
        let caja = egui::ComboBox::from_id_salt(t).selected_text(actual).width(150.0);
        caja.show_ui(ui, |ui| {
            for &(valor, nombre) in opciones {
                ui.selectable_value(v, valor, nombre);
            }
        })
        .response
        .labelled_by(l.id);
    });
}

fn bordes(ui: &mut Ui, v: &mut Borde) {
    lista(ui, "Bordes", v, &BORDES);
}

fn fila_calidad(ui: &mut Ui, v: &mut u32) {
    ui.horizontal(|ui| {
        let l = etiqueta(ui, "Calidad");
        ui.spacing_mut().slider_width = 150.0;
        ui.add(Slider::new(v, 1..=10)).labelled_by(l.id).on_hover_text("Más alta es más suave; más baja, más rápida");
    });
}

/// Angulo en grados, eligiendo la direccion con el mouse.
fn dial(ui: &mut Ui, t: &str, v: &mut f32) {
    ui.horizontal(|ui| {
        let l = etiqueta(ui, t);
        let (r, resp) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{t}, dial")));
        let c = r.center();
        if let Some(q) = resp.interact_pointer_pos().filter(|q| q.distance(c) > 1.0) {
            *v = (c.y - q.y).atan2(q.x - c.x).to_degrees().round();
            if ui.input(|i| i.modifiers.shift) {
                *v = (*v / 15.0).round() * 15.0;
            }
        }
        let visual = ui.style().interact(&resp);
        let d = vec2(v.to_radians().cos(), -v.to_radians().sin()) * 23.0;
        ui.painter().circle(c, 24.0, ui.visuals().extreme_bg_color, visual.bg_stroke);
        ui.painter().line_segment([c, c + d], Stroke::new(2.0, visual.fg_stroke.color));
        ui.painter().circle_filled(c, 2.5, visual.fg_stroke.color);
        ui.add(egui::DragValue::new(v).range(-180.0..=180.0).fixed_decimals(0).suffix("°")).labelled_by(l.id);
    });
}

/// Centro del efecto: se arrastra el punto dentro del recuadro. 0, 0 es el medio de la imagen.
fn punto(ui: &mut Ui, p: &mut [f32; 2]) {
    ui.horizontal(|ui| {
        etiqueta(ui, "Centro");
        let (r, resp) = ui.allocate_exact_size(vec2(96.0, 72.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Centro, recuadro"));
        if let Some(q) = resp.interact_pointer_pos() {
            let d = (q - r.center()) / (r.size() / 2.0) * 100.0;
            *p = [d.x.clamp(-100.0, 100.0).round(), d.y.clamp(-100.0, 100.0).round()];
        }
        if resp.double_clicked() {
            *p = MEDIO;
        }
        let v = ui.style().interact(&resp);
        ui.painter().rect(r, 2.0, ui.visuals().extreme_bg_color, v.bg_stroke, StrokeKind::Inside);
        let guia = Stroke::new(1.0, v.fg_stroke.color.gamma_multiply(0.25));
        ui.painter().hline(r.x_range(), r.center().y, guia);
        ui.painter().vline(r.center().x, r.y_range(), guia);
        let q = r.center() + vec2(p[0], p[1]) / 100.0 * r.size() / 2.0;
        let q = Rect::from_center_size(r.center(), r.size() - vec2(8.0, 8.0)).clamp(q);
        ui.painter().circle(pos2(q.x, q.y), 4.0, v.fg_stroke.color, Stroke::new(1.0, Color32::BLACK));
        ui.vertical(|ui| {
            for (v, n) in p.iter_mut().zip(["X", "Y"]) {
                let caja = egui::DragValue::new(v).range(-100.0..=100.0).fixed_decimals(0).prefix(format!("{n} "));
                ui.add(caja).accessible_name(format!("Centro {n}"));
            }
        });
    });
}
