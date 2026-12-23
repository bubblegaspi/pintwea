use nucleo::trazo::{Punta, Tinta, Trazo};
use nucleo::{Area, Capa, Mascara, Px};

const ROJO: Px = [255, 0, 0, 255];
const AZUL: Px = [0, 0, 255, 255];

fn punta(diametro: f32) -> Punta {
    Punta { diametro, dureza: 1.0, opacidad: 255, suavizado: false }
}

/// Fondo azul con un cuadrado rojo en 10..30.
fn capa() -> Capa {
    let mut c = Capa::desde_pixeles("Fondo", 200, 100, &vec![AZUL; 200 * 100]);
    let base = c.clone();
    c.aplicar(&base, Area::new(10, 10, 30, 30), None, |_, _, _| ROJO);
    c
}

fn clonar(c: &mut Capa, d: [i32; 2], p: Punta, sel: Option<&Mascara>, puntos: &[[f32; 2]]) {
    let mut t = Trazo::nuevo(c, Tinta::Clonar { dx: d[0], dy: d[1] }, p);
    for &q in puntos {
        t.hasta(c, sel, q);
    }
}

#[test]
fn copia_con_el_desfase() {
    let mut c = capa();
    clonar(&mut c, [-100, 0], punta(30.0), None, &[[120.0, 20.0]]);
    assert_eq!(c.px(120, 20), ROJO);
    assert_eq!(c.px(111, 20), ROJO);
    assert_eq!(c.px(108, 20), AZUL, "alrededor del cuadrado de origen hay azul");
    assert_eq!(c.px(150, 20), AZUL);
    assert_eq!(c.px(20, 20), ROJO, "el origen no cambia");
}

#[test]
fn no_arrastra_lo_que_acaba_de_pintar() {
    // Desfase corto: leyendo de la capa ya pintada, el rojo se repetiria sin fin.
    let mut c = capa();
    clonar(&mut c, [-25, 0], punta(10.0), None, &[[40.0, 20.0], [160.0, 20.0]]);
    assert_eq!(c.px(40, 20), ROJO);
    assert_eq!(c.px(65, 20), AZUL);
    assert_eq!(c.px(90, 20), AZUL);
}

#[test]
fn fuera_de_la_imagen_y_transparente_no_copian() {
    let mut c = capa();
    clonar(&mut c, [500, 0], punta(20.0), None, &[[100.0, 50.0]]);
    assert_eq!(c.px(100, 50), AZUL);
    // En el borde solo cambia la parte cuyo origen esta dentro.
    clonar(&mut c, [-100, -80], punta(20.0), None, &[[110.0, 80.0]]);
    assert_eq!(c.px(102, 75), AZUL);
    let otra = Capa::nueva("Vacia", 200, 100);
    let mut d = capa();
    let mut t = Trazo::nuevo(&d, Tinta::Clonar { dx: 0, dy: 0 }, punta(40.0)).con_fuente(otra);
    t.hasta(&mut d, None, [20.0, 20.0]);
    assert_eq!(d.px(20, 20), ROJO, "clonar lo transparente deja el destino como estaba");
}

#[test]
fn desde_otra_capa_con_alfa_y_opacidad() {
    let fuente = Capa::desde_pixeles("Otra", 200, 100, &vec![ROJO; 200 * 100]);
    let mut c = capa();
    let p = Punta { opacidad: 128, ..punta(20.0) };
    let mut t = Trazo::nuevo(&c, Tinta::Clonar { dx: 0, dy: 0 }, p).con_fuente(fuente);
    t.hasta(&mut c, None, [100.0, 50.0]);
    t.hasta(&mut c, None, [102.0, 50.0]);
    let q = c.px(101, 50);
    assert!((126..=130).contains(&q[0]) && (125..=129).contains(&q[2]) && q[3] == 255, "{q:?}");
}

#[test]
fn la_seleccion_solo_limita_el_destino() {
    let mut c = capa();
    let sel = Mascara::rect(200, 100, Area::new(120, 0, 200, 100));
    clonar(&mut c, [-100, 0], punta(30.0), Some(&sel), &[[120.0, 20.0]]);
    assert_eq!(c.px(121, 20), ROJO, "el origen esta fuera de la seleccion y se copia igual");
    assert_eq!(c.px(119, 20), AZUL);
}

#[test]
fn rapido_en_4k() {
    let mut c = Capa::desde_pixeles("Fondo", 3840, 2160, &vec![AZUL; 3840 * 2160]);
    let p = Punta { diametro: 300.0, dureza: 0.8, opacidad: 255, suavizado: true };
    let mut t = Trazo::nuevo(&c, Tinta::Clonar { dx: -900, dy: 100 }, p);
    t.hasta(&mut c, None, [1000.0, 1000.0]);
    let antes = std::time::Instant::now();
    for i in 1..=60 {
        t.hasta(&mut c, None, [1000.0 + i as f32 * 30.0, 1000.0 + i as f32 * 5.0]);
    }
    let paso = antes.elapsed() / 60;
    println!("tampon de 300 px en 4K: {paso:?} por movimiento");
    assert!(paso.as_millis() < 100, "{paso:?}");
}
