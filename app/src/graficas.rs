//! Controles de curvas y niveles: graficas, tiradores e histogramas.
use crate::app::ACENTO;
use eframe::egui::{
    self, Color32, CursorIcon, EventFilter, Key, Layout, Mesh, Modifiers, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use nucleo::filtros::Ajuste;
use nucleo::tonos::{self, Cuentas, Curva, Curvas, GAMMA_MAX, GAMMA_MIN, Histograma, Mapa, Niveles};
use nucleo::{Capa, Mascara};
use std::sync::{Arc, OnceLock};

/// Las graficas van sobre oscuro en todos los temas: los colores de los canales no se leen sobre claro.
const FONDO: Color32 = Color32::from_gray(30);
const CLARO: Color32 = Color32::from_gray(230);
const RELLENO: Color32 = Color32::from_gray(95);
const COLORES: [Color32; 3] =
    [Color32::from_rgb(240, 90, 90), Color32::from_rgb(90, 205, 110), Color32::from_rgb(95, 150, 255)];
const CANALES: [&str; 3] = ["Rojo", "Verde", "Azul"];
/// A que distancia en pantalla se agarra un punto, y a cual fuera de la grafica se quita.
const AGARRE: f32 = 10.0;
const FUERA: f32 = 30.0;

/// Lo que recuerda el dialogo mientras esta abierto.
#[derive(Default)]
pub struct Estado {
    /// Se calcula en otro hilo al abrir.
    histograma: Arc<OnceLock<Histograma>>,
    /// Canales cuya curva no se esta editando.
    apagados: [bool; 3],
    /// Canal de niveles que se ve: 0 los tres juntos.
    canal: usize,
    /// Entrada del punto elegido.
    elegido: Option<u8>,
    arrastre: Option<Arrastre>,
    /// Tirador de niveles que se arrastra: negro, gamma, blanco; salida negro y blanco.
    tirador: Option<usize>,
}

struct Arrastre {
    /// Cada curva que se edita, sin el punto que se mueve.
    resto: Vec<(usize, Curva)>,
    /// Entre que entradas puede ir.
    limites: (u8, u8),
    extremo: bool,
    /// Del puntero al punto, para que no salte al agarrarlo.
    desfase: egui::Vec2,
}

impl Estado {
    /// Estado nuevo para el dialogo de `ajuste`; el histograma solo hace falta en estos dos.
    pub fn abrir(ctx: &egui::Context, ajuste: &Ajuste, base: &Capa, sel: Option<Arc<Mascara>>) -> Self {
        let e = Estado::default();
        if matches!(ajuste, Ajuste::Curvas(_) | Ajuste::Niveles(_)) {
            let (h, base, ctx) = (e.histograma.clone(), base.clone(), ctx.clone());
            std::thread::spawn(move || {
                _ = h.set(tonos::histograma(&base, sel.as_deref()));
                ctx.request_repaint();
            });
        }
        e
    }

    #[cfg(test)]
    pub fn listo(&self) -> bool {
        self.histograma.get().is_some()
    }

    /// Dibuja los controles si `a` es de curvas o niveles; si no, devuelve `false`.
    pub fn controles(&mut self, ui: &mut Ui, a: &mut Ajuste) -> bool {
        match a {
            Ajuste::Curvas(c) => self.curvas(ui, c),
            Ajuste::Niveles(n) => self.niveles(ui, n),
            _ => return false,
        }
        true
    }

    fn curvas(&mut self, ui: &mut Ui, c: &mut Curvas) {
        let mapa = c.mapa;
        ui.horizontal(|ui| {
            ui.label("Mapa");
            ui.selectable_value(&mut c.mapa, Mapa::Luminosidad, "Luminosidad")
                .on_hover_text("Cambia el brillo sin cambiar el tono de los colores");
            ui.selectable_value(&mut c.mapa, Mapa::Rgb, "RGB").on_hover_text("Una curva para cada color");
        });
        if c.mapa != mapa {
            (self.elegido, self.arrastre) = (None, None);
        }
        // La fila ocupa lo mismo en los dos mapas, para que la grafica no salte.
        ui.horizontal(|ui| {
            if c.mapa == Mapa::Rgb {
                for i in 0..3 {
                    let mut si = !self.apagados[i];
                    let texto = nombre_canal(ui, i);
                    if ui.checkbox(&mut si, texto).on_hover_text("Editar esta curva").changed() {
                        self.apagados[i] = !si;
                        // Siempre queda alguna.
                        if self.apagados == [true; 3] {
                            self.apagados[i] = false;
                        }
                        self.elegido = None;
                    }
                }
            } else {
                ui.set_min_height(ui.spacing().interact_size.y);
                ui.label(RichText::new("Clic: agregar · Clic derecho: quitar").weak());
            }
        });
        // 0 es la curva de luminosidad; 1 a 3, las de color.
        let activas: Vec<usize> = match c.mapa {
            Mapa::Luminosidad => vec![0],
            Mapa::Rgb => (0..3).filter(|&i| !self.apagados[i]).map(|i| i + 1).collect(),
        };
        let lado = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(lado, lado), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Gráfica de curvas"));
        let g = r.shrink(6.0);
        let a_pantalla = |x: f32, y: f32| pos2(g.left() + x / 255.0 * g.width(), g.bottom() - y / 255.0 * g.height());
        let a_valor = |p: Pos2| {
            let v = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
            [v((p.x - g.left()) / g.width()), v((g.bottom() - p.y) / g.height())]
        };
        let puntero = resp.interact_pointer_pos().or(resp.hover_pos());
        // El punto mas cercano a `p` entre las curvas que se editan.
        let cercano = |c: &Curvas, p: Pos2| {
            let dx = |q: &[u8; 2]| (a_pantalla(q[0] as f32, 0.0).x - p.x).abs();
            let d = |q: &[u8; 2]| a_pantalla(q[0] as f32, q[1] as f32).distance(p);
            let puntos = activas.iter().flat_map(|&i| curva(c, i).puntos());
            puntos
                .filter(|q| d(q) <= AGARRE || dx(q) <= 3.0 * g.width() / 255.0)
                .min_by(|a, b| d(a).total_cmp(&d(b)))
                .copied()
        };

        let (pulsado, abajo) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        if pulsado
            && (resp.is_pointer_button_down_on() || resp.clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            resp.request_focus();
            self.arrastre = Some(agarrar(c, &activas, cercano(c, p), a_valor(p), p, &a_pantalla));
        }
        if let Some(a) = &self.arrastre
            && let Some(p) = ui.input(|i| i.pointer.latest_pos())
        {
            let [x, y] = a_valor(p + a.desfase);
            let quitar = !a.extremo && !g.expand(FUERA).contains(p);
            let x = x.clamp(a.limites.0, a.limites.1);
            for &(i, resto) in &a.resto {
                let k = curva_mut(c, i);
                *k = resto;
                if !quitar {
                    k.poner(x, y);
                }
            }
            self.elegido = (!quitar).then_some(x);
        }
        if !abajo {
            self.arrastre = None;
        }
        if resp.secondary_clicked()
            && let Some(q) = resp.interact_pointer_pos().and_then(|p| cercano(c, p))
        {
            activas.iter().for_each(|&i| curva_mut(c, i).quitar(q[0]));
            self.elegido = None;
        }
        if resp.has_focus() {
            self.teclas(ui, &resp, c, &activas);
        }
        if resp.hovered() || self.arrastre.is_some() {
            ui.set_cursor_icon(CursorIcon::Crosshair);
        }

        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 2.0, FONDO);
        if let Some(h) = self.histograma.get() {
            match c.mapa {
                Mapa::Luminosidad => histograma(&p, g, &h.luz, Color32::from_gray(58)),
                Mapa::Rgb => {
                    for &i in &activas {
                        let [r, v, a, _] = COLORES[i - 1].to_array();
                        histograma(&p, g, &h.canales[i - 1], Color32::from_rgba_unmultiplied(r, v, a, 50));
                    }
                }
            }
        }
        let guia = Stroke::new(1.0, Color32::from_white_alpha(18));
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            p.vline(g.left() + t * g.width(), g.y_range(), guia);
            p.hline(g.x_range(), g.top() + t * g.height(), guia);
        }
        p.line_segment([g.left_bottom(), g.right_top()], Stroke::new(1.0, Color32::from_white_alpha(55)));
        // Primero las que no se editan, apagadas; encima las demas con sus puntos.
        let todas: &[usize] = if c.mapa == Mapa::Rgb { &[1, 2, 3] } else { &[0] };
        for editada in [false, true] {
            for &i in todas.iter().filter(|i| activas.contains(i) == editada) {
                let color = if i == 0 { CLARO } else { COLORES[i - 1] };
                let color = if editada { color } else { color.gamma_multiply(0.4) };
                let m = curva(c, i).muestras();
                let linea = (0..256).map(|x| a_pantalla(x as f32, m[x])).collect();
                p.add(Shape::line(linea, Stroke::new(if editada { 2.0 } else { 1.0 }, color)));
                if editada {
                    for q in curva(c, i).puntos() {
                        let centro = a_pantalla(q[0] as f32, q[1] as f32);
                        let elegido = self.elegido == Some(q[0]);
                        let relleno = if elegido { color } else { Color32::from_gray(20) };
                        p.circle(centro, 4.5, relleno, Stroke::new(1.5, color));
                        if elegido {
                            p.circle_stroke(centro, 7.5, Stroke::new(1.0, Color32::WHITE));
                        }
                    }
                }
            }
        }
        if resp.has_focus() {
            p.rect_stroke(r, 2.0, Stroke::new(1.0, ACENTO), StrokeKind::Inside);
        }

        // Bajo el mouse, o si no el punto elegido.
        let elegido = || {
            let x = self.elegido?;
            let y = activas.iter().flat_map(|&i| curva(c, i).puntos()).find(|q| q[0] == x)?[1];
            Some([x, y])
        };
        let valores = match puntero.filter(|_| self.arrastre.is_none()) {
            Some(q) => Some(a_valor(q)),
            None => elegido(),
        };
        let texto = |n: Option<u8>| n.map_or("—".to_string(), |n| n.to_string());
        ui.horizontal(|ui| {
            ui.label(format!("Entrada: {}", texto(valores.map(|v| v[0]))));
            ui.add_space(12.0);
            ui.label(format!("Salida: {}", texto(valores.map(|v| v[1]))));
        });
    }

    /// Supr quita el punto elegido y las flechas lo mueven (con Mayus, de 10 en 10).
    fn teclas(&mut self, ui: &mut Ui, resp: &egui::Response, c: &mut Curvas, activas: &[usize]) {
        let filtro = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filtro));
        let Some(mut x) = self.elegido else { return };
        let pulsada = |ui: &mut Ui, k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if pulsada(ui, Key::Delete) || pulsada(ui, Key::Backspace) {
            activas.iter().for_each(|&i| curva_mut(c, i).quitar(x));
            self.elegido = None;
            return;
        }
        let paso = if ui.input(|i| i.modifiers.shift) { 10 } else { 1 };
        for (k, dx, dy) in
            [(Key::ArrowLeft, -1, 0), (Key::ArrowRight, 1, 0), (Key::ArrowUp, 0, 1), (Key::ArrowDown, 0, -1)]
        {
            for _ in 0..ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, k)) {
                let (mut desde, mut hasta) = (0u8, 255u8);
                let mut y = vec![];
                for &i in activas {
                    let v = curva(c, i).puntos();
                    let Some(j) = v.iter().position(|q| q[0] == x) else { continue };
                    desde = desde.max(if j == 0 { 0 } else { v[j - 1][0] + 1 });
                    hasta = hasta.min(if j + 1 == v.len() { 255 } else { v[j + 1][0] - 1 });
                    y.push((i, v[j][1]));
                }
                let extremo = x == 0 || x == 255;
                let nx = if extremo { x } else { (x as i32 + dx * paso).clamp(desde as i32, hasta as i32) as u8 };
                for (i, y) in y {
                    let k = curva_mut(c, i);
                    k.quitar(x);
                    k.poner(nx, (y as i32 + dy * paso).clamp(0, 255) as u8);
                }
                x = nx;
            }
        }
        self.elegido = Some(x);
    }

    fn niveles(&mut self, ui: &mut Ui, n: &mut Niveles) {
        let h = self.histograma.get().copied();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.canal, 0, "RGB").on_hover_text("Los tres colores a la vez");
            for i in 0..3 {
                let texto = if self.canal == i + 1 { CANALES[i].into() } else { nombre_canal(ui, i) };
                ui.selectable_value(&mut self.canal, i + 1, texto);
            }
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let boton = ui.add_enabled(h.is_some(), egui::Button::new("Automático"));
                let boton = boton.on_hover_text("Estira el contraste hasta usar todo el rango");
                if boton.clicked()
                    && let Some(h) = h
                {
                    match self.canal {
                        0 => {
                            // Lo que llega al nivel comun, despues de los de cada canal.
                            let mut suma = [0; 256];
                            for (c, h) in n.canales.iter().zip(&h.canales) {
                                sumar(&mut suma, &tonos::remapear(h, &c.tabla()));
                            }
                            n.todos.automatico(&suma);
                        }
                        i => n.canales[i - 1].automatico(&h.canales[i - 1]),
                    }
                }
            });
        });
        // Histograma de entrada y de salida del canal elegido.
        let (color, fondo) = match self.canal {
            0 => (CLARO, RELLENO),
            i => (COLORES[i - 1], COLORES[i - 1].gamma_multiply(0.55)),
        };
        let cuentas = h.map(|h| {
            let tablas = n.tablas_canales();
            let (mut entra, mut sale) = ([0; 256], [0; 256]);
            for (i, (h, t)) in h.canales.iter().zip(&tablas).enumerate() {
                if self.canal == 0 || self.canal == i + 1 {
                    sumar(&mut entra, h);
                    sumar(&mut sale, &tonos::remapear(h, t));
                }
            }
            (entra, sale)
        });
        let nivel = match self.canal {
            0 => &mut n.todos,
            i => &mut n.canales[i - 1],
        };

        ui.label("Entrada");
        let marcas = [
            (nivel.negro as f32, Color32::BLACK),
            (nivel.medio(), Color32::from_gray(128)),
            (nivel.blanco as f32, Color32::WHITE),
        ];
        let entrada = cuentas.as_ref().map(|c| &c.0);
        if let Some((i, x)) = self.franja(ui, "Niveles de entrada", 0, entrada, fondo, None, &marcas) {
            let v = x.round() as u8;
            match i {
                0 => nivel.negro = v.min(nivel.blanco - 1),
                1 => nivel.poner_medio(x),
                _ => nivel.blanco = v.max(nivel.negro + 1),
            }
        }
        let (bajo, alto) = (nivel.negro.saturating_add(1), nivel.blanco - 1);
        fila(ui, |ui, i| match i {
            0 => numero(ui, "Negro de entrada", egui::DragValue::new(&mut nivel.negro).range(0..=alto)),
            1 => {
                let gamma = egui::DragValue::new(&mut nivel.gamma).range(GAMMA_MIN..=GAMMA_MAX).speed(0.01);
                numero(ui, "Gamma (medios tonos)", gamma.fixed_decimals(2))
            }
            _ => numero(ui, "Blanco de entrada", egui::DragValue::new(&mut nivel.blanco).range(bajo..=255)),
        });

        ui.add_space(4.0);
        ui.label("Salida");
        let marcas = [(nivel.salida_negro as f32, Color32::BLACK), (nivel.salida_blanco as f32, Color32::WHITE)];
        let salida = cuentas.as_ref().map(|c| &c.1);
        if let Some((i, x)) = self.franja(ui, "Niveles de salida", 3, salida, fondo, Some(color), &marcas) {
            let v = x.round() as u8;
            *(if i == 0 { &mut nivel.salida_negro } else { &mut nivel.salida_blanco }) = v;
        }
        fila(ui, |ui, i| match i {
            0 => numero(ui, "Negro de salida", egui::DragValue::new(&mut nivel.salida_negro)),
            2 => numero(ui, "Blanco de salida", egui::DragValue::new(&mut nivel.salida_blanco)),
            _ => {}
        });
    }

    /// Histograma con tiradores debajo (y un degradado si es la salida). Devuelve el tirador que
    /// se arrastra, contando desde 0, y a que valor.
    #[allow(clippy::too_many_arguments)]
    fn franja(
        &mut self,
        ui: &mut Ui,
        nombre: &str,
        primero: usize,
        cuentas: Option<&Cuentas>,
        fondo: Color32,
        degradado: Option<Color32>,
        marcas: &[(f32, Color32)],
    ) -> Option<(usize, f32)> {
        let barra = if degradado.is_some() { 10.0 } else { 0.0 };
        let tam = vec2(ui.available_width(), 96.0 + barra + 14.0);
        let (r, resp) = ui.allocate_exact_size(tam, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, nombre));
        let caja = Rect::from_min_size(r.min, vec2(r.width(), 96.0));
        let (izq, ancho) = (r.left() + 6.0, r.width() - 12.0);
        let x = |v: f32| izq + v / 255.0 * ancho;
        let valor = |p: Pos2| ((p.x - izq) / ancho * 255.0).clamp(0.0, 255.0);

        let (pulsado, abajo) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        if pulsado
            && (resp.is_pointer_button_down_on() || resp.clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            // El mas cercano; si dos estan juntos, el del lado del que se agarra.
            let d = |i: &usize| {
                let m = x(marcas[*i].0);
                ((p.x - m).abs(), (p.x > m) != (*i > 0))
            };
            let i = (0..marcas.len()).min_by(|a, b| d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal));
            self.tirador = i.map(|i| primero + i);
        }
        let mio = self.tirador.filter(|t| (primero..primero + marcas.len()).contains(t));
        let nuevo = mio.and_then(|t| Some((t - primero, valor(ui.input(|i| i.pointer.latest_pos())?))));
        if mio.is_some() && !abajo {
            self.tirador = None;
        }

        let p = ui.painter();
        p.rect_filled(caja, 2.0, FONDO);
        let dentro = Rect::from_min_max(pos2(izq, caja.top() + 4.0), pos2(izq + ancho, caja.bottom()));
        if let Some(h) = cuentas {
            histograma(p, dentro, h, fondo);
        }
        if let Some(color) = degradado {
            let z = Rect::from_min_max(pos2(izq, caja.bottom() + 2.0), pos2(izq + ancho, caja.bottom() + barra));
            let mut m = Mesh::default();
            for (p, c) in [(z.left_top(), Color32::BLACK), (z.right_top(), color)] {
                m.colored_vertex(p, c);
            }
            for (p, c) in [(z.right_bottom(), color), (z.left_bottom(), Color32::BLACK)] {
                m.colored_vertex(p, c);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(m);
        }
        let y = caja.bottom() + barra + 1.0;
        for (i, &(v, color)) in marcas.iter().enumerate() {
            let c = x(v);
            let activo = mio == Some(primero + i);
            let borde = if activo {
                Stroke::new(1.5, ACENTO)
            } else {
                Stroke::new(1.0, Color32::from_gray(if ui.visuals().dark_mode { 190 } else { 110 }))
            };
            let puntas = vec![pos2(c, y), pos2(c + 6.0, y + 11.0), pos2(c - 6.0, y + 11.0)];
            p.add(Shape::convex_polygon(puntas, color, borde));
        }
        if resp.hovered() || mio.is_some() {
            ui.set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        nuevo
    }
}

fn curva(c: &Curvas, i: usize) -> &Curva {
    if i == 0 { &c.luz } else { &c.canales[i - 1] }
}

fn curva_mut(c: &mut Curvas, i: usize) -> &mut Curva {
    if i == 0 { &mut c.luz } else { &mut c.canales[i - 1] }
}

/// Empieza a arrastrar el punto `hay`, o uno nuevo en `valor`.
fn agarrar(
    c: &Curvas,
    activas: &[usize],
    hay: Option<[u8; 2]>,
    valor: [u8; 2],
    puntero: Pos2,
    a_pantalla: &dyn Fn(f32, f32) -> Pos2,
) -> Arrastre {
    let punto = hay.unwrap_or(valor);
    let extremo = punto[0] == 0 || punto[0] == 255;
    let (mut desde, mut hasta) = if extremo { (punto[0], punto[0]) } else { (1, 254) };
    let resto = activas
        .iter()
        .map(|&i| {
            let mut k = *curva(c, i);
            k.quitar(punto[0]);
            if !extremo {
                // No puede pasar por encima de sus vecinos.
                for q in k.puntos() {
                    if q[0] < punto[0] {
                        desde = desde.max(q[0] + 1);
                    } else if q[0] > punto[0] {
                        hasta = hasta.min(q[0] - 1);
                    }
                }
            }
            (i, k)
        })
        .collect();
    let desfase = hay.map_or(egui::Vec2::ZERO, |q| a_pantalla(q[0] as f32, q[1] as f32) - puntero);
    Arrastre { resto, limites: (desde, hasta.max(desde)), extremo, desfase }
}

fn sumar(a: &mut Cuentas, b: &Cuentas) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
}

/// Barras del histograma llenando `r`. La escala ignora los pocos picos, que si no aplastan todo.
fn histograma(p: &egui::Painter, r: Rect, h: &Cuentas, color: Color32) {
    let mut llenos: Vec<u32> = h.iter().copied().filter(|&n| n > 0).collect();
    llenos.sort_unstable();
    let Some(&alto_tipico) = llenos.get(llenos.len().saturating_sub(1) * 97 / 100) else { return };
    let tope = alto_tipico as f32 * 1.2;
    let mut m = Mesh::default();
    let paso = r.width() / 256.0;
    for (i, &n) in h.iter().enumerate().filter(|(_, n)| **n > 0) {
        let alto = (n as f32 / tope).min(1.0) * r.height();
        let x = r.left() + i as f32 * paso;
        m.add_colored_rect(Rect::from_min_max(pos2(x, r.bottom() - alto.max(1.0)), pos2(x + paso, r.bottom())), color);
    }
    p.add(m);
}

/// Tres campos repartidos bajo una franja: a la izquierda, al centro y a la derecha.
fn fila(ui: &mut Ui, mut campo: impl FnMut(&mut Ui, usize)) {
    const ANCHO: f32 = 56.0;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.spacing().interact_size.y), Sense::hover());
    for (i, x) in [r.left(), r.center().x - ANCHO / 2.0, r.right() - ANCHO].into_iter().enumerate() {
        let caja = Rect::from_min_size(pos2(x, r.top()), vec2(ANCHO, r.height()));
        let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(caja).id_salt(i));
        hijo.spacing_mut().interact_size.x = ANCHO;
        campo(&mut hijo, i);
    }
}

fn nombre_canal(ui: &Ui, i: usize) -> RichText {
    let oscurecer = if ui.visuals().dark_mode { 0.0 } else { 0.45 };
    RichText::new(CANALES[i]).color(COLORES[i].lerp_to_gamma(Color32::BLACK, oscurecer))
}

fn numero(ui: &mut Ui, nombre: &str, campo: egui::DragValue) {
    ui.add(campo).on_hover_text(nombre).accessible_name(nombre);
}
