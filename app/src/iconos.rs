//! Iconos dibujados con lineas sobre una cuadricula de 20 x 20.
use crate::herramientas::Herramienta;
use crate::iconos_menu::{self, Dibujo};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use nucleo::formas::TipoFigura;

pub fn herramienta(p: &Painter, r: Rect, h: Herramienta, c: Color32) {
    let k = r.width() / 20.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let s = Stroke::new(1.5 * k.max(0.8), c);
    let suave = c.gamma_multiply(0.35);
    let linea = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), s));
    };
    let cerrada = |v: &[(f32, f32)], relleno: Color32| {
        p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), relleno, s));
    };
    let punteada = |v: Vec<Pos2>| {
        p.extend(Shape::dashed_line(&v, s, 2.6 * k, 2.0 * k));
    };
    let ovalo = |cx: f32, cy: f32, rx: f32, ry: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| i as f32 / 32.0 * std::f32::consts::TAU)
            .map(|t| q(cx + rx * t.cos(), cy + ry * t.sin()))
            .collect()
    };
    use Herramienta::*;
    match h {
        SelRect => {
            punteada([(3.0, 4.0), (17.0, 4.0), (17.0, 16.0), (3.0, 16.0), (3.0, 4.0)].map(|a| q(a.0, a.1)).to_vec())
        }
        SelElipse => punteada(ovalo(10.0, 10.0, 7.5, 6.0)),
        Lazo => {
            p.add(Shape::line(ovalo(10.5, 7.5, 7.0, 4.5), s));
            linea(&[(6.0, 11.0), (4.5, 13.0), (6.0, 14.5), (5.0, 17.5)]);
        }
        Varita => {
            linea(&[(3.5, 16.5), (11.5, 8.5)]);
            for (a, b) in [
                ((14.0, 2.5), (14.0, 5.0)),
                ((14.0, 8.0), (14.0, 10.5)),
                ((10.0, 6.5), (11.5, 6.5)),
                ((16.0, 6.5), (18.0, 6.5)),
            ] {
                linea(&[a, b]);
            }
        }
        Mover => {
            linea(&[(10.0, 2.5), (10.0, 17.5)]);
            linea(&[(2.5, 10.0), (17.5, 10.0)]);
            for v in [
                [(7.8, 4.7), (10.0, 2.5), (12.2, 4.7)],
                [(7.8, 15.3), (10.0, 17.5), (12.2, 15.3)],
                [(4.7, 7.8), (2.5, 10.0), (4.7, 12.2)],
                [(15.3, 7.8), (17.5, 10.0), (15.3, 12.2)],
            ] {
                linea(&v);
            }
        }
        Pincel => {
            linea(&[(17.0, 3.0), (9.5, 11.0)]);
            cerrada(&[(9.5, 10.5), (6.0, 11.5), (5.0, 15.0), (3.0, 17.0), (8.0, 16.8), (10.8, 13.5)], suave);
        }
        Lapiz => {
            cerrada(&[(3.0, 17.0), (4.2, 12.6), (13.5, 3.3), (16.7, 6.5), (7.4, 15.8)], suave);
            linea(&[(11.3, 5.5), (14.5, 8.7)]);
        }
        Borrador => {
            cerrada(&[(3.0, 12.5), (11.0, 4.5), (16.5, 10.0), (10.5, 16.0), (6.5, 16.0)], suave);
            linea(&[(7.0, 8.5), (12.5, 14.0)]);
            linea(&[(10.5, 16.0), (17.0, 16.0)]);
        }
        Difuminar => {
            cerrada(
                &[
                    (10.0, 2.5),
                    (14.0, 8.5),
                    (15.0, 12.0),
                    (13.5, 15.8),
                    (10.0, 17.3),
                    (6.5, 15.8),
                    (5.0, 12.0),
                    (6.0, 8.5),
                ],
                suave,
            );
        }
        Bote => {
            cerrada(&[(8.5, 4.0), (15.0, 10.5), (9.0, 16.5), (2.5, 10.0)], suave);
            linea(&[(8.5, 7.0), (8.5, 2.0)]);
            linea(&[(17.0, 12.0), (18.0, 14.5), (17.0, 16.0), (16.0, 14.5), (17.0, 12.0)]);
        }
        Cuentagotas => {
            linea(&[(3.0, 17.0), (4.5, 13.5), (11.0, 7.0), (13.0, 9.0), (6.5, 15.5), (3.0, 17.0)]);
            linea(&[(9.5, 5.5), (14.5, 10.5)]);
            p.line_segment([q(13.0, 7.0), q(16.0, 4.0)], Stroke::new(4.0 * k, c));
        }
        Degradado => {
            for i in 0..7 {
                let x = 3.0 + i as f32 * 2.0;
                p.rect_filled(
                    Rect::from_min_max(q(x, 4.0), q(x + 2.0, 16.0)),
                    0.0,
                    c.gamma_multiply(1.0 - i as f32 / 7.0),
                );
            }
            linea(&[(3.0, 4.0), (17.0, 4.0), (17.0, 16.0), (3.0, 16.0), (3.0, 4.0)]);
        }
        Texto => {
            linea(&[(4.0, 6.0), (4.0, 3.5), (16.0, 3.5), (16.0, 6.0)]);
            linea(&[(10.0, 3.5), (10.0, 16.5)]);
            linea(&[(7.5, 16.5), (12.5, 16.5)]);
        }
        Clonar => {
            cerrada(&[(8.0, 2.5), (12.0, 2.5), (13.0, 4.5), (12.0, 6.5), (8.0, 6.5), (7.0, 4.5)], suave);
            linea(&[(8.8, 6.5), (8.5, 10.5)]);
            linea(&[(11.2, 6.5), (11.5, 10.5)]);
            cerrada(&[(4.0, 10.5), (16.0, 10.5), (16.0, 14.0), (4.0, 14.0)], suave);
            linea(&[(3.0, 17.0), (17.0, 17.0)]);
        }
        Linea => linea(&[(3.5, 16.5), (16.5, 3.5)]),
        Figuras => {
            cerrada(&[(2.5, 3.0), (11.5, 3.0), (11.5, 12.0), (2.5, 12.0)], suave);
            p.add(Shape::convex_polygon(ovalo(12.5, 12.5, 5.0, 5.0), suave, s));
        }
        Mano => {
            cerrada(&[(5.5, 10.0), (15.5, 9.0), (15.0, 14.0), (13.0, 17.5), (8.5, 17.5)], suave);
            for (x, y) in [(6.7, 4.5), (9.4, 3.0), (12.1, 3.5), (14.8, 5.5)] {
                linea(&[(x, y), (x, 10.0)]);
            }
            linea(&[(6.0, 13.5), (3.0, 10.0)]);
        }
    }
}

pub fn ojo(p: &Painter, r: Rect, abierto: bool, c: Color32) {
    let k = r.width() / 20.0;
    let q = |x: f32, y: f32| pos2(r.min.x + x * k, r.min.y + y * k);
    let s = Stroke::new(1.4 * k, c);
    let arco = |signo: f32| {
        (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                q(2.5 + 15.0 * t, 10.0 + signo * 5.0 * (t * std::f32::consts::PI).sin())
            })
            .collect::<Vec<_>>()
    };
    p.add(Shape::line(arco(1.0), s));
    if abierto {
        p.add(Shape::line(arco(-1.0), s));
        p.circle_filled(q(10.0, 10.0), 2.4 * k, c);
    }
}

/// Flecha curva de dos puntas.
pub fn intercambiar(p: &Painter, r: Rect, c: Color32) {
    let k = r.width() / 20.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let s = Stroke::new(1.5 * k.max(0.8), c);
    let arco = (0..=12).map(|i| {
        let t = i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
        q(4.0 + 10.0 * t.sin(), 16.0 - 10.0 * t.cos())
    });
    p.add(Shape::line(arco.collect(), s));
    p.add(Shape::line(vec![q(7.5, 2.5), q(4.0, 6.0), q(7.5, 9.5)], s));
    p.add(Shape::line(vec![q(10.5, 12.5), q(14.0, 16.0), q(17.5, 12.5)], s));
}

/// Un cuadrado negro delante de uno blanco, como los colores de fabrica.
pub fn negro_blanco(p: &Painter, r: Rect, c: Color32) {
    let k = r.width() / 20.0;
    for (x, relleno) in [(7.0, Color32::WHITE), (2.0, Color32::BLACK)] {
        let q = Rect::from_min_size(r.min + vec2(x, x) * k, vec2(11.0, 11.0) * k);
        p.rect(q, 0.0, relleno, Stroke::new(1.0, c), StrokeKind::Outside);
    }
}

/// Dibujos para los pasos del historial que no son de una herramienta.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glifo {
    De(Herramienta),
    Figura(TipoFigura),
    Pagina,
    Carpeta,
    Pegar,
    Tijera,
    Escalar,
    Girar { derecha: bool },
    Voltear { horizontal: bool },
    Recortar,
    Medidas,
    SelNada,
    SelInvertida,
    SelSuave,
    Capa(Marca),
    Ojo(bool),
    Opacidad,
    Mezcla,
    Nombre,
    Curvas,
    Niveles,
    Efecto,
    Ruido { menos: bool },
    Menu(Dibujo),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marca {
    Mas,
    Menos,
    Doble,
    Arriba,
    Abajo,
    Fusion,
}

/// Icono de un paso del historial segun su nombre.
pub fn de_paso(nombre: &str) -> Option<Glifo> {
    use Glifo::*;
    if let Some(h) = Herramienta::TODAS.into_iter().find(|h| h.nombre() == nombre) {
        return Some(De(h));
    }
    if let Some(t) = TipoFigura::TODAS.into_iter().find(|t| t.nombre() == nombre) {
        return Some(Figura(t));
    }
    Some(match nombre {
        "Nueva imagen" => Pagina,
        "Abrir" => Carpeta,
        "Pegar" => Pegar,
        "Cortar" => Tijera,
        "Mover" => De(Herramienta::Mover),
        "Escalar" => Escalar,
        "Girar" | "Girar 90° a la derecha" => Girar { derecha: true },
        "Girar 90° a la izquierda" => Girar { derecha: false },
        "Voltear horizontal" | "Voltear capa horizontal" => Voltear { horizontal: true },
        "Voltear vertical" | "Voltear capa vertical" => Voltear { horizontal: false },
        "Recortar" => Recortar,
        "Cambiar tamaño" => Escalar,
        "Tamaño del lienzo" => Medidas,
        "Seleccionar todo" => De(Herramienta::SelRect),
        "Deseleccionar" => SelNada,
        "Invertir selección" => SelInvertida,
        "Difuminar borde" => SelSuave,
        "Borrar selección" => De(Herramienta::Borrador),
        "Rellenar" => De(Herramienta::Bote),
        "Capa nueva" => Capa(Marca::Mas),
        "Eliminar capa" => Capa(Marca::Menos),
        "Duplicar capa" => Capa(Marca::Doble),
        "Subir capa" | "Mover capa" => Capa(Marca::Arriba),
        "Bajar capa" => Capa(Marca::Abajo),
        "Fusionar hacia abajo" | "Aplanar" => Capa(Marca::Fusion),
        "Mostrar capa" => Ojo(true),
        "Ocultar capa" => Ojo(false),
        "Opacidad de capa" => Opacidad,
        "Modo de mezcla" => Mezcla,
        "Renombrar capa" => Nombre,
        "Brillo y contraste" => Menu(Dibujo::BrilloContraste),
        "Tono y saturación" => Menu(Dibujo::TonoSaturacion),
        "Blanco y negro" => Menu(Dibujo::BlancoNegro),
        "Sepia" => Menu(Dibujo::Sepia),
        "Invertir colores" => Menu(Dibujo::Invertir),
        "Desenfoque gaussiano" => Menu(Dibujo::Gaussiano),
        "Desenfoque de movimiento" => Menu(Dibujo::Movimiento),
        "Desenfoque radial" => Menu(Dibujo::Radial),
        "Desenfoque de zoom" => Menu(Dibujo::Zoom),
        "Desenfoque de lente" => Menu(Dibujo::Lente),
        "Desenfoque de superficie" => Menu(Dibujo::Superficie),
        "Mediana" => Menu(Dibujo::Mediana),
        "Fragmentos" => Menu(Dibujo::Fragmentos),
        "Agregar ruido" => Ruido { menos: false },
        "Reducir ruido" => Ruido { menos: true },
        "Enfocar" => Menu(Dibujo::Enfocar),
        "Pixelar" => Menu(Dibujo::Pixelar),
        "Curvas" => Curvas,
        "Niveles" => Niveles,
        _ => return None,
    })
}

pub fn glifo(p: &Painter, r: Rect, g: Glifo, c: Color32) {
    let k = r.width() / 20.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let s = Stroke::new(1.5 * k.max(0.8), c);
    let suave = c.gamma_multiply(0.35);
    let linea = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), s));
    };
    let cerrada = |v: &[(f32, f32)], relleno: Color32| {
        p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), relleno, s));
    };
    let punteada = |v: &[(f32, f32)]| {
        p.extend(Shape::dashed_line(&v.iter().map(|a| q(a.0, a.1)).collect::<Vec<_>>(), s, 2.6 * k, 2.0 * k));
    };
    let arco = |cx: f32, cy: f32, radio: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        (0..=20)
            .map(|i| (a + (b - a) * i as f32 / 20.0).to_radians())
            .map(|t| (cx + radio * t.cos(), cy + radio * t.sin()))
            .collect()
    };
    const MARCO: [(f32, f32); 5] = [(3.0, 4.0), (17.0, 4.0), (17.0, 16.0), (3.0, 16.0), (3.0, 4.0)];
    match g {
        Glifo::De(h) => herramienta(p, r, h, c),
        Glifo::Menu(d) => iconos_menu::dibujar(p, r, d, c),
        Glifo::Figura(t) => crate::trazado::icono(p, r, t, c),
        Glifo::Pagina => {
            cerrada(&[(4.5, 2.5), (11.5, 2.5), (15.5, 6.5), (15.5, 17.5), (4.5, 17.5)], suave);
            linea(&[(11.5, 2.5), (11.5, 6.5), (15.5, 6.5)]);
        }
        Glifo::Carpeta => {
            linea(&[(2.5, 15.5), (2.5, 4.5), (8.0, 4.5), (10.0, 6.5), (16.0, 6.5), (16.0, 9.0)]);
            cerrada(&[(5.0, 9.0), (18.0, 9.0), (15.5, 15.5), (2.5, 15.5)], suave);
        }
        Glifo::Pegar => {
            cerrada(&[(4.0, 4.0), (16.0, 4.0), (16.0, 17.5), (4.0, 17.5)], suave);
            p.rect_filled(Rect::from_min_max(q(7.0, 2.0), q(13.0, 6.0)), k, c);
        }
        Glifo::Tijera => {
            linea(&[(4.5, 2.5), (12.5, 13.5)]);
            linea(&[(15.5, 2.5), (7.5, 13.5)]);
            p.circle_stroke(q(5.8, 15.3), 2.3 * k, s);
            p.circle_stroke(q(14.2, 15.3), 2.3 * k, s);
        }
        Glifo::Escalar => {
            linea(&[(4.0, 16.0), (16.0, 4.0)]);
            linea(&[(10.5, 3.5), (16.5, 3.5), (16.5, 9.5)]);
            linea(&[(9.5, 16.5), (3.5, 16.5), (3.5, 10.5)]);
        }
        Glifo::Girar { derecha } => {
            let x = |v: f32| if derecha { v } else { 20.0 - v };
            linea(&arco(10.0, 10.5, 6.5, -20.0, -290.0).iter().map(|a| (x(a.0), a.1)).collect::<Vec<_>>());
            linea(&[(x(17.5), 3.5), (x(16.3), 8.6), (x(11.3), 7.2)]);
        }
        Glifo::Voltear { horizontal } => {
            let t = |x: f32, y: f32| if horizontal { (x, y) } else { (y, x) };
            punteada(&[t(10.0, 2.0), t(10.0, 18.0)]);
            cerrada(&[t(7.5, 5.0), t(7.5, 15.0), t(2.0, 15.0)], suave);
            cerrada(&[t(12.5, 5.0), t(12.5, 15.0), t(18.0, 15.0)], Color32::TRANSPARENT);
        }
        Glifo::Recortar => {
            linea(&[(5.5, 2.0), (5.5, 14.5), (18.0, 14.5)]);
            linea(&[(2.0, 5.5), (14.5, 5.5), (14.5, 18.0)]);
        }
        Glifo::Medidas => {
            linea(&MARCO);
            cerrada(&[(3.0, 10.0), (10.0, 10.0), (10.0, 16.0), (3.0, 16.0)], suave);
            linea(&[(11.5, 8.5), (14.5, 6.0)]);
        }
        Glifo::SelNada => {
            punteada(&MARCO);
            linea(&[(7.0, 7.0), (13.0, 13.0)]);
            linea(&[(13.0, 7.0), (7.0, 13.0)]);
        }
        Glifo::SelInvertida => {
            // Lleno todo menos el hueco del medio.
            for (a, b) in [
                ((3.0, 4.0), (17.0, 7.5)),
                ((3.0, 12.5), (17.0, 16.0)),
                ((3.0, 7.5), (6.5, 12.5)),
                ((13.5, 7.5), (17.0, 12.5)),
            ] {
                p.rect_filled(Rect::from_min_max(q(a.0, a.1), q(b.0, b.1)), 0.0, c.gamma_multiply(0.6));
            }
            punteada(&MARCO);
        }
        Glifo::SelSuave => {
            for (m, a) in [(0.0, 0.18), (2.0, 0.3), (4.0, 0.5)] {
                p.rect_filled(
                    Rect::from_min_max(q(3.0 + m, 4.0 + m * 0.8), q(17.0 - m, 16.0 - m * 0.8)),
                    2.0 * k,
                    c.gamma_multiply(a),
                );
            }
            punteada(&MARCO);
        }
        Glifo::Capa(m) => {
            let hoja = |y: f32, relleno| cerrada(&[(8.0, y), (15.0, y + 3.5), (8.0, y + 7.0), (1.0, y + 3.5)], relleno);
            if matches!(m, Marca::Doble | Marca::Fusion) {
                hoja(9.0, suave);
                hoja(5.0, suave);
            } else {
                hoja(7.0, suave);
            }
            let flecha = |s: f32| {
                linea(&[(17.0, 6.0 - 4.0 * s), (17.0, 6.0 + 4.0 * s)]);
                linea(&[(14.8, 6.0 + 1.8 * s), (17.0, 6.0 + 4.0 * s), (19.2, 6.0 + 1.8 * s)]);
            };
            match m {
                Marca::Mas => {
                    linea(&[(16.0, 2.0), (16.0, 8.0)]);
                    linea(&[(13.0, 5.0), (19.0, 5.0)]);
                }
                Marca::Menos => linea(&[(13.0, 5.0), (19.0, 5.0)]),
                Marca::Arriba => flecha(-1.0),
                Marca::Abajo | Marca::Fusion => flecha(1.0),
                Marca::Doble => {}
            }
        }
        Glifo::Ojo(abierto) => ojo(p, r, abierto, c),
        Glifo::Opacidad => {
            p.circle_stroke(q(10.0, 10.0), 6.5 * k, s);
            let mut v = arco(10.0, 10.0, 6.5, 90.0, 270.0);
            v.push((10.0, 3.5));
            p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), c, Stroke::NONE));
        }
        Glifo::Mezcla => {
            p.circle(q(7.5, 10.0), 5.0 * k, suave, s);
            p.circle(q(12.5, 10.0), 5.0 * k, suave, s);
        }
        Glifo::Nombre => {
            linea(&[(4.0, 5.0), (12.0, 5.0)]);
            linea(&[(8.0, 5.0), (8.0, 15.5)]);
            linea(&[(13.5, 3.0), (17.5, 3.0)]);
            linea(&[(15.5, 3.0), (15.5, 17.0)]);
            linea(&[(13.5, 17.0), (17.5, 17.0)]);
        }
        Glifo::Curvas => {
            linea(&MARCO);
            linea(&[(3.5, 16.5), (7.0, 15.0), (9.0, 12.0), (11.0, 8.0), (13.0, 5.0), (16.5, 3.5)]);
        }
        Glifo::Niveles => {
            for (i, alto) in [3.0, 7.0, 11.0, 8.0, 5.0].into_iter().enumerate() {
                let x = 4.0 + i as f32 * 3.0;
                linea(&[(x, 13.0), (x, 13.0 - alto)]);
            }
            linea(&[(2.5, 16.5), (17.5, 16.5)]);
            for x in [4.0, 10.0, 16.0] {
                p.circle_filled(q(x, 16.5), 1.8 * k, c);
            }
        }
        Glifo::Ruido { menos } => {
            // Granos sueltos; al reducir, la mitad derecha queda lisa.
            const GRANOS: [(f32, f32); 14] = [
                (3.0, 3.5),
                (8.0, 2.5),
                (5.5, 7.0),
                (2.5, 11.0),
                (8.0, 11.5),
                (4.5, 15.0),
                (9.0, 17.0),
                (13.5, 3.0),
                (17.0, 6.5),
                (11.5, 7.5),
                (14.5, 10.5),
                (17.5, 13.5),
                (12.0, 14.0),
                (15.0, 17.0),
            ];
            for (x, y) in GRANOS.into_iter().filter(|g| !menos || g.0 < 10.0) {
                p.circle_filled(q(x, y), 1.4 * k, c);
            }
            if menos {
                cerrada(&[(11.0, 3.0), (17.5, 3.0), (17.5, 17.0), (11.0, 17.0)], suave);
            }
        }
        Glifo::Efecto => {
            let estrella = |cx: f32, cy: f32, l: f32| {
                let v = (0..=8).map(|i| {
                    let t = i as f32 * std::f32::consts::FRAC_PI_4;
                    let r = if i % 2 == 0 { l } else { l * 0.35 };
                    (cx + r * t.cos(), cy + r * t.sin())
                });
                linea(&v.collect::<Vec<_>>());
            };
            estrella(8.0, 11.5, 6.0);
            estrella(15.5, 4.5, 3.0);
        }
    }
}
