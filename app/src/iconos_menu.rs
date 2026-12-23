//! Iconos de los menus, sobre la misma cuadricula de 20 x 20 que los de `iconos`.
use crate::app::Orden;
use crate::herramientas::Herramienta;
use crate::iconos::{self, Glifo, Marca};
use eframe::egui::{self, Color32, Painter, Rect, Shape, Stroke, Ui, vec2};

/// Separacion entre el icono y el texto.
const HUECO: f32 = 8.0;
const LADO: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dibujo {
    Guardar,
    GuardarComo,
    Importar,
    Cerrar,
    Salir,
    Deshacer,
    Rehacer,
    Copiar,
    CopiarTodo,
    Lupa { menos: bool },
    TamanoReal,
    AjustarVentana,
    PantallaCompleta,
    Atajos,
    Preferencias,
    Tema,
    Reciente,
    Vaciar,
    BrilloContraste,
    TonoSaturacion,
    BlancoNegro,
    Sepia,
    Invertir,
    Gaussiano,
    Movimiento,
    Radial,
    Zoom,
    Lente,
    Superficie,
    Mediana,
    Fragmentos,
    Enfocar,
    Pixelar,
}

/// El icono para meterlo en un boton: toma el color del texto de cada estado.
pub fn icono(g: Glifo) -> egui::Atom<'static> {
    egui::Atom::paint(vec2(LADO, LADO), move |ui, a| iconos::glifo(ui.painter(), a.rect, g, a.fallback_text_color))
}

/// Ancho y separacion de un menu con iconos.
pub fn preparar(ui: &mut Ui, ancho: f32) {
    ui.set_min_width(ancho);
    ui.spacing_mut().icon_spacing = HUECO;
}

/// Casilla con la marca bajo los iconos y el texto alineado con el de las demas filas.
pub fn casilla(ui: &mut Ui, valor: &mut bool, texto: &str) {
    ui.horizontal(|ui| {
        let margen = ui.spacing().button_padding.x;
        let antes = (LADO - ui.spacing().icon_width) / 2.0;
        ui.add_space(margen + antes);
        ui.spacing_mut().icon_spacing = HUECO + antes;
        ui.checkbox(valor, texto);
    });
}

pub fn de_orden(o: Orden) -> Glifo {
    use Dibujo as D;
    use Glifo::{Capa, De, Menu};
    match o {
        Orden::Nuevo => Glifo::Pagina,
        Orden::Abrir => Glifo::Carpeta,
        Orden::Guardar => Menu(D::Guardar),
        Orden::GuardarComo => Menu(D::GuardarComo),
        Orden::Cerrar => Menu(D::Cerrar),
        Orden::Salir => Menu(D::Salir),
        Orden::Deshacer => Menu(D::Deshacer),
        Orden::Rehacer => Menu(D::Rehacer),
        Orden::Cortar => Glifo::Tijera,
        Orden::Copiar => Menu(D::Copiar),
        Orden::CopiarTodo => Menu(D::CopiarTodo),
        Orden::Pegar => Glifo::Pegar,
        Orden::Borrar => De(Herramienta::Borrador),
        Orden::Rellenar => De(Herramienta::Bote),
        Orden::Todo => De(Herramienta::SelRect),
        Orden::Nada => Glifo::SelNada,
        Orden::Invertir => Glifo::SelInvertida,
        Orden::SuavizarSel => Glifo::SelSuave,
        Orden::Recortar => Glifo::Recortar,
        Orden::Redimensionar => Glifo::Escalar,
        Orden::TamanoLienzo => Glifo::Medidas,
        Orden::GirarDer => Glifo::Girar { derecha: true },
        Orden::GirarIzq => Glifo::Girar { derecha: false },
        Orden::VoltearH | Orden::CapaVoltearH => Glifo::Voltear { horizontal: true },
        Orden::VoltearV | Orden::CapaVoltearV => Glifo::Voltear { horizontal: false },
        Orden::Aplanar | Orden::CapaFusionar => Capa(Marca::Fusion),
        Orden::CapaNueva => Capa(Marca::Mas),
        Orden::CapaDuplicar => Capa(Marca::Doble),
        Orden::CapaBorrar => Capa(Marca::Menos),
        Orden::CapaSubir => Capa(Marca::Arriba),
        Orden::CapaBajar => Capa(Marca::Abajo),
        // Todo ajuste tiene el suyo en `de_paso`; lo comprueban las pruebas.
        Orden::Ajustar(a) => iconos::de_paso(a.nombre()).unwrap_or(Glifo::Efecto),
        Orden::ZoomMas => Menu(D::Lupa { menos: false }),
        Orden::ZoomMenos => Menu(D::Lupa { menos: true }),
        Orden::ZoomReal => Menu(D::TamanoReal),
        Orden::ZoomAjustar => Menu(D::AjustarVentana),
        Orden::PantallaCompleta => Menu(D::PantallaCompleta),
        Orden::Atajos => Menu(D::Atajos),
        Orden::Preferencias => Menu(D::Preferencias),
    }
}

pub fn dibujar(p: &Painter, r: Rect, d: Dibujo, c: Color32) {
    let k = r.width() / 20.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let s = Stroke::new(1.5 * k.max(0.8), c);
    let suave = c.gamma_multiply(0.35);
    let linea = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), s));
    };
    let relleno = |v: &[(f32, f32)], color: Color32| {
        p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), color, Stroke::NONE));
    };
    let cerrada = |v: &[(f32, f32)], color: Color32| {
        p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), color, s));
    };
    let arco = |cx: f32, cy: f32, radio: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        (0..=24)
            .map(|i| (a + (b - a) * i as f32 / 24.0).to_radians())
            .map(|t| (cx + radio * t.cos(), cy + radio * t.sin()))
            .collect()
    };
    let caja = |x0: f32, y0: f32, x1: f32, y1: f32| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    const DISQUETE: [(f32, f32); 5] = [(3.0, 3.0), (13.5, 3.0), (17.0, 6.5), (17.0, 17.0), (3.0, 17.0)];
    match d {
        Dibujo::Guardar => {
            cerrada(&DISQUETE, Color32::TRANSPARENT);
            linea(&[(6.5, 3.0), (6.5, 7.5), (12.5, 7.5), (12.5, 3.0)]);
            cerrada(&caja(6.0, 11.0, 14.0, 17.0), suave);
        }
        Dibujo::GuardarComo => {
            linea(&[(9.0, 17.0), (3.0, 17.0), (3.0, 3.0), (13.5, 3.0), (17.0, 6.5), (17.0, 8.0)]);
            linea(&[(6.5, 3.0), (6.5, 7.5), (12.5, 7.5), (12.5, 3.0)]);
            // Lapiz.
            cerrada(&[(10.5, 18.0), (11.3, 14.8), (16.6, 9.5), (19.0, 11.9), (13.7, 17.2)], suave);
        }
        Dibujo::Importar => {
            linea(&[(8.0, 3.0), (3.0, 3.0), (3.0, 17.0), (17.0, 17.0), (17.0, 12.0)]);
            linea(&[(3.5, 16.0), (7.5, 11.0), (10.5, 14.0), (12.5, 12.0), (16.5, 16.5)]);
            linea(&[(14.5, 1.5), (14.5, 9.0)]);
            linea(&[(11.5, 6.0), (14.5, 9.0), (17.5, 6.0)]);
        }
        Dibujo::Cerrar => {
            cerrada(&caja(3.0, 3.0, 17.0, 17.0), Color32::TRANSPARENT);
            linea(&[(7.0, 7.0), (13.0, 13.0)]);
            linea(&[(13.0, 7.0), (7.0, 13.0)]);
        }
        Dibujo::Salir => {
            linea(&[(11.0, 3.0), (3.5, 3.0), (3.5, 17.0), (11.0, 17.0)]);
            linea(&[(8.0, 10.0), (17.5, 10.0)]);
            linea(&[(14.0, 6.5), (17.5, 10.0), (14.0, 13.5)]);
        }
        Dibujo::Deshacer | Dibujo::Rehacer => {
            let x = |v: f32| if d == Dibujo::Deshacer { v } else { 20.0 - v };
            let mut v = vec![(4.0, 8.0)];
            v.extend(arco(11.5, 12.0, 4.0, -90.0, 90.0));
            v.push((8.0, 16.0));
            linea(&v.iter().map(|a| (x(a.0), a.1)).collect::<Vec<_>>());
            linea(&[(x(7.5), 4.5), (x(4.0), 8.0), (x(7.5), 11.5)]);
        }
        Dibujo::Copiar => {
            cerrada(&caja(7.0, 7.0, 17.0, 17.5), suave);
            linea(&[(4.5, 13.0), (3.0, 13.0), (3.0, 2.5), (13.0, 2.5), (13.0, 4.5)]);
        }
        Dibujo::CopiarTodo => {
            cerrada(&caja(8.5, 8.5, 18.0, 18.0), suave);
            linea(&[(6.0, 14.5), (5.0, 14.5), (5.0, 5.0), (14.5, 5.0), (14.5, 6.0)]);
            linea(&[(2.5, 11.0), (1.5, 11.0), (1.5, 1.5), (11.0, 1.5), (11.0, 2.5)]);
        }
        Dibujo::Lupa { menos } => {
            p.circle_stroke(q(8.5, 8.5), 6.0 * k, s);
            linea(&[(13.0, 13.0), (17.5, 17.5)]);
            linea(&[(5.5, 8.5), (11.5, 8.5)]);
            if !menos {
                linea(&[(8.5, 5.5), (8.5, 11.5)]);
            }
        }
        Dibujo::TamanoReal => {
            // "1:1"
            for x in [2.0, 14.5] {
                linea(&[(x, 7.0), (x + 2.5, 5.0), (x + 2.5, 15.0)]);
            }
            for y in [8.0, 13.0] {
                p.circle_filled(q(10.0, y), 1.2 * k, c);
            }
        }
        Dibujo::AjustarVentana => {
            cerrada(&caja(2.0, 3.5, 18.0, 16.5), Color32::TRANSPARENT);
            cerrada(&caja(6.0, 7.0, 14.0, 13.0), suave);
        }
        Dibujo::PantallaCompleta => {
            for (x, y, dx, dy) in
                [(3.0, 3.0, 1.0, 1.0), (17.0, 3.0, -1.0, 1.0), (3.0, 17.0, 1.0, -1.0), (17.0, 17.0, -1.0, -1.0)]
            {
                linea(&[(x, y + 4.5 * dy), (x, y), (x + 4.5 * dx, y)]);
            }
        }
        Dibujo::Atajos => {
            cerrada(&caja(1.5, 5.0, 18.5, 15.0), Color32::TRANSPARENT);
            for x in [4.5, 8.0, 11.5, 15.0] {
                p.rect_filled(Rect::from_center_size(q(x + 0.2, 8.2), vec2(1.7, 1.7) * k), 0.0, c);
            }
            linea(&[(6.0, 12.0), (14.0, 12.0)]);
        }
        Dibujo::Preferencias => {
            for (y, x) in [(5.0, 13.0), (10.0, 6.5), (15.0, 11.5)] {
                linea(&[(2.5, y), (17.5, y)]);
                p.circle_filled(q(x, y), 2.4 * k, c);
            }
        }
        Dibujo::Tema => {
            // Luna: el borde de un circulo y el mordisco de otro.
            let mut luna = arco(10.0, 10.0, 7.5, 20.0, 290.0);
            luna.extend(arco(14.0, 6.0, 5.6, 230.0, 80.0));
            luna.push(luna[0]);
            linea(&luna);
        }
        Dibujo::Reciente => {
            p.circle_stroke(q(10.0, 10.0), 7.5 * k, s);
            linea(&[(10.0, 5.5), (10.0, 10.0), (13.5, 12.0)]);
        }
        Dibujo::Vaciar => {
            linea(&[(3.0, 5.0), (17.0, 5.0)]);
            linea(&[(7.5, 5.0), (7.5, 2.5), (12.5, 2.5), (12.5, 5.0)]);
            linea(&[(5.0, 5.0), (6.0, 17.5), (14.0, 17.5), (15.0, 5.0)]);
            linea(&[(8.5, 8.5), (8.5, 14.0)]);
            linea(&[(11.5, 8.5), (11.5, 14.0)]);
        }
        Dibujo::BrilloContraste => {
            // Sol con media cara llena.
            let mut media = arco(10.0, 10.0, 4.0, 90.0, 270.0);
            media.push((10.0, 6.0));
            relleno(&media, c);
            p.circle_stroke(q(10.0, 10.0), 4.0 * k, s);
            for i in 0..8 {
                let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                linea(&[(10.0 + 6.3 * x, 10.0 + 6.3 * y), (10.0 + 8.7 * x, 10.0 + 8.7 * y)]);
            }
        }
        Dibujo::TonoSaturacion => {
            // Rueda de color en seis partes de distinta intensidad.
            for (i, a) in [1.0, 0.6, 0.25, 0.85, 0.45, 0.1].into_iter().enumerate() {
                let desde = i as f32 * 60.0 - 90.0;
                let mut v = vec![(10.0, 10.0)];
                v.extend(arco(10.0, 10.0, 7.5, desde, desde + 60.0));
                relleno(&v, c.gamma_multiply(a));
            }
            p.circle_stroke(q(10.0, 10.0), 7.5 * k, s);
        }
        Dibujo::BlancoNegro => {
            relleno(&[(17.0, 3.0), (17.0, 17.0), (3.0, 17.0)], c);
            cerrada(&caja(3.0, 3.0, 17.0, 17.0), Color32::TRANSPARENT);
        }
        Dibujo::Sepia => {
            // Foto antigua con margen ancho abajo.
            cerrada(&caja(3.0, 2.0, 17.0, 18.0), Color32::TRANSPARENT);
            cerrada(&caja(5.5, 4.5, 14.5, 13.0), suave);
            relleno(&[(5.5, 13.0), (9.0, 8.0), (12.5, 13.0)], c);
        }
        Dibujo::Invertir => {
            // Media corona a la izquierda y medio centro a la derecha, sin pintar ningun fondo.
            for i in 0..12 {
                let a = 90.0 + i as f32 * 15.0;
                let (fuera, dentro) = (arco(10.0, 10.0, 7.5, a, a + 15.0), arco(10.0, 10.0, 3.5, a, a + 15.0));
                relleno(&[fuera[0], fuera[24], dentro[24], dentro[0]], c);
            }
            let mut centro = arco(10.0, 10.0, 3.5, -90.0, 90.0);
            centro.push((10.0, 10.0));
            relleno(&centro, c);
            p.circle_stroke(q(10.0, 10.0), 7.5 * k, s);
        }
        Dibujo::Gaussiano => {
            // Campana de Gauss.
            let v: Vec<(f32, f32)> = (0..=28)
                .map(|i| i as f32 / 28.0 * 16.0 - 8.0)
                .map(|x| (10.0 + x, 15.0 - 11.0 * (-x * x / 14.0).exp()))
                .collect();
            relleno(&[(7.0, 15.5), (8.0, 7.5), (10.0, 4.0), (12.0, 7.5), (13.0, 15.5)], suave);
            linea(&v);
            linea(&[(2.0, 17.0), (18.0, 17.0)]);
        }
        Dibujo::Movimiento => {
            p.circle(q(13.0, 10.0), 4.5 * k, suave, s);
            linea(&[(1.5, 6.5), (8.0, 6.5)]);
            linea(&[(1.5, 10.0), (6.0, 10.0)]);
            linea(&[(1.5, 13.5), (8.0, 13.5)]);
        }
        Dibujo::Radial => {
            p.circle_filled(q(10.0, 10.0), 2.0 * k, c);
            for giro in [0.0, 180.0] {
                linea(&arco(10.0, 10.0, 5.0, giro + 10.0, giro + 130.0));
                linea(&arco(10.0, 10.0, 8.0, giro + 70.0, giro + 190.0));
            }
        }
        Dibujo::Zoom => {
            cerrada(&caja(7.5, 7.5, 12.5, 12.5), suave);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                linea(&[(10.0 + 4.5 * x, 10.0 + 4.5 * y), (10.0 + 8.0 * x, 10.0 + 8.0 * y)]);
            }
            for (x, y) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
                linea(&[(10.0 + 5.5 * x, 10.0 + 5.5 * y), (10.0 + 8.5 * x, 10.0 + 8.5 * y)]);
            }
        }
        Dibujo::Lente => {
            // Diafragma de seis hojas.
            p.circle_stroke(q(10.0, 10.0), 8.0 * k, s);
            let en = |radio: f32, grados: f32| {
                let (y, x) = grados.to_radians().sin_cos();
                (10.0 + radio * x, 10.0 + radio * y)
            };
            for i in 0..6 {
                let a = i as f32 * 60.0;
                linea(&[en(3.5, a), en(8.0, a + 64.0)]);
            }
            let hueco: Vec<_> = (0..6).map(|i| en(3.5, i as f32 * 60.0)).collect();
            cerrada(&hueco, suave);
        }
        Dibujo::Superficie => {
            // Un borde que se conserva entre dos zonas lisas.
            relleno(&caja(2.5, 14.0, 10.0, 17.0), suave);
            relleno(&caja(10.0, 6.0, 17.5, 17.0), suave);
            linea(&[
                (2.5, 14.0),
                (5.0, 13.2),
                (7.5, 14.0),
                (10.0, 14.0),
                (10.0, 6.0),
                (12.5, 6.0),
                (15.0, 5.2),
                (17.5, 6.0),
            ]);
            linea(&[(2.5, 17.0), (17.5, 17.0)]);
        }
        Dibujo::Mediana => {
            // Barras en orden y la del medio marcada.
            for (x, y, color) in [(2.0, 12.0, Color32::TRANSPARENT), (8.0, 8.0, c), (14.0, 3.0, Color32::TRANSPARENT)] {
                cerrada(&caja(x, y, x + 4.0, 17.0), color);
            }
        }
        Dibujo::Fragmentos => {
            cerrada(&[(2.5, 2.5), (10.0, 4.0), (6.0, 9.5)], suave);
            cerrada(&[(13.0, 2.5), (17.5, 6.5), (11.0, 10.0)], Color32::TRANSPARENT);
            cerrada(&[(3.0, 12.0), (9.5, 11.5), (7.0, 17.5)], Color32::TRANSPARENT);
            cerrada(&[(12.5, 12.5), (17.5, 11.0), (16.0, 17.5)], suave);
        }
        Dibujo::Enfocar => {
            relleno(&[(10.0, 3.0), (17.5, 16.5), (10.0, 16.5)], c);
            cerrada(&[(10.0, 3.0), (17.5, 16.5), (2.5, 16.5)], Color32::TRANSPARENT);
        }
        Dibujo::Pixelar => {
            let tonos = [1.0, 0.3, 0.7, 0.3, 0.8, 0.15, 0.6, 0.2, 0.9];
            for (i, a) in tonos.into_iter().enumerate() {
                let min = q(2.5 + (i % 3) as f32 * 5.0, 2.5 + (i / 3) as f32 * 5.0);
                p.rect_filled(Rect::from_min_size(min, vec2(5.0, 5.0) * k), 0.0, c.gamma_multiply(a));
            }
        }
    }
}
