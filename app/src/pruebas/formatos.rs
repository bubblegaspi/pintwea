//! Formatos de archivo y calidad de JPG.
use super::*;
use crate::jpg::Jpg;
use nucleo::archivo;

/// Una imagen con detalle, para que la calidad se note.
fn con_detalle(w: usize, h: usize) -> Documento {
    let mut d = Documento::nuevo(w, h, None);
    let px = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x * 255 / w) as u8, (y * 255 / h) as u8, if (x / 9 + y / 9) % 2 == 0 { 220 } else { 30 }, 255]
    };
    let v: Vec<_> = (0..w * h).map(px).collect();
    d.capas[0] = d.capas[0].con_pixeles(w, h, &v);
    d
}

fn esperar(t: &mut Harness<App>, listo: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        t.run_steps(1);
        if listo(t.state()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no termino a tiempo");
}

#[test]
fn elegir_calidad_de_jpg() {
    let dir = std::env::temp_dir().join(format!("calidad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("foto.jpg");
    let mut t = abrir(300, 200);
    t.state_mut().agregar("foto.jpg".into(), Some(ruta.clone()), con_detalle(900, 700));
    let ctx = t.ctx.clone();
    // La primera vez pregunta; cancelar no guarda.
    t.state_mut().guardar(&ctx, false);
    esperar(&mut t, |a| matches!(a.dialogo, Some(Dialogo::Jpg(_))));
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_none() && !ruta.exists());

    t.state_mut().guardar(&ctx, false);
    esperar(&mut t, |a| matches!(a.dialogo, Some(Dialogo::Jpg(_))));
    let listo = |q: u8| move |a: &App| matches!(&a.dialogo, Some(Dialogo::Jpg(j)) if j.peso_de(q).is_some());
    let peso = |a: &App, q: u8| match &a.dialogo {
        Some(Dialogo::Jpg(j)) => j.peso_de(q).unwrap(),
        _ => unreachable!(),
    };
    esperar(&mut t, listo(95));
    t.run_steps(3);
    captura(&mut t, "jpg-95");
    let alto = peso(t.state(), 95);
    if let Some(Dialogo::Jpg(j)) = &mut t.state_mut().dialogo {
        j.calidad = 10;
    }
    esperar(&mut t, listo(10));
    t.run_steps(3);
    captura(&mut t, "jpg-10");
    let bajo = peso(t.state(), 10);
    assert!(bajo * 3 < alto, "{bajo} {alto}");
    t.get_by_label("Guardar").click();
    esperar(&mut t, |a| a.pestanas[a.actual].calidad == Some(10));
    // Pesa justo lo que decia.
    assert_eq!(std::fs::metadata(&ruta).unwrap().len() as usize, bajo);

    // La siguiente ya no pregunta y mantiene la calidad.
    t.state_mut().p().editar("x", |d| {
        d.invertir_seleccion();
        true
    });
    assert!(t.state_mut().p().hist.modificado());
    t.state_mut().guardar(&ctx, false);
    esperar(&mut t, |a| !a.pestanas[a.actual].hist.modificado());
    assert!(t.state().dialogo.is_none());
    assert_eq!(std::fs::metadata(&ruta).unwrap().len() as usize, bajo);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn abrir_un_archivo_de_paint_net() {
    let ruta = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../nucleo/tests/muestras/a.pdn");
    let mut t = abrir(300, 200);
    let ctx = t.ctx.clone();
    t.state_mut().abrir(&ctx, ruta.clone());
    esperar(&mut t, |a| a.pestanas.iter().any(|p| p.nombre == "a.pdn"));
    t.run_steps(3);
    captura(&mut t, "pdn");
    assert_eq!(t.state_mut().p().doc.capas.len(), 2);
    // Mostrar una opacidad que no es un porcentaje entero no la cambia.
    assert_eq!(t.state_mut().p().doc.capas[1].opacidad, 161);
    assert!(!t.state_mut().p().hist.modificado());
    assert!(!archivo::se_guarda(&ruta), "se ofrece otro formato en vez de fallar");
}

#[test]
fn vista_previa_de_jpg_en_4k() {
    let d = con_detalle(3840, 2160);
    let t0 = std::time::Instant::now();
    let j = Jpg::nuevo(1, 1, d.clone(), "x.jpg".into(), 95);
    let t1 = std::time::Instant::now();
    let v = archivo::jpg(&archivo::sobre_blanco(&j.doc), d.w, d.h, 96.0, 95).unwrap();
    archivo::leer_jpg(&v).unwrap();
    println!("preparar {:?}, comprimir y leer {:?}", t1 - t0, t1.elapsed());
}

#[test]
fn la_extension_se_pone_sola() {
    use crate::elegir::{TIPOS, con_extension, tipo_de};
    let con = |r: &str, tipo: &str| {
        con_extension(std::path::Path::new(r), tipo_de(tipo).unwrap()).to_string_lossy().into_owned()
    };
    assert_eq!(con("/a/hola", "png"), "/a/hola.png");
    assert_eq!(con("/a/hola", "JPEG"), "/a/hola.jpg");
    // Si se escribe una que sirve, manda esa.
    assert_eq!(con("/a/hola.jpg", "png"), "/a/hola.jpg");
    assert_eq!(con("/a/hola.PNG", "ora"), "/a/hola.PNG");
    // Lo que no es una extension de imagen es parte del nombre.
    assert_eq!(con("/a/foto v1.2", "png"), "/a/foto v1.2.png");
    assert_eq!(con("/a/foto.", "png"), "/a/foto.png");
    // En estas no se puede guardar.
    assert_eq!(con("/a/foto.psd", "ora"), "/a/foto.ora");
    for t in TIPOS {
        assert!(t.extensiones.iter().all(|e| archivo::se_guarda(std::path::Path::new(&format!("a.{e}")))));
    }
}

#[test]
fn preguntar_antes_de_reemplazar() {
    use crate::app::Escritura;
    let dir = std::env::temp_dir().join(format!("reemplazar-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("hola.png");
    std::fs::write(&ruta, "antes").unwrap();
    let mut t = abrir(300, 200);
    let ctx = t.ctx.clone();
    for aceptar in [false, true] {
        let p = t.state_mut().p();
        let (id, paso, doc) = (p.id, p.hist.id(), p.doc.clone());
        let e = Escritura { id, paso, doc, ruta: ruta.clone(), calidad: None, ultima: 95, como: false };
        t.state_mut().dialogo = Some(Dialogo::Reemplazar(Box::new(e)));
        t.run_steps(3);
        captura(&mut t, "reemplazar");
        t.get_by_label(if aceptar { "Reemplazar" } else { "Cancelar" }).click();
        t.run_steps(3);
        assert!(t.state().dialogo.is_none());
        if !aceptar {
            assert_eq!(std::fs::read(&ruta).unwrap(), b"antes");
        }
    }
    esperar(&mut t, |a| a.pestanas[a.actual].ruta.is_some());
    assert_eq!(archivo::abrir(&ruta).unwrap().w, 300);
    // La proxima imagen propone el mismo formato; volver a guardar esta no lo cambia.
    assert_eq!(t.state().memoria.ajustes.formato.as_deref(), Some("png"));
    t.state_mut().memoria.ajustes.formato = Some("webp".into());
    t.state_mut().guardar(&ctx, false);
    t.state_mut().p().editar("x", |_| true);
    t.state_mut().guardar(&ctx, false);
    esperar(&mut t, |a| !a.pestanas[a.actual].hist.modificado());
    assert_eq!(t.state().memoria.ajustes.formato.as_deref(), Some("webp"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn guardar_varias_veces_seguidas_deja_lo_ultimo() {
    let dir = std::env::temp_dir().join(format!("seguidas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("a.png");
    let mut t = abrir(900, 700);
    let ctx = t.ctx.clone();
    t.state_mut().p().ruta = Some(ruta.clone());
    for vuelta in 0..10u8 {
        // Cada imagen pesa menos que la anterior: sin turnos, la ultima terminaria antes.
        for (n, detalle) in [(1, 9), (2, 3), (3, 1)] {
            let marca = [vuelta, n, 0, 255];
            let v: Vec<_> = (0..900 * 700)
                .map(|i| if i == 0 { marca } else { [(i * i % (detalle * 28)) as u8, 0, 0, 255] })
                .collect();
            t.state_mut().p().editar("x", |d| {
                d.capas[0] = d.capas[0].con_pixeles(900, 700, &v);
                true
            });
            t.state_mut().guardar(&ctx, false);
        }
        esperar(&mut t, |a| !a.pestanas[a.actual].hist.modificado());
        assert_eq!(archivo::abrir(&ruta).unwrap().color_en(0, 0), [vuelta, 3, 0, 255]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
