//! Panel de color: rueda o cuadro, barras RGB, HSV y alfa, codigo hexadecimal y paleta.
use crate::iconos;
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use nucleo::Px;
use std::f32::consts::TAU;

/// Se guarda en HSV (todo de 0 a 1) para no perder el tono al pasar por gris o negro.
#[derive(Clone, Copy, PartialEq)]
pub struct Tono {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub a: f32,
}

impl Tono {
    pub fn de(p: Px) -> Self {
        let [r, g, b, a] = p.map(|v| v as f32 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        Self { h: h / 6.0, s: if max == 0.0 { 0.0 } else { d / max }, v: max, a }
    }

    pub fn px(self) -> Px {
        let h = self.h.rem_euclid(1.0) * 6.0;
        let f = h.fract();
        let (v, p) = (self.v, self.v * (1.0 - self.s));
        let (q, t) = (self.v * (1.0 - self.s * f), self.v * (1.0 - self.s * (1.0 - f)));
        let [r, g, b] = match h as i32 {
            0 => [v, t, p],
            1 => [q, v, p],
            2 => [p, v, t],
            3 => [p, q, v],
            4 => [t, p, v],
            _ => [v, p, q],
        };
        [r, g, b, self.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
    }

    /// Cambia el color; si es gris conserva el tono que habia.
    pub fn poner(&mut self, p: Px) {
        let mut n = Self::de(p);
        if n.s == 0.0 {
            n.h = self.h;
        }
        *self = n;
    }

    fn c32(h: f32, s: f32, v: f32, a: f32) -> Color32 {
        c32(Tono { h, s, v, a }.px())
    }
}

/// La paleta clasica de Paint.NET: puros, oscuros, claros y apagados.
#[rustfmt::skip]
const PALETA: [u32; 64] = [
    0x000000, 0x404040, 0xFF0000, 0xFF6A00, 0xFFD800, 0xB6FF00, 0x4CFF00, 0x00FF21, 0x00FF90, 0x00FFFF, 0x0094FF, 0x0026FF, 0x4800FF, 0xB200FF, 0xFF00DC, 0xFF006E,
    0xFFFFFF, 0x808080, 0x7F0000, 0x7F3300, 0x7F6A00, 0x5B7F00, 0x267F00, 0x007F0E, 0x007F46, 0x007F7F, 0x004A7F, 0x00137F, 0x21007F, 0x57007F, 0x7F006E, 0x7F0037,
    0xA0A0A0, 0x303030, 0xFF7F7F, 0xFFB27F, 0xFFE97F, 0xDAFF7F, 0xA5FF7F, 0x7FFF8E, 0x7FFFC5, 0x7FFFFF, 0x7FC9FF, 0x7F92FF, 0xA17FFF, 0xD67FFF, 0xFF7FED, 0xFF7FB6,
    0xC0C0C0, 0x606060, 0x7F3F3F, 0x7F593F, 0x7F743F, 0x6D7F3F, 0x527F3F, 0x3F7F47, 0x3F7F62, 0x3F7F7F, 0x3F647F, 0x3F497F, 0x503F7F, 0x6B3F7F, 0x7F3F76, 0x7F3F5B,
];

/// Espacio alrededor de la rueda y el cuadro para la marca.
const MARGEN: f32 = 7.0;

fn c32(p: Px) -> Color32 {
    Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])
}

fn malla(p: &egui::Painter, r: Rect, nx: usize, ny: usize, f: impl Fn(f32, f32) -> Color32) {
    let mut m = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.colored_vertex(r.lerp_inside(vec2(u, v)), f(u, v));
        }
    }
    let w = nx as u32 + 1;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = j * w + i;
            m.add_triangle(a, a + 1, a + w);
            m.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    p.add(Shape::mesh(m));
}

fn arrastre(ui: &mut egui::Ui, tam: Vec2, nombre: &str) -> (Rect, Option<Pos2>) {
    let (r, resp) = ui.allocate_exact_size(tam, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, nombre));
    (r, resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked()))
}

fn fondo_cuadros(p: &egui::Painter, r: Rect, cuadros: egui::TextureId) {
    let mut m = Mesh::with_texture(cuadros);
    m.add_rect_with_uv(r, Rect::from_min_size(Pos2::ZERO, r.size() / 14.0), Color32::WHITE);
    p.add(Shape::mesh(m));
}

fn punto(p: &egui::Painter, m: Pos2) {
    p.circle_stroke(m, 5.0, Stroke::new(3.0, Color32::from_black_alpha(150)));
    p.circle_stroke(m, 5.0, Stroke::new(1.5, Color32::WHITE));
}

/// La malla no tiene antialiasing propio: un anillo de `pluma` de ancho se desvanece en el borde.
fn disco(c: Pos2, radio: f32, pluma: f32) -> Mesh {
    // Multiplo de 6, para que caiga un vertice en cada color puro.
    const N: u32 = 180;
    const ANILLOS: u32 = 6;
    let mut m = Mesh::default();
    for j in 0..=ANILLOS + 1 {
        for i in 0..=N {
            let (h, s) = (i as f32 / N as f32, (j as f32 / ANILLOS as f32).min(1.0));
            let (largo, color) = if j > ANILLOS {
                (radio + pluma / 2.0, Color32::TRANSPARENT)
            } else {
                ((radio - pluma / 2.0) * s, Tono::c32(h, s, 1.0, 1.0))
            };
            m.colored_vertex(c + vec2((h * TAU).cos(), -(h * TAU).sin()) * largo, color);
        }
    }
    for j in 0..=ANILLOS {
        for i in 0..N {
            let a = j * (N + 1) + i;
            m.add_triangle(a, a + 1, a + N + 1);
            m.add_triangle(a + 1, a + N + 2, a + N + 1);
        }
    }
    m
}

/// El angulo es el tono y la distancia al centro la saturacion.
fn rueda(ui: &mut egui::Ui, lado: f32, t: &mut Tono) {
    let (r, q) = arrastre(ui, vec2(lado, lado), "Rueda de color");
    // El margen es para que la marca entre entera en el borde.
    let (c, radio) = (r.center(), lado / 2.0 - MARGEN);
    if let Some(q) = q {
        let d = q - c;
        if t.v == 0.0 {
            // En negro cualquier tono se ve igual: se sube el brillo para que elegir sirva de algo.
            t.v = 1.0;
        }
        t.s = (d.length() / radio).min(1.0);
        if d.length() > 0.5 {
            t.h = (-d.y).atan2(d.x).rem_euclid(TAU) / TAU;
        }
    }
    let p = ui.painter();
    p.add(Shape::mesh(disco(c, radio, 1.25 / p.pixels_per_point())));
    punto(p, c + vec2((t.h * TAU).cos(), -(t.h * TAU).sin()) * radio * t.s);
}

/// Saturacion en horizontal y brillo en vertical.
fn cuadro(ui: &mut egui::Ui, lado: f32, t: &mut Tono) {
    let (r, q) = arrastre(ui, vec2(lado, lado), "Cuadro de color");
    let r = r.shrink(MARGEN);
    if let Some(q) = q {
        t.s = ((q.x - r.left()) / r.width()).clamp(0.0, 1.0);
        t.v = 1.0 - ((q.y - r.top()) / r.height()).clamp(0.0, 1.0);
    }
    malla(ui.painter(), r, 16, 16, |u, v| Tono::c32(t.h, u, 1.0 - v, 1.0));
    punto(ui.painter(), r.lerp_inside(vec2(t.s, 1.0 - t.v)));
}

/// Titulo pequeno seguido de una linea.
fn grupo(ui: &mut egui::Ui, nombre: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(nombre).size(11.0).weak());
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
    });
}

/// Fila con letra, barra de color y numero. `valor` va de 0 a 1; `escala` es el maximo que se muestra.
fn barra(
    ui: &mut egui::Ui,
    (letra, nombre): (&str, &str),
    valor: f32,
    escala: f32,
    cuadros: Option<egui::TextureId>,
    f: impl Fn(f32) -> Color32,
) -> Option<f32> {
    let mut nuevo = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let ancho = ui.available_width();
        ui.add_sized([11.0, 16.0], egui::Label::new(letra));
        let (r, q) = arrastre(ui, vec2((ancho - 11.0 - 42.0 - 10.0).max(20.0), 14.0), nombre);
        if let Some(q) = q {
            nuevo = Some(((q.x - r.left()) / r.width()).clamp(0.0, 1.0));
        }
        if let Some(c) = cuadros {
            fondo_cuadros(ui.painter(), r, c);
        }
        malla(ui.painter(), r, 24, 1, |u, _| f(u));
        let x = r.left() + nuevo.unwrap_or(valor) * r.width();
        let m = Rect::from_center_size(pos2(x.clamp(r.left() + 2.0, r.right() - 2.0), r.center().y), vec2(4.0, 17.0));
        ui.painter().rect(
            m,
            1.5,
            Color32::WHITE,
            Stroke::new(1.0, Color32::from_black_alpha(190)),
            StrokeKind::Outside,
        );
        let mut n = (nuevo.unwrap_or(valor) * escala).round();
        let caja = egui::DragValue::new(&mut n).range(0.0..=escala).fixed_decimals(0);
        ui.spacing_mut().button_padding = vec2(2.0, 0.0);
        if ui.add_sized([42.0, 16.0], caja).accessible_name(format!("{nombre}, valor")).changed() {
            nuevo = Some(n / escala);
        }
    });
    nuevo
}

fn barras(ui: &mut egui::Ui, t: &mut Tono, cuales: Barras, cuadros: egui::TextureId) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.spacing_mut().interact_size.y = 16.0;
    let p = t.px();
    if cuales != Barras::Hsv {
        grupo(ui, "RGB");
        for (i, n) in [("R", "Rojo"), ("G", "Verde"), ("B", "Azul")].into_iter().enumerate() {
            let con = |u: f32| {
                let mut q = p;
                q[i] = (u * 255.0).round() as u8;
                q
            };
            let f = |u| {
                let q = con(u);
                Color32::from_rgb(q[0], q[1], q[2])
            };
            if let Some(v) = barra(ui, n, p[i] as f32 / 255.0, 255.0, None, f) {
                t.poner(con(v));
            }
        }
    }
    let c = *t;
    if cuales != Barras::Rgb {
        grupo(ui, "HSV");
        if let Some(v) = barra(ui, ("H", "Tono"), c.h, 360.0, None, |u| Tono::c32(u, 1.0, 1.0, 1.0)) {
            t.h = v;
        }
        if let Some(v) = barra(ui, ("S", "Saturación"), c.s, 100.0, None, |u| Tono::c32(c.h, u, c.v, 1.0)) {
            t.s = v;
        }
        if let Some(v) = barra(ui, ("V", "Brillo del color"), c.v, 100.0, None, |u| Tono::c32(c.h, c.s, u, 1.0)) {
            t.v = v;
        }
    }
    grupo(ui, "Opacidad");
    if let Some(v) = barra(ui, ("A", "Opacidad del color"), c.a, 255.0, Some(cuadros), |u| Tono::c32(c.h, c.s, c.v, u))
    {
        t.a = v;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Barras {
    /// Salen con el boton «Mas», y siempre las dos.
    #[default]
    Boton,
    Rgb,
    Hsv,
    Ambas,
}

impl Barras {
    pub const TODAS: [Barras; 4] = [Barras::Boton, Barras::Rgb, Barras::Hsv, Barras::Ambas];

    pub fn nombre(self) -> &'static str {
        match self {
            Barras::Boton => "Con el botón «Más»",
            Barras::Rgb => "Siempre RGB",
            Barras::Hsv => "Siempre HSV",
            Barras::Ambas => "Siempre RGB y HSV",
        }
    }

    pub fn clave(self) -> &'static str {
        match self {
            Barras::Boton => "boton",
            Barras::Rgb => "rgb",
            Barras::Hsv => "hsv",
            Barras::Ambas => "ambas",
        }
    }
}

/// Lo que se muestra en el panel, segun las preferencias.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Partes {
    pub barras: Barras,
    pub paleta: bool,
    pub recientes: bool,
}

impl Default for Partes {
    fn default() -> Self {
        Self { barras: Barras::Boton, paleta: true, recientes: true }
    }
}

impl Partes {
    /// Lo que ocupa cada grupo de tres barras con su titulo.
    const GRUPO: f32 = 76.0;

    fn grupos(self) -> f32 {
        if matches!(self.barras, Barras::Rgb | Barras::Hsv) { 1.0 } else { 2.0 }
    }

    /// Alto de lo que va debajo de la rueda.
    fn debajo(self, ampliado: bool, celda: f32) -> f32 {
        let muestras = if self.paleta { 4.0 * celda } else { 0.0 } + if self.recientes { celda + 20.0 } else { 0.0 };
        28.0 + muestras + if ampliado { 70.0 + Self::GRUPO * self.grupos() } else { 0.0 }
    }

    /// Alto con el que empieza el panel, si cabe.
    pub fn alto(self, ampliado: bool) -> f32 {
        // Con todo a la vista y la columna de siempre.
        let falta = Self::default().debajo(ampliado, 18.0) - self.debajo(ampliado, 18.0);
        if ampliado { 560.0 - falta } else { 360.0 - falta }
    }
}

#[derive(Default)]
pub struct EstadoColor {
    /// Se esta editando el secundario.
    pub secundario: bool,
    cuadro: bool,
    /// Muestra tambien las barras y el codigo.
    pub mas: bool,
    hex: String,
    recientes: Vec<Px>,
}

impl EstadoColor {
    /// Se ven las barras y el codigo.
    pub fn ampliado(&self, v: Partes) -> bool {
        self.mas || v.barras != Barras::Boton
    }

    pub fn usar(&mut self, c: Px) {
        self.recientes.retain(|r| *r != c);
        self.recientes.insert(0, c);
        self.recientes.truncate(16);
    }
}

/// Ancho de la columna de las muestras, a la izquierda de la rueda.
const COLUMNA: f32 = 64.0;

fn boton_icono(
    ui: &mut egui::Ui,
    r: Rect,
    nombre: &str,
    ayuda: &str,
    dibujo: fn(&egui::Painter, Rect, Color32),
) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(nombre), Sense::click()).on_hover_text(ayuda);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nombre));
    let estilo = crate::suave::visuales(ui, &resp, false, false);
    ui.painter().rect_filled(r, 3.0, estilo.weak_bg_fill);
    dibujo(ui.painter(), r.shrink(2.0), estilo.fg_stroke.color);
    resp.clicked()
}

/// Los dos colores superpuestos, con los botones de intercambiar y de volver a blanco y negro.
fn par(ui: &mut egui::Ui, a: &mut Tono, b: &mut Tono, e: &mut EstadoColor, cuadros: egui::TextureId) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(COLUMNA), Sense::hover());
    let lado = Vec2::splat(38.0);
    // El secundario va primero para que el primario quede encima, tambien al hacer clic.
    for (sec, nombre, ayuda, esquina, c) in [
        (true, "Color secundario", "Editar el color secundario", r.max - lado - Vec2::splat(2.0), b.px()),
        (false, "Color primario", "Editar el color primario", r.min + Vec2::splat(2.0), a.px()),
    ] {
        let q = Rect::from_min_size(esquina, lado);
        let resp = ui.interact(q, ui.scope_id().with(nombre), Sense::click()).on_hover_text(ayuda);
        if resp.clicked() {
            e.secundario = sec;
        }
        let elegido = e.secundario == sec;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, elegido, nombre));
        let p = ui.painter();
        fondo_cuadros(p, q, cuadros);
        p.rect(q, 0.0, c32(c), Stroke::new(1.0, ui.visuals().text_color()), StrokeKind::Inside);
        if elegido {
            p.rect_stroke(q, 1.0, Stroke::new(2.0, ui.visuals().selection.bg_fill), StrokeKind::Outside);
        }
    }
    let esquina = Vec2::splat(22.0);
    let arriba = Rect::from_min_size(pos2(r.right() - esquina.x, r.top()), esquina);
    if boton_icono(ui, arriba, "Intercambiar colores", "Intercambiar primario y secundario (X)", iconos::intercambiar) {
        std::mem::swap(a, b);
    }
    let abajo = Rect::from_min_size(pos2(r.left(), r.bottom() - esquina.y), esquina);
    if boton_icono(ui, abajo, "Volver a blanco y negro", "Volver a blanco y negro", iconos::negro_blanco) {
        a.poner([0, 0, 0, 255]);
        b.poner([255; 4]);
    }
}

/// Codigo hexadecimal y eleccion entre rueda y cuadro.
fn codigo(ui: &mut egui::Ui, t: &mut Tono, e: &mut EstadoColor) {
    ui.spacing_mut().interact_size.y = 20.0;
    ui.horizontal(|ui| {
        let l = ui.label("#");
        let id = ui.make_persistent_id("hex");
        if !ui.memory(|m| m.has_focus(id)) {
            e.hex = a_hex(t.px());
        }
        let campo = egui::TextEdit::singleline(&mut e.hex).id(id).desired_width(86.0);
        if ui.add(campo).labelled_by(l.id).changed()
            && let Some(c) = leer_hex(&e.hex)
        {
            t.poner(c);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.selectable_value(&mut e.cuadro, true, "Cuadro");
            ui.selectable_value(&mut e.cuadro, false, "Rueda");
        });
    });
}

pub fn panel(ui: &mut egui::Ui, a: &mut Tono, b: &mut Tono, e: &mut EstadoColor, v: Partes, cuadros: egui::TextureId) {
    let ancho = ui.available_width();
    // La rueda se achica si hace falta para que la paleta y los recientes entren sin desplazarse.
    let debajo = v.debajo(e.ampliado(v), celda_de(ancho));
    let lado = (ancho - COLUMNA - 6.0).min(ui.clip_rect().height() - debajo).clamp(110.0, 240.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(COLUMNA);
            par(ui, a, b, e, cuadros);
            let cual = if e.secundario { "Secundario" } else { "Primario" };
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(cual).size(11.0).weak()));
            if v.barras != Barras::Boton {
                return;
            }
            ui.add_space(4.0);
            let (texto, ayuda) = if e.mas {
                ("Menos", "Ocultar las barras de color")
            } else {
                ("Más", "Mostrar RGB, HSV, opacidad y código")
            };
            if ui.add_sized([COLUMNA, 22.0], egui::Button::new(texto)).on_hover_text(ayuda).clicked() {
                e.mas = !e.mas;
            }
        });
        ui.add_space((ui.available_width() - lado).max(0.0) / 2.0);
        let t = if e.secundario { &mut *b } else { &mut *a };
        if e.cuadro { cuadro(ui, lado, t) } else { rueda(ui, lado, t) }
    });
    if e.ampliado(v) {
        let t = if e.secundario { &mut *b } else { &mut *a };
        ui.scope(|ui| {
            // Para que la barra de desplazamiento no tape los numeros.
            ui.set_max_width(ui.available_width() - 8.0);
            codigo(ui, t, e);
            barras(ui, t, v.barras, cuadros);
        });
        ui.add_space(4.0);
    }
    ui.add_space(3.0);
    let mut elegido = None;
    if v.paleta {
        let colores: Vec<Px> = PALETA.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect();
        elegido = muestrario(ui, "Paleta", &colores, cuadros);
    }
    if v.recientes && !e.recientes.is_empty() {
        grupo(ui, "Usados hace poco");
        elegido = elegido.or(muestrario(ui, "Recientes", &e.recientes, cuadros));
    }
    if let Some((c, otro)) = elegido {
        // El clic derecho va al color que no se esta editando.
        if otro != e.secundario { b.poner(c) } else { a.poner(c) }
    }
}

/// Muestra de los dos colores. Clic en el de atras para intercambiarlos.
pub fn muestras(ui: &mut egui::Ui, a: Px, b: Px, cuadros: egui::TextureId) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 40.0), Sense::click());
    let resp = resp.on_hover_text("Primario delante, secundario detrás. Clic para intercambiarlos (X)");
    let p = ui.painter();
    for (o, c) in [(vec2(16.0, 12.0), b), (vec2(0.0, 0.0), a)] {
        let q = Rect::from_min_size(r.min + o, vec2(28.0, 26.0));
        let mut m = Mesh::with_texture(cuadros);
        m.add_rect_with_uv(q, Rect::from_min_size(Pos2::ZERO, q.size() / 14.0), Color32::WHITE);
        p.add(Shape::mesh(m));
        p.rect(q, 0.0, c32(c), Stroke::new(1.5, ui.visuals().text_color()), egui::StrokeKind::Inside);
    }
    resp.clicked()
}

fn celda_de(ancho: f32) -> f32 {
    (ancho / 16.0).min(30.0)
}

/// Cuadricula de colores. Devuelve el elegido y si fue con el boton derecho.
fn muestrario(ui: &mut egui::Ui, nombre: &str, colores: &[Px], cuadros: egui::TextureId) -> Option<(Px, bool)> {
    const COL: usize = 16;
    let lado = celda_de(ui.available_width());
    let tam = vec2(lado * COL as f32, lado * colores.len().div_ceil(COL) as f32);
    let (r, resp) = ui.allocate_exact_size(tam, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nombre));
    let celda = |i: usize| {
        // Bordes en puntos enteros para que las separaciones salgan parejas.
        let (x, y) = ((i % COL) as f32, (i / COL) as f32);
        let en = |x: f32, y: f32| r.min + (vec2(x, y) * lado).round();
        Rect::from_min_max(en(x, y), en(x + 1.0, y + 1.0) - Vec2::splat(1.0))
    };
    let raton = resp.hover_pos();
    let mut sobre = None;
    for (i, c) in colores.iter().enumerate() {
        if c[3] < 255 {
            fondo_cuadros(ui.painter(), celda(i), cuadros);
        }
        ui.painter().rect_filled(celda(i), 0.0, c32(*c));
        if raton.is_some_and(|p| celda(i).expand(1.0).contains(p)) {
            sobre = Some(*c);
            ui.painter().rect_stroke(celda(i), 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        }
    }
    let c = sobre?;
    let resp = resp.on_hover_text_at_pointer(format!("#{}\nClic: color en edición. Clic derecho: el otro.", a_hex(c)));
    (resp.clicked() || resp.secondary_clicked()).then_some((c, resp.secondary_clicked()))
}

pub fn leer_hex(s: &str) -> Option<Px> {
    let s = s.trim().trim_start_matches('#');
    if !s.is_ascii() {
        return None;
    }
    let n = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some([n(0)?, n(2)?, n(4)?, 255]),
        8 => Some([n(0)?, n(2)?, n(4)?, n(6)?]),
        _ => None,
    }
}

pub fn a_hex(p: Px) -> String {
    let mut s = format!("{:02X}{:02X}{:02X}", p[0], p[1], p[2]);
    if p[3] != 255 {
        s += &format!("{:02X}", p[3]);
    }
    s
}
