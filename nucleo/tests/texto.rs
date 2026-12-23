//! Maquetado y dibujo de texto, con la fuente que viene con el programa.
use nucleo::texto::{Alineacion, Estilo, Maquetado, Motor, palabra_en, restaurar, saltar};
use nucleo::{Area, Capa, Combinar, Documento, Mascara, Px};

const INTER: &[u8] = include_bytes!("../../app/assets/Inter.ttf");
const BLANCO: Px = [255; 4];
const ROJO: Px = [255, 0, 0, 255];

fn estilo() -> Estilo {
    Estilo { tam: 40.0, ..Default::default() }
}

/// Dibuja sobre blanco con el ancla en el medio y devuelve la capa y lo pintado.
fn dibujar(m: &mut Motor, texto: &str, e: &Estilo, color: Px) -> (Capa, Maquetado) {
    let base = Documento::nuevo(600, 300, Some(BLANCO)).capa().clone();
    let mq = m.maquetar(texto, e);
    let d = m.dibujar(&mq, e, color, Area::new(-600, -300, 600, 300));
    let mut capa = base.clone();
    d.estampar(&mut capa, &base, [300, 100], None);
    (capa, mq)
}

/// Caja de los pixeles que no son blancos.
fn tinta(c: &Capa) -> Option<Area> {
    let mut r: Option<Area> = None;
    for y in 0..c.h as i32 {
        for x in 0..c.w as i32 {
            if c.px(x, y) != BLANCO {
                let a = r.get_or_insert(Area::new(x, y, x + 1, y + 1));
                *a = Area::new(a.x0.min(x), a.y0.min(y), a.x1.max(x + 1), a.y1.max(y + 1));
            }
        }
    }
    r
}

fn cuantos(c: &Capa, f: impl Fn(Px) -> bool) -> usize {
    c.pixeles().into_iter().filter(|&p| f(p)).count()
}

#[test]
fn color_lugar_y_alineacion() {
    let mut m = Motor::solo(&[INTER]);
    let mut e = estilo();
    let (c, _) = dibujar(&mut m, "Hola", &e, ROJO);
    let a = tinta(&c).unwrap();
    // Empieza en el ancla y queda centrado en ella en vertical.
    assert!((300..310).contains(&a.x0) && a.y0 > 75 && a.y1 < 125 && a.ancho() > 60, "{a:?}");
    assert!(cuantos(&c, |p| p == ROJO) > 100);
    assert!(c.pixeles().iter().all(|p| p[0] == 255 && p[1] == p[2]));
    e.alineacion = Alineacion::Derecha;
    let d = tinta(&dibujar(&mut m, "Hola", &e, ROJO).0).unwrap();
    assert!(d.x1 <= 300 && d.x1 > 290, "{d:?}");
    e.alineacion = Alineacion::Centro;
    let d = tinta(&dibujar(&mut m, "Hola", &e, ROJO).0).unwrap();
    assert!(((d.x0 + d.x1) / 2 - 300).abs() < 5, "{d:?}");
}

#[test]
fn varias_lineas_acentos_y_cursor() {
    let mut m = Motor::solo(&[INTER]);
    let e = estilo();
    let (una, _) = dibujar(&mut m, "Ano", &e, ROJO);
    let (acento, _) = dibujar(&mut m, "Año", &e, ROJO);
    assert_ne!(una.pixeles(), acento.pixeles());
    let (c, mq) = dibujar(&mut m, "mm\n\nmmmm", &e, ROJO);
    assert_eq!(mq.lineas.len(), 3);
    assert!(tinta(&c).unwrap().y1 > 180);
    assert_eq!((mq.lineas[1].inicio, mq.lineas[1].fin, mq.lineas[2].inicio), (3, 3, 4));
    assert!(mq.lineas[2].ancho > mq.lineas[0].ancho * 1.8);
    // El cursor avanza con el texto y un clic lo encuentra.
    let (x0, y0, alto) = mq.cursor(0);
    let (x2, ..) = mq.cursor(2);
    assert!(x2 > x0 + 40.0);
    assert_eq!(mq.tocar(x2 + 3.0, y0 + alto / 2.0), 2);
    assert_eq!(mq.tocar(-50.0, y0 + 2.5 * alto), 4);
}

#[test]
fn negrita_cursiva_rayas_y_suavizado() {
    let mut m = Motor::solo(&[INTER]);
    let mut e = estilo();
    let oscuros = |c: &Capa| cuantos(c, |p| p[1] < 128);
    let normal = oscuros(&dibujar(&mut m, "mmm", &e, ROJO).0);
    e.negrita = true;
    let gruesa = oscuros(&dibujar(&mut m, "mmm", &e, ROJO).0);
    assert!(gruesa > normal * 5 / 4, "{normal} {gruesa}");
    e.negrita = false;
    e.cursiva = true;
    assert_ne!(dibujar(&mut m, "mmm", &e, ROJO).0.pixeles(), dibujar(&mut m, "mmm", &estilo(), ROJO).0.pixeles());
    e.cursiva = false;
    (e.subrayado, e.tachado) = (true, true);
    assert!(oscuros(&dibujar(&mut m, "mmm", &e, ROJO).0) > normal * 5 / 4);
    e = estilo();
    e.suavizado = false;
    let (c, _) = dibujar(&mut m, "Ose", &e, ROJO);
    assert!(c.pixeles().iter().all(|&p| p == BLANCO || p == ROJO));
}

#[test]
fn respeta_seleccion_y_se_restaura() {
    let mut m = Motor::solo(&[INTER]);
    let e = estilo();
    let base = Documento::nuevo(400, 200, Some(BLANCO)).capa().clone();
    let mq = m.maquetar("MMMMMM", &e);
    let d = m.dibujar(&mq, &e, ROJO, Area::new(-400, -200, 400, 200));
    let mut s = Mascara::nueva(400, 200, 0);
    s = s.combinar(&Mascara::rect(400, 200, Area::new(0, 0, 100, 200)), Combinar::Reemplazar);
    let mut capa = base.clone();
    let area = d.estampar(&mut capa, &base, [50, 100], Some(&s));
    let a = tinta(&capa).unwrap();
    assert!(a.x0 >= 50 && a.x1 <= 100, "{a:?}");
    restaurar(&mut capa, &base, area);
    assert!(tinta(&capa).is_none());
}

#[test]
fn saltos_por_letra_y_palabra() {
    let t = "Año nuevo, vida";
    assert_eq!(saltar(t, 0, true, false), 1);
    assert_eq!(saltar(t, 1, true, false), 3);
    assert_eq!(saltar(t, 3, false, false), 1);
    assert_eq!(saltar(t, 0, true, true), 4);
    assert_eq!(saltar(t, t.len(), false, true), t.len() - 4);
    assert_eq!(palabra_en(t, 6), (5, 10));
}
