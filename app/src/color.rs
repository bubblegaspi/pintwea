//! Selector de color compacto: cuadro de saturacion y brillo, barra de tono, barra de alfa y paleta.
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use nucleo::Px;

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

pub const PALETA: [[u8; 3]; 24] = [
    [0, 0, 0],
    [64, 64, 64],
    [128, 128, 128],
    [192, 192, 192],
    [255, 255, 255],
    [120, 66, 33],
    [214, 40, 40],
    [247, 104, 21],
    [252, 191, 73],
    [255, 235, 59],
    [167, 201, 87],
    [56, 142, 60],
    [0, 121, 107],
    [38, 198, 218],
    [33, 150, 243],
    [21, 71, 180],
    [63, 55, 201],
    [114, 9, 183],
    [181, 23, 158],
    [240, 98, 146],
    [255, 205, 178],
    [229, 152, 155],
    [181, 131, 141],
    [109, 104, 117],
];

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

fn arrastre(ui: &mut egui::Ui, alto: f32, nombre: &str) -> (Rect, Option<Pos2>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, nombre));
    let p = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked());
    (r, p.map(|p| pos2(((p.x - r.min.x) / r.width()).clamp(0.0, 1.0), ((p.y - r.min.y) / r.height()).clamp(0.0, 1.0))))
}

fn marca(p: &egui::Painter, r: Rect, u: f32) {
    let x = r.left() + u * r.width();
    let m = Rect::from_center_size(pos2(x, r.center().y), vec2(5.0, r.height() + 4.0));
    p.rect(m, 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_black_alpha(160)), egui::StrokeKind::Outside);
}

pub fn selector(ui: &mut egui::Ui, t: &mut Tono, cuadros: egui::TextureId) {
    let c = t;
    let (r, q) = arrastre(ui, 130.0, "Saturación y brillo");
    if let Some(q) = q {
        (c.s, c.v) = (q.x, 1.0 - q.y);
    }
    let p = ui.painter().clone();
    malla(&p, r, 16, 16, |u, v| Tono::c32(c.h, u, 1.0 - v, 1.0));
    let m = r.lerp_inside(vec2(c.s, 1.0 - c.v));
    p.circle_stroke(m, 5.0, Stroke::new(3.0, Color32::from_black_alpha(150)));
    p.circle_stroke(m, 5.0, Stroke::new(1.5, Color32::WHITE));

    let (r, q) = arrastre(ui, 14.0, "Tono");
    if let Some(q) = q {
        c.h = q.x.min(0.9999);
    }
    malla(&p, r, 36, 1, |u, _| Tono::c32(u, 1.0, 1.0, 1.0));
    marca(&p, r, c.h);

    let (r, q) = arrastre(ui, 14.0, "Transparencia");
    if let Some(q) = q {
        c.a = q.x;
    }
    let mut fondo = Mesh::with_texture(cuadros);
    fondo.add_rect_with_uv(r, Rect::from_min_size(Pos2::ZERO, r.size() / 14.0), Color32::WHITE);
    p.add(Shape::mesh(fondo));
    malla(&p, r, 16, 1, |u, _| Tono::c32(c.h, c.s, c.v, u));
    marca(&p, r, c.a);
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
        p.rect(q, 0.0, c32(c), Stroke::new(1.5, Color32::from_gray(230)), egui::StrokeKind::Inside);
    }
    resp.clicked()
}

/// Devuelve el color elegido y si va al secundario (clic derecho).
pub fn paleta(ui: &mut egui::Ui) -> Option<(Px, bool)> {
    const COL: usize = 12;
    let lado = ui.available_width() / COL as f32;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), lado * 2.0), Sense::click());
    let celda = |i: usize| {
        Rect::from_min_size(r.min + vec2((i % COL) as f32, (i / COL) as f32) * lado, vec2(lado, lado)).shrink(1.0)
    };
    for (i, c) in PALETA.iter().enumerate() {
        ui.painter().rect_filled(celda(i), 2.0, Color32::from_rgb(c[0], c[1], c[2]));
    }
    let i =
        (0..PALETA.len()).find(|&i| resp.interact_pointer_pos().is_some_and(|p| celda(i).expand(1.0).contains(p)))?;
    let [r, g, b] = PALETA[i];
    (resp.clicked() || resp.secondary_clicked()).then_some(([r, g, b, 255], resp.secondary_clicked()))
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
