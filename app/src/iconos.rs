//! Iconos dibujados con lineas sobre una cuadricula de 20 x 20.
use crate::herramientas::Herramienta;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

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
        Linea => linea(&[(3.5, 16.5), (16.5, 3.5)]),
        Rectangulo => cerrada(&[(3.0, 5.0), (17.0, 5.0), (17.0, 15.0), (3.0, 15.0)], suave),
        Elipse => {
            p.add(Shape::convex_polygon(ovalo(10.0, 10.0, 7.5, 5.5), suave, s));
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
