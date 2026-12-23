//! La ventana de preferencias y lo que cambia cada una.
use super::*;
use crate::color::{Barras, Partes};
use crate::configuracion::{Preferencias, Seccion};
use crate::inicio::Inicio;
use crate::recordar::{Ajustes, Carpetas};
use crate::recuperar::Plazos;
use crate::tema::Tema;
use eframe::egui::Role;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

fn pref<'a>(t: &'a mut Harness<App>) -> &'a mut Preferencias {
    &mut t.state_mut().memoria.ajustes.pref
}

fn abrir_en(t: &mut Harness<App>, s: Seccion) {
    if t.state().dialogo.is_none() {
        orden(t, Orden::Preferencias);
    }
    pulsar(t, s.nombre());
}

fn pulsar(t: &mut Harness<App>, n: &str) {
    t.get_by_role_and_label(Role::Button, n).click();
    t.run_steps(4);
}

/// Elige en una lista desplegable.
fn elegir(t: &mut Harness<App>, lista: &str, opcion: &str) {
    t.get_by_role_and_label(Role::ComboBox, lista).click();
    t.run_steps(4);
    pulsar(t, opcion);
}

fn claro(t: &Harness<App>) -> bool {
    !t.ctx.global_style().visuals.dark_mode
}

#[test]
fn se_ve_en_el_acto_y_cancelar_lo_deja_como_estaba() {
    let mut t = abrir(300, 200);
    tecla(&mut t, Modifiers::COMMAND, Key::Comma);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Preferencias(_))));
    elegir(&mut t, "Tema", "Claro");
    assert!(claro(&t));
    pulsar(&mut t, "Cancelar");
    assert!(t.state().dialogo.is_none() && !claro(&t));

    orden(&mut t, Orden::Preferencias);
    elegir(&mut t, "Tema", "Claro");
    pulsar(&mut t, "Aceptar");
    assert!(t.state().dialogo.is_none() && claro(&t));

    // Restablecer tambien se puede deshacer con «Cancelar».
    orden(&mut t, Orden::Preferencias);
    pulsar(&mut t, "Restablecer todo");
    assert!(*pref(&mut t) == Preferencias::default() && !claro(&t));
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_none() && claro(&t));

    // Escape con la lista abierta cierra la lista y no la ventana.
    orden(&mut t, Orden::Preferencias);
    t.get_by_role_and_label(Role::ComboBox, "Tema").click();
    t.run_steps(4);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_some());
}

#[test]
fn cada_seccion_entra_entera() {
    let mut t = abrir(300, 200);
    for (w, h) in [(1280.0, 800.0), (760.0, 480.0)] {
        t.set_size(vec2(w, h));
        t.run_steps(3);
        for tema in [Tema::Claro, Tema::Oscuro] {
            pref(&mut t).tema = tema;
            for s in Seccion::TODAS {
                abrir_en(&mut t, s);
                captura(&mut t, &format!("pref-{}-{}-{w}", s.nombre(), tema.clave()));
                let (titulo, boton) = (t.get_by_label("Preferencias").rect(), t.get_by_label("Aceptar").rect());
                assert!(titulo.top() > 0.0 && boton.bottom() < h, "{s:?} en {w}x{h}");
            }
            pulsar(&mut t, "Aceptar");
        }
    }
}

#[test]
fn el_tema_sigue_al_sistema() {
    let mut t = abrir(300, 200);
    let sistema = Arc::new(AtomicBool::new(true));
    t.state_mut().tema.sistema = Some(sistema.clone());
    pref(&mut t).tema = Tema::Sistema;
    t.run_steps(2);
    assert!(claro(&t));
    sistema.store(false, Relaxed);
    t.run_steps(2);
    assert!(!claro(&t));
    // Elegido uno fijo, el sistema ya no manda.
    pref(&mut t).tema = Tema::MuyOscuro;
    sistema.store(true, Relaxed);
    t.run_steps(2);
    assert!(!claro(&t));
}

#[test]
fn cuadricula_segun_el_zoom_y_desde_el_menu() {
    let mut t = abrir(300, 200);
    // Hay lineas si en el centro no es todo del blanco de la imagen.
    let lineas = |t: &mut Harness<App>, zoom: f32| {
        t.state_mut().p().vista.poner_zoom(zoom, None);
        t.run_steps(3);
        let c = pos(t, 150.0, 100.0);
        let img = t.render().unwrap();
        (0..80).any(|d| img.get_pixel(c.x as u32 + d, c.y as u32 + 3).0[0] < 250)
    };
    assert!(!lineas(&mut t, 8.0) && lineas(&mut t, 12.0) && lineas(&mut t, 32.0));
    abrir_en(&mut t, Seccion::Lienzo);
    t.get_by_role_and_label(Role::SpinButton, "Mostrarla desde un zoom de").click();
    t.run_steps(2);
    tecla(&mut t, Modifiers::COMMAND, Key::A);
    t.event(Event::Text("600".into()));
    t.run_steps(2);
    pulsar(&mut t, "Aceptar");
    assert_eq!(pref(&mut t).cuadricula_desde, 600);
    assert!(!lineas(&mut t, 5.0) && lineas(&mut t, 8.0));
    captura(&mut t, "cuadricula");
    pulsar(&mut t, "Ver");
    t.get_by_label("Cuadrícula de píxeles").click();
    t.run_steps(3);
    assert!(!pref(&mut t).cuadricula && !lineas(&mut t, 32.0));
}

#[test]
fn el_panel_de_color_muestra_lo_elegido_y_todo_entra() {
    let mut t = abrir(300, 200);
    arrastrar(&mut t, &[(50.0, 50.0), (100.0, 50.0)]);
    let hay = |t: &Harness<App>, n: &'static str| t.query_all_by_label(n).count() > 0;
    for barras in Barras::TODAS {
        for (paleta, recientes) in [(true, true), (false, true), (true, false), (false, false)] {
            pref(&mut t).color = Partes { barras, paleta, recientes };
            t.run_steps(4);
            let siempre = barras != Barras::Boton;
            assert_eq!(hay(&t, "Más"), !siempre, "{barras:?}");
            assert_eq!(hay(&t, "Rojo"), matches!(barras, Barras::Rgb | Barras::Ambas), "{barras:?}");
            assert_eq!(hay(&t, "Tono"), matches!(barras, Barras::Hsv | Barras::Ambas), "{barras:?}");
            assert_eq!((hay(&t, "Opacidad del color"), hay(&t, "#")), (siempre, siempre), "{barras:?}");
            assert_eq!((hay(&t, "Paleta"), hay(&t, "Recientes")), (paleta, recientes));
            captura(&mut t, &format!("color-{}-{paleta}-{recientes}", barras.clave()));
            // Lo ultimo del panel queda por encima del de capas, sin tener que desplazarse.
            let fin = t.get_all_by_label("Capas").map(|n| n.rect().top()).fold(0.0, f32::max);
            for n in ["Recientes", "Paleta", "Opacidad del color", "Rueda de color"] {
                if let Some(n) = t.query_by_label(n) {
                    // Con las seis barras y la ventana baja, los recientes piden desplazarse, como con «Más».
                    assert!(n.rect().bottom() < fin || barras == Barras::Ambas, "{barras:?} {paleta} {recientes}");
                }
            }
        }
    }
    // Desde la ventana, y cancelar devuelve tambien el alto del panel.
    pref(&mut t).color = Partes::default();
    t.state_mut().memoria.ajustes.alto_color = Some(300.0);
    abrir_en(&mut t, Seccion::Color);
    elegir(&mut t, "Barras de color", "Siempre RGB");
    assert!(hay(&t, "Rojo") && !hay(&t, "Tono") && t.state().memoria.ajustes.alto_color.is_none());
    captura(&mut t, "pref-color-elegido");
    pulsar(&mut t, "Cancelar");
    assert!(!hay(&t, "Rojo") && t.state().memoria.ajustes.alto_color == Some(300.0));
}

/// Abre la app como la de verdad, con esos ajustes en el disco.
fn arrancar(nombre: &str, ajustes: &str, ultima: Option<&str>) -> (Harness<'static, App>, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("pintwea-pref-{nombre}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&d);
    let c = Carpetas::en(&d);
    std::fs::create_dir_all(&c.config).unwrap();
    std::fs::write(c.config.join("ajustes"), ajustes).unwrap();
    let foto = d.join("ultima.png");
    nucleo::archivo::guardar(&Documento::nuevo(70, 40, Some(ROJO)), &foto).unwrap();
    if let Some(u) = ultima {
        std::fs::write(c.config.join("recientes"), format!("{}\n", d.join(u).display())).unwrap();
    }
    let mut t = Harness::builder().with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut a = App::nueva(&cc.egui_ctx, vec![]);
        a.pestanas.clear();
        a.activar_memoria(&cc.egui_ctx, Some(c), Plazos::default());
        a.empezar(&cc.egui_ctx, vec![]);
        a
    });
    for _ in 0..60 {
        t.step();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    (t, d)
}

fn medidas(t: &mut Harness<App>) -> (usize, [usize; 2], [u8; 4]) {
    let a = t.state();
    let d = &a.pestanas[a.actual].doc;
    (a.pestanas.len(), [d.w, d.h], d.color_en(1, 1))
}

#[test]
fn empezar_con_un_lienzo_o_con_la_ultima() {
    let lienzo = "lienzo_ancho=640\nlienzo_alto=480\nlienzo_transparente=true\n";
    let (mut t, d) = arrancar("lienzo", lienzo, None);
    assert_eq!(medidas(&mut t), (1, [640, 480], [0; 4]));
    // Es tambien lo que propone «Imagen nueva», y lo que queda al cerrar la ultima.
    orden(&mut t, Orden::Nuevo);
    assert_eq!(nueva(&t).m.px, [640, 480]);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    orden(&mut t, Orden::Cerrar);
    assert_eq!(medidas(&mut t), (1, [640, 480], [0; 4]));
    std::fs::remove_dir_all(d).unwrap();

    let (mut t, d) = arrancar("ultima", "inicio=ultima\n", Some("ultima.png"));
    assert_eq!(medidas(&mut t), (1, [70, 40], ROJO));
    std::fs::remove_dir_all(d).unwrap();
    // Si ya no esta, un lienzo en blanco y sin quejas.
    let (mut t, d) = arrancar("perdida", "inicio=ultima\n", Some("no-esta.png"));
    assert_eq!(medidas(&mut t), (1, [1280, 720], BLANCO));
    assert!(t.state().dialogo.is_none());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn sin_ninguna_imagen() {
    let (mut t, d) = arrancar("nada", "inicio=nada\n", None);
    let vacia = |t: &Harness<App>| t.state().sin_imagen && t.query_by_label("No hay ninguna imagen abierta").is_some();
    assert!(vacia(&t));
    captura(&mut t, "sin-imagen");
    // Ni los atajos ni el mouse tocan la que no se ve.
    for (m, k) in [(Modifiers::COMMAND, Key::A), (Modifiers::NONE, Key::Delete), (Modifiers::COMMAND, Key::S)] {
        tecla(&mut t, m, k);
    }
    for h in H::TODAS {
        t.state_mut().herramienta = h;
        t.run_steps(2);
        arrastrar(&mut t, &[(50.0, 50.0), (150.0, 150.0)]);
        tecla(&mut t, Modifiers::NONE, Key::Enter);
        tecla(&mut t, Modifiers::NONE, Key::Escape);
    }
    assert!(vacia(&t) && t.state_mut().p().hist.pasos().len() == 1 && t.state().dialogo.is_none());
    for m in ["Archivo", "Editar", "Capas"] {
        pulsar(&mut t, m);
        captura(&mut t, &format!("sin-imagen-{m}"));
        tecla(&mut t, Modifiers::NONE, Key::Escape);
    }
    // Lo que se crea, se pega o se abre reemplaza al vacio, y al cerrarlo vuelve.
    pulsar(&mut t, "Crear una…");
    captura(&mut t, "sin-imagen-nueva");
    pulsar(&mut t, "Crear");
    assert_eq!(medidas(&mut t), (1, [1280, 720], BLANCO));
    assert!(!t.state().sin_imagen);
    orden(&mut t, Orden::Cerrar);
    assert!(vacia(&t));
    t.state_mut().copiado = Some((5, 4, vec![ROJO; 20]));
    orden(&mut t, Orden::Pegar);
    assert_eq!(medidas(&mut t), (1, [5, 4], ROJO));
    orden(&mut t, Orden::Cerrar);
    let ctx = t.ctx.clone();
    t.state_mut().abrir(&ctx, d.join("ultima.png"));
    for _ in 0..200 {
        t.step();
        std::thread::sleep(std::time::Duration::from_millis(3));
        if !t.state().sin_imagen {
            break;
        }
    }
    assert_eq!(medidas(&mut t), (1, [70, 40], ROJO));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn las_preferencias_se_guardan_y_lo_danado_se_ignora() {
    let otras = Preferencias {
        tema: Tema::Sistema,
        cuadricula: false,
        cuadricula_desde: 2400,
        color: Partes { barras: Barras::Hsv, paleta: false, recientes: false },
        inicio: Inicio::Nada,
        lienzo: [64, 4000],
        transparente: true,
    };
    for pref in [Preferencias::default(), otras] {
        let a = Ajustes { pref, ..Default::default() };
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
    }
    let basura: String = Preferencias::default().lineas().iter().map(|(k, _)| format!("{k}=-7e9ñ\n")).collect();
    assert_eq!(Ajustes::de_texto(&basura).pref, Preferencias::default());
}
