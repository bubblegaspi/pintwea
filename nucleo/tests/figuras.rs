use nucleo::formas::{self, Estilo, Geometria, Patron, TipoFigura, medidas_punta, rayas};
use nucleo::{Area, Capa, LADO, Mascara, NADA, Px};

const ROJO: Px = [255, 0, 0, 255];
const AZUL: Px = [0, 0, 255, 255];

fn relleno() -> Estilo {
    Estilo { borde: None, relleno: Some(AZUL), grosor: 1.0, patron: Patron::Continuo, suavizado: true }
}

fn borde(grosor: f32) -> Estilo {
    Estilo { borde: Some(ROJO), relleno: None, grosor, ..relleno() }
}

fn figura(tipo: TipoFigura, centro: [f32; 2], medio: [f32; 2]) -> Geometria {
    Geometria::Figura { tipo, centro, medio, angulo: 0.0, radio: 20.0, puntas: 5, vertical: false }
}

fn dibujar(w: usize, h: usize, g: Geometria, e: Estilo) -> Capa {
    let base = Capa::nueva("Fondo", w, h);
    let mut c = base.clone();
    formas::dibujar(&mut c, &base, None, &g, &e);
    c
}

/// Pixeles cubiertos, contando los parciales segun cuanto cubren.
fn area(c: &Capa) -> f32 {
    c.pixeles().iter().map(|p| p[3] as f32 / 255.0).sum()
}

#[test]
fn areas_de_figuras_conocidas() {
    use TipoFigura::*;
    let (w, h) = (200.0f32, 120.0f32);
    let total = w * h;
    for (tipo, parte) in [
        (Rectangulo, 1.0),
        (Elipse, std::f32::consts::FRAC_PI_4),
        (Triangulo, 0.5),
        (TrianguloRectangulo, 0.5),
        (Rombo, 0.5),
        (Hexagono, 0.75),
        (Mas, 0.32 * 2.0 - 0.32 * 0.32),
    ] {
        let a = area(&dibujar(300, 200, figura(tipo, [150.0, 100.0], [w / 2.0, h / 2.0]), relleno()));
        assert!((a / total - parte).abs() < 0.005, "{tipo:?}: {} en vez de {parte}", a / total);
    }
    let a = area(&dibujar(300, 200, figura(Redondeado, [150.0, 100.0], [100.0, 60.0]), relleno()));
    let esperado = total - (4.0 - std::f32::consts::PI) * 400.0;
    assert!((a - esperado).abs() < 20.0, "{a} {esperado}");
}

#[test]
fn todas_entran_en_su_caja_y_las_simetricas_lo_son() {
    for tipo in TipoFigura::TODAS {
        let c = dibujar(130, 110, figura(tipo, [65.0, 55.0], [50.0, 40.0]), relleno());
        let caja = c.contenido().unwrap();
        assert!(caja.x0 >= 15 && caja.y0 >= 15 && caja.x1 <= 115 && caja.y1 <= 95, "{tipo:?} {caja:?}");
        assert!(caja.ancho() >= 98 && caja.alto() >= 78, "{tipo:?} llena la caja: {caja:?}");
        use TipoFigura::*;
        if matches!(tipo, TrianguloRectangulo | Bocadillo | BocadilloOvalado | Tilde | Flecha) {
            continue;
        }
        for y in 0..110 {
            for x in 0..65 {
                let (a, b) = (c.px(x, y)[3], c.px(129 - x, y)[3]);
                assert!(a.abs_diff(b) <= 3, "{tipo:?} en {x},{y}: {a} {b}");
            }
        }
    }
}

#[test]
fn medio_negativo_refleja_y_la_flecha_apunta_a_los_cuatro_lados() {
    // La punta de la flecha es donde la columna o fila extrema es mas angosta.
    for (vertical, medio, punta) in [
        (false, [40.0, 30.0], [89, 50]),
        (false, [-40.0, 30.0], [10, 50]),
        (true, [30.0, 40.0], [50, 89]),
        (true, [30.0, -40.0], [50, 10]),
    ] {
        let mut g = figura(TipoFigura::Flecha, [50.0, 50.0], medio);
        if let Geometria::Figura { vertical: v, .. } = &mut g {
            *v = vertical;
        }
        let c = dibujar(100, 100, g, relleno());
        assert!(c.px(punta[0], punta[1])[3] > 100, "{vertical} {medio:?}");
        // Junto a la punta, pero a un costado, no hay nada.
        let lado = if vertical { [punta[0] + 10, punta[1]] } else { [punta[0], punta[1] + 10] };
        assert_eq!(c.px(lado[0], lado[1]), NADA, "{vertical} {medio:?}");
    }
}

#[test]
fn borde_nitido_con_esquinas_en_punta() {
    let c = dibujar(100, 100, figura(TipoFigura::Rectangulo, [50.0, 50.0], [30.0, 30.0]), borde(10.0));
    // Centrado en el lado de la caja (20..80) y con la esquina en punta, no redonda.
    for (x, y) in [(15, 15), (15, 50), (24, 50), (84, 84)] {
        assert_eq!(c.px(x, y), ROJO, "{x},{y}");
    }
    for (x, y) in [(14, 50), (25, 50), (50, 50), (85, 84)] {
        assert_eq!(c.px(x, y), NADA, "{x},{y}");
    }
    // Un pixel de grosor queda entero, sin repartirse en dos.
    let c = dibujar(100, 100, figura(TipoFigura::Rectangulo, [50.0, 50.0], [30.0, 30.0]), borde(1.0));
    assert_eq!((c.px(20, 50), c.px(21, 50), c.px(19, 50)), (ROJO, NADA, NADA));
    assert_eq!(area(&c), 4.0 * 59.0);
    // La punta aguda de la estrella sale en punta: hay color mas alla del vertice.
    let g = figura(TipoFigura::Estrella, [100.0, 100.0], [60.0, 60.0]);
    let c = dibujar(200, 200, g, borde(10.0));
    assert!(c.contenido().unwrap().y0 <= 27, "{:?}", c.contenido());
}

#[test]
fn borde_y_relleno_suavizado_y_sin_suavizar() {
    let g = figura(TipoFigura::Elipse, [50.0, 50.0], [30.0, 30.0]);
    let e = Estilo { borde: Some(ROJO), relleno: Some(AZUL), grosor: 4.0, ..relleno() };
    let c = dibujar(100, 100, g, e);
    assert_eq!((c.px(50, 50), c.px(20, 50), c.px(10, 50)), (AZUL, ROJO, NADA));
    assert!(c.pixeles().iter().any(|p| p[3] > 0 && p[3] < 255));
    let c = dibujar(100, 100, g, Estilo { suavizado: false, ..e });
    assert!(c.pixeles().iter().all(|p| p[3] == 0 || p[3] == 255));
    assert!((area(&c) - std::f32::consts::PI * 32.0 * 32.0).abs() < 40.0, "{}", area(&c));
}

#[test]
fn rayas_y_puntos() {
    let linea = [[0.0, 0.0], [100.0, 0.0]];
    let v = rayas(&linea, false, 2.0, Patron::Rayas);
    assert!(v[0][0] == [0.0, 0.0] && (v.last().unwrap().last().unwrap()[0] - 100.0).abs() < 0.01);
    let pintado: f32 = v.iter().map(|t| t.last().unwrap()[0] - t[0][0]).sum();
    assert!((pintado / 100.0 - 0.6).abs() < 0.05, "{pintado}");
    // En un contorno cerrado entran periodos enteros: todos los pedazos miden igual.
    let cuadrado = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]];
    let v = rayas(&cuadrado, true, 3.0, Patron::Rayas);
    let largos: Vec<f32> =
        v.iter().map(|t| t.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()).collect();
    assert!(largos.iter().all(|l| (l - largos[0]).abs() < 0.01), "{largos:?}");
    for patron in [Patron::Rayas, Patron::Puntos] {
        let g = figura(TipoFigura::Rectangulo, [100.0, 100.0], [80.0, 80.0]);
        let (entero, a) =
            (area(&dibujar(200, 200, g, borde(4.0))), area(&dibujar(200, 200, g, Estilo { patron, ..borde(4.0) })));
        assert!(a > entero * 0.25 && a < entero * 0.75, "{patron:?}: {a} de {entero}");
    }
}

#[test]
fn linea_recta_curva_y_puntas() {
    let g = Geometria::recta([20.0, 50.0], [180.0, 50.0], [false; 2]);
    let c = dibujar(200, 100, g, borde(4.0));
    assert_eq!((c.px(100, 49), c.px(19, 50), c.px(100, 54)), (ROJO, ROJO, NADA));
    assert!((area(&c) - (160.0 * 4.0 + std::f32::consts::PI * 4.0)).abs() < 3.0, "{}", area(&c));
    // Pasa por los cuatro puntos.
    let p = [[20.0, 80.0], [60.0, 20.0], [140.0, 20.0], [180.0, 80.0]];
    let c = dibujar(200, 100, Geometria::Linea { puntos: p, flechas: [false; 2] }, borde(4.0));
    for q in p {
        assert_eq!(c.px(q[0] as i32, q[1] as i32), ROJO, "{q:?}");
    }
    assert_eq!(c.px(100, 80), NADA);
    // La punta es mas ancha que la linea y termina justo en el extremo.
    let g = Geometria::recta([20.0, 50.0], [180.0, 50.0], [false, true]);
    let c = dibujar(200, 100, g, borde(4.0));
    let [largo, ancho] = medidas_punta(4.0);
    let x = (180.0 - largo + 1.0) as i32;
    assert_eq!(c.px(x, 50 - ancho as i32 + 2), ROJO);
    assert_eq!(c.px(20 + largo as i32, 50 - ancho as i32 + 2), NADA, "al principio no hay punta");
    assert!(c.contenido().unwrap().x1 <= 180);
}

#[test]
fn respeta_la_seleccion_la_base_y_los_bordes_del_lienzo() {
    let base = Capa::desde_pixeles("Fondo", 200, 200, &vec![ROJO; 200 * 200]);
    let mut c = base.clone();
    let sel = Mascara::rect(200, 200, Area::new(0, 0, 100, 200));
    let g = figura(TipoFigura::Rectangulo, [100.0, 100.0], [500.0, 50.0]);
    formas::dibujar(&mut c, &base, Some(&sel), &g, &relleno());
    assert_eq!((c.px(99, 100), c.px(100, 100), c.px(0, 100), c.px(50, 20)), (AZUL, ROJO, AZUL, ROJO));
    // Al redibujar en otro sitio no queda rastro y lo que no se toca se sigue compartiendo.
    let g = figura(TipoFigura::Elipse, [30.0, 30.0], [10.0, 10.0]);
    formas::dibujar(&mut c, &base, None, &g, &relleno());
    assert_eq!(c.px(99, 100), ROJO);
    let distintos = (0..c.bloques.len()).filter(|&i| !std::sync::Arc::ptr_eq(&c.bloques[i], &base.bloques[i])).count();
    assert_eq!(distintos, 1, "de {} bloques de {LADO}", c.bloques.len());
    // Fuera del lienzo o sin tamano no dibuja nada.
    for medio in [[0.0, 0.0], [10.0, 10.0]] {
        let c = dibujar(100, 100, figura(TipoFigura::Elipse, [500.0, 500.0], medio), borde(3.0));
        assert!(c.contenido().is_none());
    }
}

#[test]
fn rapido_en_4k() {
    let base = Capa::desde_pixeles("Fondo", 3840, 2160, &vec![ROJO; 3840 * 2160]);
    let g = figura(TipoFigura::Elipse, [1920.0, 1080.0], [1880.0, 1040.0]);
    for (nombre, e) in [
        ("borde de 50 px", borde(50.0)),
        ("borde y relleno", Estilo { borde: Some(AZUL), relleno: Some([0, 255, 0, 128]), ..borde(50.0) }),
        ("rayas de 50 px", Estilo { patron: Patron::Rayas, ..borde(50.0) }),
    ] {
        let mut c = base.clone();
        let antes = std::time::Instant::now();
        for _ in 0..10 {
            formas::dibujar(&mut c, &base, None, &g, &e);
        }
        let paso = antes.elapsed() / 10;
        println!("elipse en 4K, {nombre}: {paso:?}");
        assert!(paso.as_millis() < 250, "{paso:?}");
    }
}
