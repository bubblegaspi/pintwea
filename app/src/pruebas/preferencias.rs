//! La ventana de preferencias y lo que cambia cada una.
use super::*;
use crate::color::{Barras, Partes};
use crate::configuracion::{Preferencias, Seccion};
use crate::recordar::Ajustes;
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

#[test]
fn las_preferencias_se_guardan_y_lo_danado_se_ignora() {
    let otras = Preferencias {
        tema: Tema::Sistema,
        cuadricula: false,
        cuadricula_desde: 2400,
        color: Partes { barras: Barras::Hsv, paleta: false, recientes: false },
    };
    for pref in [Preferencias::default(), otras] {
        let a = Ajustes { pref, ..Default::default() };
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
    }
    let basura: String = Preferencias::default().lineas().iter().map(|(k, _)| format!("{k}=-7e9ñ\n")).collect();
    assert_eq!(Ajustes::de_texto(&basura).pref, Preferencias::default());
}
