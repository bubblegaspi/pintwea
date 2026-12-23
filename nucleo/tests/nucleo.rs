use nucleo::figuras::{self, Degradado};
use nucleo::filtros::{Ajuste, Borde, Direccion};
use nucleo::flotante::Flotante;
use nucleo::trazo::{Punta, Tinta, Trazo};
use nucleo::*;
use std::sync::Arc;

const ROJO: Px = [255, 0, 0, 255];
const AZUL: Px = [0, 0, 255, 255];
const BLANCO: Px = [255; 4];

fn dura(d: f32) -> Punta {
    Punta { diametro: d, dureza: 1.0, opacidad: 255, suavizado: true }
}

#[test]
fn mezcla_basica() {
    use mezcla::*;
    assert_eq!(sobre(AZUL, ROJO, Mezcla::Normal), ROJO);
    assert_eq!(sobre(NADA, [9, 8, 7, 100], Mezcla::Multiplicar), [9, 8, 7, 100]);
    assert_eq!(sobre([200, 100, 0, 255], [128, 255, 9, 255], Mezcla::Multiplicar), [100, 100, 0, 255]);
    let p = sobre([0, 0, 0, 255], [255, 255, 255, 128], Mezcla::Normal);
    assert_eq!(p, [128, 128, 128, 255]);
    // Un pixel transparente no aporta su color.
    assert_eq!(interpolar([255, 0, 0, 0], AZUL, 128), [0, 0, 255, 128]);
}

#[test]
fn ida_y_vuelta_de_pixeles_con_tamano_no_multiplo() {
    let (w, h) = (131, 77);
    let pix: Vec<Px> = (0..w * h).map(|i| [(i % 251) as u8, (i / 251) as u8, 7, 255]).collect();
    let c = Capa::desde_pixeles("a", w, h, &pix);
    assert_eq!(c.pixeles(), pix);
    assert_eq!(c.px(130, 76), pix[w * h - 1]);
    assert_eq!(c.px(131, 0), NADA);
    let z = c.extraer(Area::new(-2, -1, 3, 2));
    assert_eq!(z[0], NADA);
    assert_eq!(z[5 + 2], pix[0]);
}

#[test]
fn trazo_no_acumula_opacidad_y_respeta_seleccion() {
    let mut d = Documento::nuevo(200, 200, Some(BLANCO));
    d.seleccionar(Mascara::rect(200, 200, Area::new(0, 0, 100, 200)), Combinar::Reemplazar);
    let sel = d.seleccion.clone();
    let mut t = Trazo::nuevo(d.capa(), Tinta::Color([0, 0, 0, 255]), Punta { opacidad: 128, ..dura(20.0) });
    for p in [[20.0, 100.0], [180.0, 100.0], [20.0, 100.0], [180.0, 100.0]] {
        t.hasta(d.capa_mut(), sel.as_deref(), p);
    }
    assert_eq!(d.capa().px(50, 100), [127, 127, 127, 255]);
    assert_eq!(d.capa().px(99, 100), [127, 127, 127, 255]);
    assert_eq!(d.capa().px(100, 100), BLANCO, "fuera de la seleccion no se pinta");
    assert_eq!(d.capa().px(50, 120), BLANCO);
}

#[test]
fn pincel_mas_grande_que_la_imagen() {
    // Los bloques ya cubiertos se saltan: el resultado tiene que ser el mismo que de una sola vez.
    let base = Capa::nueva("a", 300, 200);
    let puntos = [[-900.0, 50.0], [-500.0, 90.0], [-420.0, 100.0], [150.0, 100.0], [400.0, 20.0]];
    for (diametro, dureza) in [(65535.0, 1.0), (1000.0, 1.0), (1000.0, 0.2)] {
        let punta = Punta { diametro, dureza, opacidad: 128, suavizado: true };
        let pintar = |v: &[[f32; 2]]| {
            let (mut c, mut t) = (base.clone(), Trazo::nuevo(&base, Tinta::Color(ROJO), punta));
            v.iter().for_each(|p| t.hasta(&mut c, None, *p));
            c
        };
        let c = pintar(&puntos);
        assert_eq!(c.px(150, 100), [255, 0, 0, 128], "repasar no suma opacidad");
        let repetido: Vec<_> = puntos.iter().chain(puntos.iter().rev()).copied().collect();
        assert_eq!(pintar(&repetido).pixeles(), c.pixeles());
        if diametro == 65535.0 {
            assert!(c.pixeles().iter().all(|p| *p == [255, 0, 0, 128]), "cubre hasta las esquinas");
        }
    }
}

#[test]
fn trazo_suave_cae_hacia_el_borde_sin_huecos() {
    let mut d = Documento::nuevo(300, 100, None);
    let mut t = Trazo::nuevo(d.capa(), Tinta::Color(ROJO), Punta { dureza: 0.0, ..dura(40.0) });
    t.hasta(d.capa_mut(), None, [30.0, 50.0]);
    t.hasta(d.capa_mut(), None, [270.0, 50.0]);
    let fila: Vec<u8> = (40..260).map(|x| d.capa().px(x, 55)[3]).collect();
    assert!(fila.iter().all(|&a| a == fila[0]), "el trazo debe ser parejo a lo largo");
    let col: Vec<u8> = (50..72).map(|y| d.capa().px(150, y)[3]).collect();
    assert!(col.windows(2).all(|v| v[0] >= v[1]) && col[0] > 240 && col[21] == 0, "{col:?}");
}

#[test]
fn borrador_y_lapiz() {
    let mut d = Documento::nuevo(50, 50, Some(BLANCO));
    let mut t = Trazo::nuevo(d.capa(), Tinta::Borrar, dura(10.0));
    t.hasta(d.capa_mut(), None, [25.0, 25.0]);
    assert_eq!(d.capa().px(25, 25)[3], 0);
    assert_eq!(d.capa().px(40, 25), BLANCO);
    let mut d = Documento::nuevo(50, 50, None);
    let mut t = Trazo::nuevo(d.capa(), Tinta::Color(ROJO), dura(1.0));
    t.lapiz(d.capa_mut(), None, [0.5, 0.5]);
    t.lapiz(d.capa_mut(), None, [49.5, 20.5]);
    let n = d.capa().pixeles().iter().filter(|p| **p == ROJO).count();
    assert_eq!(n, 50, "una linea de un pixel por columna");
}

#[test]
fn varita_y_bote() {
    let mut d = Documento::nuevo(100, 100, Some(BLANCO));
    // Pared vertical que separa el lienzo en dos.
    let pared = Mascara::rect(100, 100, Area::new(50, 0, 52, 100));
    figuras::rellenar(d.capa_mut(), &pared, None, ROJO);
    let pix = d.capa().pixeles();
    let m = Mascara::similar(&pix, 100, 100, 10, 10, 0, true);
    assert_eq!(m.caja(), Some(Area::new(0, 0, 50, 100)));
    let m2 = Mascara::similar(&pix, 100, 100, 10, 10, 0, false);
    assert_eq!(m2.d.iter().filter(|v| **v == 255).count(), 9800);
    let m3 = Mascara::similar(&pix, 100, 100, 10, 10, 255, true);
    assert_eq!(m3.d.iter().filter(|v| **v == 255).count(), 10000);
    figuras::rellenar(d.capa_mut(), &m, None, AZUL);
    assert_eq!(d.capa().px(0, 99), AZUL);
    assert_eq!(d.capa().px(60, 50), BLANCO);
}

#[test]
fn selecciones() {
    let r = |a, b, c, d| Mascara::rect(20, 20, Area::new(a, b, c, d));
    let mut d = Documento::nuevo(20, 20, None);
    d.seleccionar(r(0, 0, 10, 10), Combinar::Reemplazar);
    d.seleccionar(r(5, 5, 15, 15), Combinar::Sumar);
    d.seleccionar(r(0, 0, 5, 5), Combinar::Restar);
    let s = d.seleccion.clone().unwrap();
    assert_eq!(s.d.iter().filter(|v| **v > 0).count(), 100 + 100 - 25 - 25);
    d.invertir_seleccion();
    assert_eq!(d.seleccion.as_ref().unwrap().en(0, 0), 255);
    d.seleccionar(r(0, 0, 20, 20), Combinar::Restar);
    assert!(d.seleccion.is_none(), "una seleccion vacia equivale a no tener");
    // El contorno de un rectangulo son 4 tramos.
    let mut c = r(3, 4, 8, 9).contorno();
    c.sort();
    assert_eq!(c, vec![[3, 4, 3, 9], [3, 4, 8, 4], [3, 9, 8, 9], [8, 4, 8, 9]]);
    // El lazo cubre el area esperada.
    let l = Mascara::poligono(20, 20, &[[2.0, 2.0], [12.0, 2.0], [2.0, 12.0]]);
    let area: f32 = l.d.iter().map(|v| *v as f32 / 255.0).sum();
    assert!((area - 50.0).abs() < 1.0, "{area}");
    let e = Mascara::elipse(100, 100, Area::new(10, 10, 90, 90));
    let area: f32 = e.d.iter().map(|v| *v as f32 / 255.0).sum();
    assert!((area - 5026.5).abs() < 15.0, "{area}");
}

#[test]
fn desenfoque_conserva_y_coincide_con_la_gaussiana() {
    let n = 101;
    let mut v = vec![[0f32; 4]; n * n];
    v[50 * n + 50] = [1000.0; 4];
    filtros::gauss(&mut v, n, n, 5.0);
    let suma: f32 = v.iter().map(|p| p[0]).sum();
    assert!((suma - 1000.0).abs() < 1.0, "{suma}");
    let var: f32 = v.iter().enumerate().map(|(i, p)| p[0] * ((i % n) as f32 - 50.0).powi(2)).sum::<f32>() / suma;
    assert!((var.sqrt() - 5.0).abs() < 0.15, "sigma real {}", var.sqrt());
    // Un color liso no cambia, ni siquiera en los bordes.
    let d = Documento::nuevo(130, 70, Some([10, 200, 30, 255]));
    let mut c = d.capa().clone();
    Ajuste::Desenfoque { radio: 30.0, borde: Borde::Extender }.aplicar(&mut c, d.capa(), None);
    assert!(c.pixeles().iter().all(|p| *p == [10, 200, 30, 255]));
}

#[test]
fn ajustes_neutros_no_cambian_nada() {
    let pix: Vec<Px> = (0..100 * 100).map(|i| [(i * 7) as u8, (i * 13) as u8, (i / 40) as u8, 255]).collect();
    let base = Capa::desde_pixeles("a", 100, 100, &pix);
    let mut c = base.clone();
    for a in [
        Ajuste::BrilloContraste { brillo: 0.0, contraste: 0.0 },
        Ajuste::TonoSaturacion { tono: 0.0, saturacion: 0.0, luz: 0.0 },
        Ajuste::Pixelar { lado: 1 },
    ] {
        a.aplicar(&mut c, &base, None);
        let peor = c.pixeles().iter().zip(&pix).flat_map(|(a, b)| (0..4).map(|i| a[i].abs_diff(b[i]))).max();
        assert!(peor <= Some(1), "{a:?} {peor:?}");
    }
    let mut c2 = base.clone();
    Ajuste::Invertir.aplicar(&mut c, &base, None);
    Ajuste::Invertir.aplicar(&mut c2, &c, None);
    assert_eq!(c2.pixeles(), pix);
}

#[test]
fn pincel_difuminar_mezcla_el_borde() {
    let mut d = Documento::nuevo(100, 100, Some(BLANCO));
    figuras::rellenar(d.capa_mut(), &Mascara::rect(100, 100, Area::new(0, 0, 50, 100)), None, [0, 0, 0, 255]);
    let mut t = Trazo::nuevo(d.capa(), Tinta::Difuminar { sigma: 4.0 }, dura(30.0));
    t.hasta(d.capa_mut(), None, [50.0, 50.0]);
    let g = d.capa().px(50, 50)[0];
    assert!((100..=170).contains(&g), "{g}");
    assert_eq!(d.capa().px(50, 90), BLANCO);
}

#[test]
fn degradado() {
    let mut d = Documento::nuevo(100, 20, None);
    let base = d.capa().clone();
    let g = Degradado { desde: [0.0, 0.0], hasta: [100.0, 0.0], radial: false, c0: [0, 0, 0, 255], c1: BLANCO };
    figuras::degradado(d.capa_mut(), &base, None, g);
    assert!(d.capa().px(0, 5)[0] < 5 && d.capa().px(99, 5)[0] > 250);
    assert!(d.capa().px(50, 5)[0].abs_diff(128) < 3);
}

#[test]
fn flotante_mover_girar_escalar() {
    let mut d = Documento::nuevo(100, 100, Some(BLANCO));
    figuras::rellenar(d.capa_mut(), &Mascara::rect(100, 100, Area::new(10, 10, 20, 30)), None, ROJO);
    let original = d.capa().pixeles();
    d.seleccionar(Mascara::rect(100, 100, Area::new(10, 10, 20, 30)), Combinar::Reemplazar);
    let mut f = Flotante::levantar(&d).unwrap();
    f.dibujar(&mut d);
    assert_eq!(d.capa().pixeles(), original, "sin mover no cambia nada");
    f.centro[0] += 40.0;
    f.dibujar(&mut d);
    assert_eq!(d.capa().px(15, 15), NADA, "deja un hueco");
    assert_eq!(d.capa().px(55, 15), ROJO);
    assert_eq!(d.seleccion.as_ref().unwrap().caja(), Some(Area::new(50, 10, 60, 30)));
    f.angulo = std::f32::consts::FRAC_PI_2;
    f.dibujar(&mut d);
    assert_eq!(d.capa().px(46, 20), ROJO);
    assert_eq!(d.capa().px(55, 12), BLANCO);
    f.angulo = 0.0;
    let fijo = f.punto(-1.0, -1.0);
    f.estirar(1.0, 1.0, [70.0, 50.0], false);
    assert_eq!(f.escala, [2.0, 2.0]);
    let q = f.punto(-1.0, -1.0);
    assert!((q[0] - fijo[0]).abs() < 1e-3 && (q[1] - fijo[1]).abs() < 1e-3);
    f.dibujar(&mut d);
    assert_eq!(d.capa().px(68, 48), ROJO);
    assert_eq!((d.capa().px(50, 10), d.capa().px(69, 49)), (ROJO, ROJO), "bordes limpios al escalar");
    assert_eq!((d.capa().px(49, 10), d.capa().px(70, 49)), (BLANCO, BLANCO));
    // Sacarlo entero del lienzo y volver no pierde nada.
    let c = f.centro;
    f.centro = [-500.0, -500.0];
    f.dibujar(&mut d);
    f.centro = c;
    f.dibujar(&mut d);
    assert_eq!(d.capa().px(68, 48), ROJO);
}

#[test]
fn historial_y_comparacion_de_bloques() {
    let mut d = Documento::nuevo(256, 256, Some(BLANCO));
    let mut h = Historial::nuevo("Nueva", &d);
    let antes = d.clone();
    let mut t = Trazo::nuevo(d.capa(), Tinta::Color(ROJO), dura(10.0));
    t.hasta(d.capa_mut(), None, [32.0, 32.0]);
    let distintos: Vec<_> = (0..16).filter(|&i| !d.mismo_bloque(&antes, i)).collect();
    assert_eq!(distintos, vec![0], "solo cambia el bloque tocado");
    h.registrar("Pincel", &d);
    assert!(h.modificado());
    d.agregar_capa();
    assert!((0..16).all(|i| d.mismo_bloque(h.actual(), i)), "una capa vacia no cambia lo que se ve");
    h.registrar("Capa", &d);
    d = h.deshacer().unwrap();
    assert_eq!((d.capas.len(), d.capa().px(32, 32)), (1, ROJO));
    d = h.deshacer().unwrap();
    assert_eq!(d.capa().px(32, 32), BLANCO);
    assert!(h.deshacer().is_none() && !h.modificado());
    d = h.rehacer().unwrap();
    assert_eq!(d.capa().px(32, 32), ROJO);
    h.registrar("Otra", &d);
    assert!(h.rehacer().is_none());
    // Con limite minimo solo quedan los dos ultimos estados.
    h.limite = 0;
    h.registrar("Mas", &d);
    assert_eq!(h.pasos().len(), 2);
    assert!(h.deshacer().is_some());
}

#[test]
fn capas_y_geometria() {
    let mut d = Documento::nuevo(70, 40, Some(BLANCO));
    d.agregar_capa();
    let m = Mascara::rect(70, 40, Area::new(0, 0, 10, 5));
    figuras::rellenar(d.capa_mut(), &m, None, ROJO);
    d.capa_mut().opacidad = 128;
    let visto = d.componer().pixeles();
    assert_eq!(visto[0], [255, 127, 127, 255]);
    assert_eq!(d.color_en(0, 0), visto[0]);
    let mut f = d.clone();
    assert!(f.fusionar_abajo() && !f.fusionar_abajo());
    assert_eq!(f.componer().pixeles(), visto);
    let mut g = d.clone();
    g.girar_derecha();
    assert_eq!((g.w, g.h), (40, 70));
    assert_eq!(g.color_en(39, 0), visto[0]);
    assert_eq!(g.color_en(0, 0), BLANCO);
    g.girar_izquierda();
    assert_eq!(g.componer().pixeles(), visto);
    g.voltear(true);
    assert_eq!(g.color_en(69, 0), visto[0]);
    g.voltear(true);
    g.voltear(false);
    g.voltear(false);
    assert_eq!(g.componer().pixeles(), visto);
    g.redimensionar(140, 80, false);
    assert_eq!(g.color_en(19, 9), visto[0]);
    g.redimensionar(70, 40, true);
    assert_eq!((g.w, g.h), (70, 40));
    d.seleccionar(m, Combinar::Reemplazar);
    assert!(d.recortar_a_seleccion());
    assert_eq!((d.w, d.h, d.color_en(9, 4)), (10, 5, visto[0]));
}

#[test]
fn archivos() {
    let dir = std::env::temp_dir().join(format!("pintwea-prueba-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = Documento::nuevo(90, 70, Some(BLANCO));
    d.agregar_capa();
    figuras::rellenar(d.capa_mut(), &Mascara::rect(90, 70, Area::new(5, 5, 70, 60)), None, [200, 10, 10, 90]);
    d.capa_mut().mezcla = Mezcla::Multiplicar;
    d.capa_mut().opacidad = 200;
    d.capa_mut().nombre = "Tinta <&\"ñ\">".into();
    d.duplicar_capa();
    d.capa_mut().visible = false;
    d.activa = 1;
    let visto = d.componer().pixeles();
    let ora = dir.join("a.ora");
    archivo::guardar(&d, &ora).unwrap();
    let e = archivo::abrir(&ora).unwrap();
    assert_eq!((e.capas.len(), e.activa), (3, 1));
    for (a, b) in d.capas.iter().zip(&e.capas) {
        assert_eq!((&a.nombre, a.visible, a.opacidad, a.mezcla), (&b.nombre, b.visible, b.opacidad, b.mezcla));
        assert_eq!(a.pixeles(), b.pixeles());
    }
    for ext in ["png", "bmp", "webp", "jpg", "gif"] {
        let r = dir.join(format!("a.{ext}"));
        archivo::guardar(&d, &r).unwrap();
        let e = archivo::abrir(&r).unwrap_or_else(|x| panic!("{ext}: {x}"));
        assert_eq!((e.w, e.h), (90, 70));
        if ext == "png" || ext == "webp" {
            assert_eq!(e.componer().pixeles(), visto);
        }
    }
    assert!(archivo::guardar(&d, &dir.join("a.xyz")).is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6, "no quedan temporales");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn seleccion_compartida_no_se_copia() {
    let mut d = Documento::nuevo(10, 10, None);
    d.seleccionar(Mascara::nueva(10, 10, 255), Combinar::Reemplazar);
    let e = d.clone();
    assert!(Arc::ptr_eq(d.seleccion.as_ref().unwrap(), e.seleccion.as_ref().unwrap()));
}

fn vecinales() -> Vec<Ajuste> {
    let centro = [20.0, -10.0];
    vec![
        Ajuste::Movimiento { angulo: 30.0, distancia: 15.0, centrado: true, calidad: 5, borde: Borde::Extender },
        Ajuste::Radial { angulo: 40.0, centro, centrado: true, calidad: 5, borde: Borde::Extender },
        Ajuste::Zoom { cantidad: 60.0, centro, direccion: Direccion::Fuera, calidad: 5, borde: Borde::Extender },
        Ajuste::Lente { radio: 6.0, brillo: 0.0, lados: 0, giro: 0.0, calidad: 10, borde: Borde::Extender },
        Ajuste::Lente { radio: 6.0, brillo: 80.0, lados: 0, giro: 0.0, calidad: 10, borde: Borde::Extender },
        Ajuste::Lente { radio: 7.0, brillo: 40.0, lados: 5, giro: 30.0, calidad: 4, borde: Borde::Reflejar },
        Ajuste::Superficie { radio: 5.0, umbral: 30.0 },
        Ajuste::Fragmentos { cantidad: 5.0, distancia: 9.0, giro: 20.0 },
        Ajuste::Mediana { radio: 5.0, percentil: 50.0 },
        Ajuste::ReducirRuido { radio: 5.0, fuerza: 80.0 },
    ]
}

#[test]
fn desenfoques_no_tocan_un_color_liso_ni_salen_de_la_seleccion() {
    let liso = [40, 90, 200, 255];
    let d = Documento::nuevo(130, 90, Some(liso));
    let mut con_ruido = d.capa().clone();
    Ajuste::Ruido { intensidad: 60.0, saturacion: 100.0, cobertura: 100.0, semilla: 3 }.aplicar(
        &mut con_ruido,
        d.capa(),
        None,
    );
    let m = Mascara::rect(130, 90, Area::new(20, 20, 100, 70));
    for a in vecinales() {
        let mut c = d.capa().clone();
        a.aplicar(&mut c, d.capa(), None);
        let peor = c.pixeles().iter().flat_map(|p| (0..4).map(|i| p[i].abs_diff(liso[i]))).max().unwrap();
        assert!(peor <= 1, "{a:?} cambia un color liso en {peor}");
        a.aplicar(&mut c, &con_ruido, Some(&m));
        assert_eq!(c.px(5, 5), con_ruido.px(5, 5), "{a:?}");
        let n = (20..100).filter(|&x| c.px(x, 40) != con_ruido.px(x, 40)).count();
        assert!(n > 60, "{a:?} casi no hizo nada: {n}");
        // Transparente sigue transparente.
        let vacia = Capa::nueva("v", 130, 90);
        a.aplicar(&mut c, &vacia, None);
        assert!(c.pixeles().iter().all(|p| *p == NADA), "{a:?}");
    }
}

#[test]
fn cada_desenfoque_hace_lo_suyo() {
    // Un punto blanco sobre negro muestra la forma del desenfoque.
    let (w, h) = (101, 101);
    let mut pix = vec![[0, 0, 0, 255]; w * h];
    pix[50 * w + 50] = BLANCO;
    pix[50 * w + 80] = BLANCO;
    let base = Capa::desde_pixeles("p", w, h, &pix);
    let mut c = base.clone();
    let luz = |c: &Capa, x, y| c.px(x, y)[0];
    Ajuste::Movimiento { angulo: 0.0, distancia: 10.0, centrado: true, calidad: 5, borde: Borde::Extender }
        .aplicar(&mut c, &base, None);
    assert!(luz(&c, 46, 50) > 10 && luz(&c, 54, 50) > 10 && luz(&c, 50, 52) == 0);
    Ajuste::Movimiento { angulo: 90.0, distancia: 10.0, centrado: false, calidad: 5, borde: Borde::Extender }
        .aplicar(&mut c, &base, None);
    assert!(luz(&c, 50, 55) > 10 && luz(&c, 50, 45) == 0, "sin centrar va hacia un solo lado");
    Ajuste::Radial { angulo: 20.0, centro: [0.0, 0.0], centrado: true, calidad: 5, borde: Borde::Extender }
        .aplicar(&mut c, &base, None);
    assert_eq!(luz(&c, 50, 50), 255, "el centro no se mueve");
    assert!(luz(&c, 80, 53) > 5 && luz(&c, 77, 50) == 0, "gira sin acercarse");
    Ajuste::Zoom {
        cantidad: 50.0,
        centro: [0.0, 0.0],
        direccion: Direccion::Fuera,
        calidad: 5,
        borde: Borde::Extender,
    }
    .aplicar(&mut c, &base, None);
    assert!(luz(&c, 85, 50) > 5 && luz(&c, 80, 54) == 0, "se estira desde el centro");
    Ajuste::Lente { radio: 5.0, brillo: 0.0, lados: 0, giro: 0.0, calidad: 10, borde: Borde::Extender }
        .aplicar(&mut c, &base, None);
    let suma: u32 = c.extraer(Area::new(40, 40, 61, 61)).iter().map(|p| p[0] as u32).sum();
    assert!((200..=310).contains(&suma) && luz(&c, 50, 45) == luz(&c, 50, 50) && luz(&c, 54, 54) == 0, "{suma}");
    // La mediana borra el punto suelto y conserva los bordes.
    Ajuste::Mediana { radio: 2.0, percentil: 50.0 }.aplicar(&mut c, &base, None);
    assert_eq!(luz(&c, 50, 50), 0);
    Ajuste::Mediana { radio: 2.0, percentil: 100.0 }.aplicar(&mut c, &base, None);
    assert_eq!((luz(&c, 48, 52), luz(&c, 47, 50)), (255, 0));
    let mut d = Documento::nuevo(100, 40, Some([20, 20, 20, 255]));
    figuras::rellenar(d.capa_mut(), &Mascara::rect(100, 40, Area::new(50, 0, 100, 40)), None, [220, 220, 220, 255]);
    let base = d.capa().clone();
    Ajuste::Superficie { radio: 8.0, umbral: 15.0 }.aplicar(&mut c, &base, None);
    assert_eq!((luz(&c, 49, 20), luz(&c, 50, 20)), (20, 220), "respeta el borde");
}

#[test]
fn ruido_segun_sus_opciones() {
    let d = Documento::nuevo(200, 200, Some([128, 128, 128, 255]));
    let con = |intensidad, saturacion, cobertura, semilla| {
        let mut c = d.capa().clone();
        Ajuste::Ruido { intensidad, saturacion, cobertura, semilla }.aplicar(&mut c, d.capa(), None);
        c.pixeles()
    };
    let gris = con(40.0, 0.0, 100.0, 1);
    assert!(gris.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    let media = gris.iter().map(|p| p[0] as f64).sum::<f64>() / 40000.0;
    assert!((media - 128.0).abs() < 1.0, "{media}");
    assert!(con(40.0, 100.0, 100.0, 1).iter().any(|p| p[0].abs_diff(p[1]) > 20));
    let tocados = con(80.0, 0.0, 25.0, 1).iter().filter(|p| p[0] != 128).count() as f64 / 40000.0;
    assert!((tocados - 0.25).abs() < 0.03, "{tocados}");
    assert_eq!(con(40.0, 50.0, 100.0, 7), con(40.0, 50.0, 100.0, 7));
    assert_ne!(con(40.0, 50.0, 100.0, 7), con(40.0, 50.0, 100.0, 8));
    // Reducir el ruido deja la imagen mas pareja.
    let sucio = Capa::desde_pixeles("s", 200, 200, &gris);
    let mut limpio = sucio.clone();
    Ajuste::ReducirRuido { radio: 3.0, fuerza: 100.0 }.aplicar(&mut limpio, &sucio, None);
    let desvio = |v: &[Px]| v.iter().map(|p| (p[0] as f64 - 128.0).powi(2)).sum::<f64>().sqrt();
    assert!(desvio(&limpio.pixeles()) < desvio(&gris) * 0.5);
}

#[test]
fn iman_de_angulos_y_lineas() {
    let g = |a: f32| iman::angulo(a.to_radians()).to_degrees().round_ties_even();
    assert_eq!((g(86.5), g(93.5), g(-92.0), g(3.0), g(357.0)), (90.0, 90.0, -90.0, 0.0, 360.0));
    assert_eq!((g(46.5), g(133.5), g(85.0), g(48.0)), (45.0, 135.0, 85.0, 48.0));
    assert_eq!(iman::cercano(&[5.0, 25.0, 45.0], &iman::lineas(100), 8.0), Some((-5.0, 0.0)));
    assert_eq!(iman::cercano(&[9.0, 29.0], &iman::lineas(100), 8.0), None);
}

#[test]
fn iman_al_girar_deja_los_pixeles_exactos() {
    // Ancho y alto de distinta paridad y con transparencias.
    let (w, h) = (7usize, 4usize);
    let pix: Vec<Px> = (0..w * h).map(|i| [i as u8 * 9, 200 - i as u8, 77, 120 + i as u8]).collect();
    let mut d = Documento::nuevo(40, 30, None);
    let mut f = Flotante::pegar(&d, w, h, pix.clone(), 10, 10);
    for grados in [90.0f32, 180.0, 270.0, -90.0] {
        f.girar(grados.to_radians() + 1e-6);
        f.dibujar(&mut d);
        let [x, y] = f.limites().map(|e| e[0].round() as i32);
        for j in 0..h {
            for i in 0..w {
                let (a, b) = match grados as i32 {
                    90 => (h - 1 - j, i),
                    180 => (w - 1 - i, h - 1 - j),
                    _ => (j, w - 1 - i),
                };
                assert_eq!(d.capa().px(x + a as i32, y + b as i32), pix[j * w + i], "{grados} {i},{j}");
            }
        }
    }
    f.girar(std::f32::consts::TAU);
    assert_eq!(f.angulo, 0.0);
}

#[test]
fn iman_al_mover_y_estirar() {
    let d = Documento::nuevo(200, 100, None);
    let nueva = |x, y| Flotante::pegar(&d, 40, 20, vec![ROJO; 800], x, y);
    let mut f = nueva(5, 43);
    assert_eq!(iman::mover(&mut f, [200, 100], 8.0, [true; 2]), [Some(0.0), Some(50.0)]);
    assert_eq!(f.limites(), [[0.0, 40.0], [40.0, 60.0]]);
    // Un eje bloqueado no se toca.
    let mut f = nueva(5, 5);
    assert_eq!(iman::mover(&mut f, [200, 100], 8.0, [false, true]), [None, Some(0.0)]);
    // Proporcional: manda el borde mas cercano y la relacion no cambia.
    let mut f = nueva(20, 20);
    let guias = iman::estirar(&mut f, (1.0, 1.0), [196.0, 108.0], true, [200, 100], 8.0);
    assert_eq!(guias, [Some(200.0), None]);
    let [x, y] = f.limites();
    assert!((x[0] - 20.0).abs() < 1e-3 && (x[1] - 200.0).abs() < 1e-3 && (y[1] - 110.0).abs() < 1e-3);
    assert_eq!(f.escala[0], f.escala[1]);
    // Girada un cuarto, el tirador derecho de la imagen se mueve en vertical.
    let mut f = nueva(20, 20);
    f.girar(std::f32::consts::FRAC_PI_2);
    let t = f.punto(1.0, 0.0);
    let guias = iman::estirar(&mut f, (1.0, 0.0), [t[0] + 2.0, 97.0], false, [200, 100], 8.0);
    assert_eq!(guias, [None, Some(100.0)]);
    assert!((f.limites()[1][1] - 100.0).abs() < 1e-3);
}

#[test]
fn la_resolucion_se_guarda_y_se_lee() {
    let dir = std::env::temp_dir().join(format!("pintwea-ppp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = Documento::nuevo(5, 3, Some(ROJO));
    assert_eq!(d.ppp, 96.0);
    for ppp in [96.0, 300.0, 72.0] {
        d.ppp = ppp;
        for nombre in ["a.png", "a.jpg", "a.ora"] {
            let r = dir.join(nombre);
            archivo::guardar(&d, &r).unwrap();
            let l = archivo::abrir(&r).unwrap();
            assert_eq!((l.w, l.h, l.ppp), (5, 3, ppp), "{nombre}");
        }
    }
    assert_eq!(archivo::abrir(&dir.join("a.png")).unwrap().color_en(4, 2), ROJO);
    assert_eq!(archivo::medidas(&dir.join("a.png")), Some((5, 3)));
    std::fs::remove_dir_all(dir).unwrap();
}

fn con_borde(borde: Borde) -> [Ajuste; 5] {
    let centro = [0.0, 0.0];
    [
        Ajuste::Desenfoque { radio: 12.0, borde },
        Ajuste::Movimiento { angulo: 45.0, distancia: 20.0, centrado: true, calidad: 5, borde },
        Ajuste::Radial { angulo: 30.0, centro, centrado: true, calidad: 5, borde },
        Ajuste::Lente { radio: 8.0, brillo: 40.0, lados: 0, giro: 0.0, calidad: 10, borde },
        Ajuste::Zoom { cantidad: 80.0, centro, direccion: Direccion::Dentro, calidad: 5, borde },
    ]
}

#[test]
fn bordes_de_los_desenfoques() {
    let liso = [40, 90, 200, 255];
    let d = Documento::nuevo(80, 60, Some(liso));
    let mut c = d.capa().clone();
    let igual = |p: &Px| (0..4).all(|i| p[i].abs_diff(liso[i]) <= 1);
    for borde in [Borde::Extender, Borde::Reflejar] {
        for a in con_borde(borde) {
            a.aplicar(&mut c, d.capa(), None);
            assert!(c.pixeles().iter().all(igual), "{a:?}");
        }
    }
    for a in con_borde(Borde::Transparente) {
        a.aplicar(&mut c, d.capa(), None);
        let esquina = c.px(0, 0);
        assert!(esquina[3] < 230, "{a:?} {esquina:?}");
        // Sin halos oscuros: baja el alfa pero el color se mantiene.
        assert!(esquina[3] == 0 || (0..3).all(|i| esquina[i].abs_diff(liso[i]) <= 2), "{a:?} {esquina:?}");
    }
    // Reflejar se distingue de extender cuando hay algo cerca del borde.
    let pix: Vec<Px> = (0..80 * 60).map(|i| if i % 80 < 3 { BLANCO } else { [0, 0, 0, 255] }).collect();
    let base = Capa::desde_pixeles("p", 80, 60, &pix);
    let luz = |borde| {
        let mut c = base.clone();
        Ajuste::Desenfoque { radio: 12.0, borde }.aplicar(&mut c, &base, None);
        c.px(0, 30)[0]
    };
    assert!(luz(Borde::Extender) > luz(Borde::Reflejar) + 20);
}

#[test]
fn borde_transparente_del_gaussiano_es_simetrico() {
    // Una sola pasada no basta: lo que se derrama fuera tiene que poder volver.
    let d = Documento::nuevo(200, 9, Some(BLANCO));
    let mut c = d.capa().clone();
    Ajuste::Desenfoque { radio: 20.0, borde: Borde::Transparente }.aplicar(&mut c, d.capa(), None);
    let (a, medio) = (c.px(0, 4)[3], c.px(100, 4)[3]);
    let vertical = c.px(100, 0)[3];
    assert_eq!(c.px(0, 4), c.px(199, 4));
    assert!(medio > a && vertical <= medio, "{a} {medio}");
}

/// Cuantos pixeles cambian entre dos resultados del mismo ajuste sobre `base`.
fn distintos(base: &Capa, a: Ajuste, b: Ajuste) -> usize {
    let (mut x, mut y) = (base.clone(), base.clone());
    a.aplicar(&mut x, base, None);
    b.aplicar(&mut y, base, None);
    x.pixeles().iter().zip(y.pixeles()).filter(|(a, b)| (0..4).any(|i| a[i].abs_diff(b[i]) > 8)).count()
}

/// Rayas finas: cualquier diferencia de muestreo se nota.
fn rayas() -> Capa {
    let pix: Vec<Px> =
        (0..200 * 150).map(|i| if (i % 200 / 7 + i / 200 / 9) % 2 == 0 { ROJO } else { BLANCO }).collect();
    Capa::desde_pixeles("r", 200, 150, &pix)
}

#[test]
fn calidad_de_los_desenfoques_de_recorrido() {
    let base = rayas();
    let centro = [0.0, 0.0];
    let borde = Borde::Extender;
    let con: [&dyn Fn(u32) -> Ajuste; 3] = [
        &|calidad| Ajuste::Movimiento { angulo: 20.0, distancia: 80.0, centrado: true, calidad, borde },
        &|calidad| Ajuste::Radial { angulo: 60.0, centro, centrado: true, calidad, borde },
        &|calidad| Ajuste::Zoom {
            cantidad: 80.0,
            centro,
            direccion: Direccion::Fuera,
            calidad,
            borde: Borde::Extender,
        },
    ];
    for a in con {
        assert!(distintos(&base, a(1), a(10)) > 1000, "{:?}", a(1));
        // Las calidades altas ya casi coinciden.
        assert!(distintos(&base, a(5), a(10)) < distintos(&base, a(1), a(10)) / 4, "{:?}", a(5));
    }
}

#[test]
fn desenfoques_cancelados_no_escriben_el_resultado() {
    let base = rayas();
    let no = std::sync::atomic::AtomicBool::new(true);
    for a in vecinales() {
        let mut c = base.clone();
        a.aplicar_cancelable(&mut c, &base, None, &no);
        assert_eq!(c.pixeles(), base.pixeles(), "{a:?}");
    }
}

#[test]
fn sentido_del_radial_y_del_zoom() {
    let (w, h) = (101, 101);
    let mut pix = vec![[0, 0, 0, 255]; w * h];
    pix[50 * w + 80] = BLANCO;
    let base = Capa::desde_pixeles("p", w, h, &pix);
    let mut c = base.clone();
    let luz = |c: &Capa, x, y| c.px(x, y)[0];
    let centro = [0.0, 0.0];
    let borde = Borde::Extender;
    for centrado in [true, false] {
        Ajuste::Radial { angulo: 30.0, centro, centrado, calidad: 5, borde }.aplicar(&mut c, &base, None);
        let (arriba, abajo) = (luz(&c, 79, 45), luz(&c, 79, 55));
        assert!(if centrado { arriba > 5 && abajo > 5 } else { arriba.min(abajo) == 0 && arriba.max(abajo) > 5 });
    }
    for (direccion, fuera, dentro) in
        [(Direccion::Fuera, true, false), (Direccion::Dentro, false, true), (Direccion::Ambas, true, true)]
    {
        Ajuste::Zoom { cantidad: 60.0, centro, direccion, calidad: 5, borde }.aplicar(&mut c, &base, None);
        assert_eq!((luz(&c, 84, 50) > 3, luz(&c, 76, 50) > 3), (fuera, dentro), "{direccion:?}");
    }
}

#[test]
fn forma_giro_y_calidad_de_la_lente() {
    let (w, h) = (81, 81);
    let mut pix = vec![[0, 0, 0, 255]; w * h];
    pix[40 * w + 40] = BLANCO;
    let base = Capa::desde_pixeles("p", w, h, &pix);
    let lente =
        |lados, giro, calidad| Ajuste::Lente { radio: 8.0, brillo: 0.0, lados, giro, calidad, borde: Borde::Extender };
    // Un punto solo dibuja la forma del diafragma.
    let forma = |lados, giro, calidad| {
        let mut c = base.clone();
        lente(lados, giro, calidad).aplicar(&mut c, &base, None);
        move |dx: i32, dy: i32| c.px(40 + dx, 40 + dy)[0] > 0
    };
    let circulo = forma(0, 0.0, 10);
    assert!(circulo(8, 0) && circulo(0, -8) && !circulo(7, 7));
    let cuadrado = forma(4, 0.0, 10);
    assert!(cuadrado(5, 5) && cuadrado(-5, -5) && !cuadrado(7, 0) && !cuadrado(0, 7));
    let rombo = forma(4, 45.0, 10);
    assert!(rombo(8, 0) && rombo(0, 8) && !rombo(5, 5));
    let triangulo = forma(3, 0.0, 10);
    assert!(triangulo(0, -8) && !triangulo(0, 6) && triangulo(6, 3));
    let hexagono = forma(6, 0.0, 10);
    assert!(hexagono(8, 0) && !hexagono(0, 8) && hexagono(0, 7));
    let rayado = forma(0, 0.0, 3);
    assert!((-8..=8).filter(|&y| rayado(0, y)).count() < 8);
    assert!(distintos(&rayas(), lente(0, 0.0, 1), lente(0, 0.0, 10)) > 1000);
}

#[test]
fn se_explica_por_que_no_se_abre() {
    let error = |b: &[u8]| archivo::abrir_datos(b).err().unwrap();
    let casos: [(&[u8], &str); 14] = [
        (b"\0\0\0\x20ftypisom\0\0\x02\0", "Es un video"),
        (b"\0\0\0\x0CjP  \r\n", "Es una imagen JPEG 2000"),
        (b"\0\0\0\x20ftypcrx \0\0\0\0", "Es una imagen RAW"),
        (b"\x1A\x45\xDF\xA3\x01\0\0", "Es un video"),
        (b"RIFF\x10\0\0\0WAVEfmt ", "Es un archivo de audio"),
        (b"RIFF\x10\0\0\0AVI LIST", "Es un video"),
        (b"%PDF-1.7", "Es un documento PDF"),
        (b"gimp xcf v011", "Es una imagen XCF"),
        (b"8BPS\0\x01", "El archivo está dañado"),
        (b"<svg><g></svg>", "El dibujo SVG está dañado"),
        (b"<!DOCTYPE html><html><svg/></html>", "Es una página web"),
        ("lista de la compra: ñ".as_bytes(), "Es un archivo de texto"),
        (b"", "El archivo está vacío"),
        (b"\x81\x92\0\x01\xFE", "No se reconoce"),
    ];
    for (b, esperado) in casos {
        assert!(error(b).starts_with(esperado), "{esperado}: {}", error(b));
    }
    // Cortada a la mitad, y un archivo de capas roto.
    let dir = std::env::temp_dir().join(format!("pintwea-rotos-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for n in ["a.png", "a.jpg", "a.ora", "a.webp", "a.bmp", "a.gif", "a.tiff", "a.tga", "a.qoi", "a.ico"] {
        let r = dir.join(n);
        archivo::guardar(&Documento::nuevo(90, 90, Some(ROJO)), &r).unwrap();
        let b = std::fs::read(&r).unwrap();
        assert_eq!(archivo::abrir(&r).unwrap().color_en(40, 40)[3], 255, "{n}");
        // El decodificador de JPG completa lo que falta.
        if !matches!(n, "a.jpg" | "a.tga") {
            assert_eq!(error(&b[..b.len() * 2 / 3]), "El archivo está dañado o incompleto.", "{n}");
        }
    }
    let abrir = |r: &std::path::Path| archivo::abrir(r).err().unwrap();
    assert!(abrir(&dir).starts_with("Es una carpeta"));
    assert!(abrir(&dir.join("nada.png")).starts_with("No existe"));
    let e = archivo::guardar(&Documento::nuevo(2, 2, None), &dir.join("no/hay/a.png")).unwrap_err();
    assert!(e.starts_with("No existe"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agrandar_rellena_solo_un_fondo_opaco() {
    let mut d = Documento::nuevo(70, 40, Some(ROJO));
    d.agregar_capa();
    d.agrandar(100, 30, [1, 2, 3, 255]);
    assert_eq!((d.w, d.h), (100, 40), "solo crece");
    assert_eq!((d.color_en(69, 39), d.color_en(70, 0), d.color_en(99, 39)), (ROJO, [1, 2, 3, 255], [1, 2, 3, 255]));
    assert_eq!(d.capas[1].px(80, 5), NADA);
    let mut d = Documento::nuevo(10, 10, None);
    d.agrandar(20, 20, ROJO);
    assert_eq!(d.color_en(15, 15), NADA);
}
