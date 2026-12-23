use nucleo::filtros::Ajuste;
use nucleo::tonos::*;
use nucleo::*;

fn capa(w: usize, h: usize, f: impl Fn(usize) -> Px) -> Capa {
    Capa::desde_pixeles("a", w, h, &(0..w * h).map(f).collect::<Vec<_>>())
}

/// Colores variados, con algo de transparencia.
fn variada() -> Capa {
    capa(200, 130, |i| [(i % 251) as u8, (i / 3 % 256) as u8, (i * 7 % 256) as u8, (i % 5 * 60) as u8])
}

fn aplicar(a: Ajuste, base: &Capa, sel: Option<&Mascara>) -> Capa {
    let mut c = base.clone();
    a.aplicar(&mut c, base, sel);
    c
}

fn curva(puntos: &[(u8, u8)]) -> Curva {
    let mut c = Curva::RECTA;
    puntos.iter().for_each(|&(x, y)| assert!(c.poner(x, y)));
    c
}

#[test]
fn identidad_no_cambia_nada() {
    let base = variada();
    let mut c = Curvas::NUEVAS;
    let identidad: Tabla = std::array::from_fn(|i| i as u8);
    assert_eq!(Curva::RECTA.tabla(), identidad);
    // Puntos sobre la diagonal tampoco cambian nada.
    assert_eq!(curva(&[(1, 1), (60, 60), (61, 61), (200, 200)]).tabla(), identidad);
    assert_eq!(Nivel::NEUTRO.tabla(), identidad);
    for mapa in [Mapa::Luminosidad, Mapa::Rgb] {
        c.mapa = mapa;
        assert!(aplicar(Ajuste::Curvas(c), &base, None).pixeles() == base.pixeles());
    }
    let r = aplicar(Ajuste::Niveles(Niveles::NUEVOS), &base, None);
    assert!(r.pixeles() == base.pixeles());
}

#[test]
fn mapeos_conocidos() {
    let mut n = Nivel { negro: 50, blanco: 200, ..Nivel::NEUTRO };
    let t = n.tabla();
    assert_eq!((t[0], t[50], t[125], t[200], t[255]), (0, 0, 128, 255, 255));
    // La salida se puede acotar y tambien invertir.
    (n.salida_negro, n.salida_blanco) = (100, 0);
    let t = n.tabla();
    assert_eq!((t[0], t[200]), (100, 0));
    let gamma = Nivel { gamma: 2.0, ..Nivel::NEUTRO }.tabla();
    assert_eq!(gamma[64], 128);
    // El tirador de gamma y su posicion son inversos.
    let mut m = Nivel { negro: 20, blanco: 220, gamma: 2.0, ..Nivel::NEUTRO };
    assert_eq!(m.medio(), 70.0);
    m.gamma = 1.0;
    m.poner_medio(70.0);
    assert_eq!(m.gamma, 2.0);
    // Una curva de dos puntos es una recta.
    let mut c = Curva::RECTA;
    c.poner(0, 255);
    c.poner(255, 0);
    assert!(c.tabla().iter().enumerate().all(|(i, &v)| v as usize == 255 - i));
    let t = curva(&[(128, 200)]).tabla();
    assert_eq!((t[0], t[128], t[255]), (0, 200, 255));
}

#[test]
fn los_puntos_se_ordenan_y_los_extremos_quedan() {
    let mut c = curva(&[(200, 10), (30, 90)]);
    assert_eq!(c.puntos(), [[0, 0], [30, 90], [200, 10], [255, 255]]);
    c.quitar(0);
    c.quitar(255);
    c.quitar(30);
    c.quitar(31);
    assert_eq!(c.puntos(), [[0, 0], [200, 10], [255, 255]]);
    c.quitar(200);
    assert_eq!(c, Curva::RECTA);
    for x in 1..15 {
        assert!(c.poner(x, x));
    }
    assert!(!c.poner(100, 1), "solo caben {MAX_PUNTOS}");
}

#[test]
fn la_interpolacion_no_se_pasa() {
    let mut semilla = 12345u32;
    let mut azar = |n: u32| {
        semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
        (semilla >> 8) % n
    };
    for _ in 0..3000 {
        let mut c = Curva::RECTA;
        c.poner(0, azar(256) as u8);
        c.poner(255, azar(256) as u8);
        for _ in 0..azar(15) {
            c.poner(1 + azar(254) as u8, azar(256) as u8);
        }
        let m = c.muestras();
        for par in c.puntos().windows(2) {
            let [[x0, y0], [x1, y1]] = [par[0], par[1]];
            let tramo = &m[x0 as usize..=x1 as usize];
            let (bajo, alto) = (y0.min(y1) as f32 - 1e-3, y0.max(y1) as f32 + 1e-3);
            assert!(tramo.iter().all(|v| (bajo..=alto).contains(v)), "{:?}", c.puntos());
            let sube = y1 >= y0;
            assert!(tramo.windows(2).all(|v| if sube { v[1] >= v[0] - 1e-3 } else { v[1] <= v[0] + 1e-3 }));
            assert_eq!(m[x1 as usize].round(), y1 as f32);
        }
    }
}

#[test]
fn cada_canal_toca_solo_el_suyo() {
    let base = capa(64, 64, |_| [100, 100, 100, 255]);
    for i in 0..3 {
        let mut c = Curvas { mapa: Mapa::Rgb, ..Curvas::NUEVAS };
        c.canales[i] = curva(&[(100, 180)]);
        let mut n = Niveles::NUEVOS;
        n.canales[i].salida_negro = 80;
        for a in [Ajuste::Curvas(c), Ajuste::Niveles(n)] {
            let p = aplicar(a, &base, None).px(3, 3);
            for j in 0..3 {
                assert_eq!(p[j] == 100, i != j, "{a:?} {p:?}");
            }
        }
        // Los tres canales de color no cuentan en el mapa de luminosidad.
        c.mapa = Mapa::Luminosidad;
        assert_eq!(aplicar(Ajuste::Curvas(c), &base, None).px(3, 3), [100, 100, 100, 255]);
    }
    // El nivel comun va despues del de cada canal.
    let mut n = Niveles::NUEVOS;
    n.canales[0].salida_blanco = 100;
    n.todos.blanco = 100;
    assert_eq!(n.tablas_canales()[0][255], 255);
    assert_eq!(n.tablas_canales()[1][100], 255);
}

#[test]
fn la_luminosidad_no_cambia_el_tono() {
    let luma = |p: Px| 0.301 * p[0] as f32 + 0.586 * p[1] as f32 + 0.113 * p[2] as f32;
    // Tono del color en grados.
    let tono = |p: Px| {
        let [r, g, b] = [p[0] as f32, p[1] as f32, p[2] as f32];
        (3f32.sqrt() * (g - b)).atan2(2.0 * r - g - b).to_degrees()
    };
    let colores = [[220, 40, 40, 255], [30, 160, 200, 255], [250, 230, 90, 255], [20, 10, 60, 200], [90, 90, 90, 255]];
    let base = capa(colores.len(), 1, |i| colores[i]);
    for salida in [40, 200] {
        let c = Curvas { luz: curva(&[(128, salida)]), ..Curvas::NUEVAS };
        let r = aplicar(Ajuste::Curvas(c), &base, None);
        let t = c.luz.tabla();
        for (i, p) in colores.iter().enumerate() {
            let q = r.px(i as i32, 0);
            let pedida = t[(luma(*p) + 0.5) as usize] as f32;
            assert!((luma(q) - pedida).abs() <= 1.5, "{p:?} {q:?} {pedida}");
            assert_eq!(q[3], p[3]);
            let sat = q[..3].iter().max().unwrap() - q[..3].iter().min().unwrap();
            if p[0] != p[1] && sat > 20 {
                let d = (tono(*p) - tono(q) + 540.0) % 360.0 - 180.0;
                assert!(d.abs() < 4.0, "{p:?} {q:?} {d}");
            }
        }
        assert_eq!(r.px(4, 0)[0], r.px(4, 0)[1]);
    }
}

#[test]
fn respeta_transparencia_y_seleccion() {
    let base = capa(100, 100, |i| [10, 20, 30, if i % 100 < 50 { 0 } else { 128 }]);
    let sel = Mascara::rect(100, 100, Area::new(0, 0, 100, 50));
    let mut n = Niveles::NUEVOS;
    n.todos.salida_negro = 100;
    let r = aplicar(Ajuste::Niveles(n), &base, Some(&sel));
    assert_eq!(r.px(10, 10), [10, 20, 30, 0]);
    assert_eq!(r.px(60, 60), [10, 20, 30, 128]);
    assert_eq!(r.px(60, 10)[3], 128);
    assert!(r.px(60, 10)[0] > 100);
}

#[test]
fn histograma_cuenta_lo_visible_y_seleccionado() {
    let base = capa(200, 100, |i| [(i % 200) as u8, 7, 200, if i / 200 < 40 { 0 } else { 255 }]);
    let h = histograma(&base, None);
    assert_eq!(h.canales[1][7], 200 * 60);
    assert_eq!(h.canales[2][200], 200 * 60);
    assert!((0..200).all(|v| h.canales[0][v] == 60));
    assert_eq!(h.luz.iter().sum::<u32>(), 200 * 60);
    let sel = Mascara::rect(200, 100, Area::new(0, 0, 10, 70));
    let h = histograma(&base, Some(&sel));
    assert_eq!(h.canales[1][7], 10 * 30);
    assert_eq!(h.canales[0][9], 30);
    assert_eq!(h.canales[0][10], 0);
    let t: Tabla = std::array::from_fn(|v| if v < 5 { 0 } else { 255 });
    let r = remapear(&h.canales[0], &t);
    assert_eq!((r[0], r[255]), (150, 150));
}

#[test]
fn niveles_automaticos_estiran_el_contraste() {
    let base = capa(256, 64, |i| {
        let v = 90 + (i % 61) as u8;
        [v, v, v, 255]
    });
    let mut n = Niveles::NUEVOS;
    n.todos.automatico(&histograma(&base, None).luz);
    assert_eq!((n.todos.negro, n.todos.blanco), (90, 150));
    let r = aplicar(Ajuste::Niveles(n), &base, None).pixeles();
    assert_eq!(r.iter().map(|p| p[0]).min(), Some(0));
    assert_eq!(r.iter().map(|p| p[0]).max(), Some(255));
    // Unos pocos pixeles sueltos no cuentan, y con un solo tono no hay nada que hacer.
    let mut h = [0; 256];
    (h[0], h[100], h[180], h[255]) = (3, 5000, 5000, 3);
    let mut a = Nivel::NEUTRO;
    a.automatico(&h);
    assert_eq!((a.negro, a.blanco), (100, 180));
    let mut b = Nivel::NEUTRO;
    let mut h = [0; 256];
    h[255] = 100;
    b.automatico(&h);
    b.automatico(&[0; 256]);
    assert_eq!(b, Nivel::NEUTRO);
}

/// `cargo test --release -p nucleo --test tonos -- --ignored --nocapture`
#[test]
#[ignore = "medicion"]
fn tiempos_4k() {
    let (w, h) = (3840, 2160);
    let base = capa(w, h, |i| [(i % 251) as u8, (i / w % 256) as u8, 90, 255]);
    let medir = |nombre: &str, f: &dyn Fn()| {
        let t = std::time::Instant::now();
        (0..10).for_each(|_| f());
        println!("{nombre:<24} {:>6.1} ms", t.elapsed().as_secs_f64() * 100.0);
    };
    let luz = Curvas { luz: curva(&[(64, 40), (190, 220)]), ..Curvas::NUEVAS };
    let rgb = Curvas { mapa: Mapa::Rgb, canales: [luz.luz; 3], ..Curvas::NUEVAS };
    let mut n = Niveles::NUEVOS;
    n.todos.gamma = 1.4;
    for (nombre, a) in [
        ("curvas luminosidad", Ajuste::Curvas(luz)),
        ("curvas RGB", Ajuste::Curvas(rgb)),
        ("niveles", Ajuste::Niveles(n)),
    ] {
        medir(nombre, &|| {
            std::hint::black_box(aplicar(a, &base, None));
        });
    }
    medir("histograma", &|| {
        std::hint::black_box(histograma(&base, None));
    });
}
