//! Tampon de clonar y figuras.
use super::*;

fn ctrl_clic(t: &mut Harness<App>, x: f32, y: f32) {
    arrastrar_con(t, &[(x, y)], PointerButton::Primary, Modifiers::COMMAND);
}

/// Imagen con un cuadrado rojo de 40..80 y la herramienta elegida con su tecla.
fn con_cuadrado() -> Harness<'static, App> {
    let mut t = abrir(400, 300);
    let d = &mut t.state_mut().p().doc;
    let base = d.capa().clone();
    d.capa_mut().aplicar(&base, nucleo::Area::new(40, 40, 80, 80), None, |_, _, _| ROJO);
    t.state_mut().p().registrar("Rellenar");
    tecla(&mut t, Modifiers::NONE, Key::L);
    assert_eq!(t.state().herramienta, H::Clonar);
    t.state_mut().op.diametro = 20.0;
    t.run_steps(2);
    t
}

#[test]
fn ctrl_clic_y_pintar_alineado() {
    let mut t = con_cuadrado();
    arrastrar(&mut t, &[(200.0, 100.0)]);
    assert_eq!(px(&t, 200, 100), BLANCO);
    t.get_by_label_contains("Primero elige de dónde copiar");
    let pasos = t.state_mut().p().hist.pasos().len();
    ctrl_clic(&mut t, 60.0, 60.0);
    assert_eq!(t.state_mut().p().hist.pasos().len(), pasos, "elegir el origen no pinta");
    assert_eq!(px(&t, 60, 60), ROJO);
    arrastrar(&mut t, &[(200.0, 100.0), (210.0, 100.0)]);
    assert_eq!(px(&t, 205, 100), ROJO);
    assert_eq!(t.state_mut().p().hist.pasos().last().unwrap().nombre, "Tampón de clonar");
    // Segundo trazo: la distancia se mantiene, asi que a 100 px mas abajo se copia blanco,
    // y a la izquierda del primero sigue saliendo el cuadrado.
    arrastrar(&mut t, &[(188.0, 100.0)]);
    assert_eq!(px(&t, 186, 100), ROJO);
    // El marcador acompana al pincel.
    let p = pos(&t, 300.0, 200.0);
    t.event(Event::PointerMoved(p));
    t.run_steps(2);
    let q = t.state_mut().p().punto_origen().unwrap();
    assert!((q[0] - 160.0).abs() < 1.5 && (q[1] - 160.0).abs() < 1.5, "{q:?}");
    captura(&mut t, "clonar");
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(px(&t, 205, 100), BLANCO);
}

#[test]
fn clonar_entre_capas() {
    let mut t = con_cuadrado();
    ctrl_clic(&mut t, 60.0, 60.0);
    orden(&mut t, Orden::CapaNueva);
    arrastrar(&mut t, &[(200.0, 100.0)]);
    assert_eq!(px(&t, 200, 100), ROJO);
    assert_eq!(t.state_mut().p().doc.capa().px(200, 100), ROJO, "en la capa activa");
    // Toda la imagen tambien sirve con la capa nueva activa al elegir.
    t.state_mut().op.clonar_todo = true;
    ctrl_clic(&mut t, 60.0, 60.0);
    arrastrar(&mut t, &[(300.0, 200.0)]);
    assert_eq!(px(&t, 300, 200), ROJO);
}

// ---- Figuras ----

use nucleo::formas::TipoFigura;

const AZUL: [u8; 4] = [0, 0, 255, 255];

fn figuras() -> Harness<'static, App> {
    let mut t = abrir(400, 300);
    tecla(&mut t, Modifiers::NONE, Key::O);
    tecla(&mut t, Modifiers::NONE, Key::O);
    assert_eq!(t.state().herramienta, H::Figuras);
    t.state_mut().op.diametro = 4.0;
    t.state_mut().primario.poner(ROJO);
    t.state_mut().secundario.poner(AZUL);
    t.run_steps(2);
    t
}

fn pasos(t: &mut Harness<App>) -> Vec<String> {
    t.state_mut().p().hist.pasos().iter().map(|p| p.nombre.clone()).collect()
}

#[test]
fn elegir_figura_y_dibujar() {
    let mut t = figuras();
    t.get_by_label("Figura: Rectángulo").click();
    t.run_steps(3);
    captura(&mut t, "figuras-selector");
    t.get_by_label("Estrella").click();
    t.run_steps(3);
    assert_eq!(t.state().op.figura, TipoFigura::Estrella);
    t.get_by_label("Borde y relleno").click();
    t.run_steps(2);
    arrastrar_con(&mut t, &[(100.0, 60.0), (300.0, 240.0)], PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(px(&t, 200, 160), AZUL, "relleno con el secundario");
    assert_eq!(pasos(&mut t).len(), 1, "todavia no esta fija");
    captura(&mut t, "figuras-ajustando");
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Estrella"]);
    assert_eq!(px(&t, 200, 160), AZUL);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(px(&t, 200, 160), BLANCO);
}

#[test]
fn ajustar_con_los_tiradores() {
    let mut t = figuras();
    (t.state_mut().op.con_borde, t.state_mut().op.con_relleno) = (false, true);
    arrastrar(&mut t, &[(100.0, 100.0), (180.0, 160.0)]);
    assert_eq!((px(&t, 140, 130), px(&t, 200, 130)), (ROJO, BLANCO));
    // Mover desde dentro.
    arrastrar(&mut t, &[(140.0, 130.0), (240.0, 130.0)]);
    assert_eq!((px(&t, 140, 130), px(&t, 240, 130)), (BLANCO, ROJO));
    // Estirar el lado derecho (280) sin mover el izquierdo (200).
    arrastrar(&mut t, &[(280.0, 130.0), (330.0, 150.0)]);
    assert_eq!((px(&t, 329, 130), px(&t, 331, 130), px(&t, 200, 130), px(&t, 199, 130)), (ROJO, BLANCO, ROJO, BLANCO));
    // Girar un cuarto desde el tirador de arriba: centro en 265,130.
    let arriba = pos(&t, 265.0, 100.0) - vec2(0.0, 24.0);
    let destino = pos(&t, 330.0, 131.0);
    t.event(Event::PointerMoved(arriba));
    t.step();
    boton(&mut t, arriba, PointerButton::Primary, true, Modifiers::NONE);
    t.event(Event::PointerMoved(destino));
    t.step();
    boton(&mut t, destino, PointerButton::Primary, false, Modifiers::NONE);
    t.step();
    assert_eq!((px(&t, 265, 70), px(&t, 320, 130)), (ROJO, BLANCO), "el iman deja 90 grados justos");
    // Flechas: un pixel.
    tecla(&mut t, Modifiers::NONE, Key::ArrowDown);
    assert_eq!(px(&t, 265, 195), ROJO);
    assert_eq!(pasos(&mut t).len(), 1);
}

#[test]
fn colores_y_opciones_en_vivo_escape_y_deshacer() {
    let mut t = figuras();
    arrastrar(&mut t, &[(100.0, 100.0), (300.0, 200.0)]);
    assert_eq!((px(&t, 100, 150), px(&t, 200, 150)), (ROJO, BLANCO));
    tecla(&mut t, Modifiers::NONE, Key::X);
    assert_eq!(px(&t, 100, 150), AZUL);
    t.get_by_label("Relleno").click();
    t.run_steps(2);
    assert_eq!(px(&t, 200, 150), AZUL);
    t.state_mut().op.figura = TipoFigura::Elipse;
    t.run_steps(2);
    assert_eq!((px(&t, 101, 101), px(&t, 200, 150)), (BLANCO, AZUL));
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(px(&t, 200, 150), BLANCO);
    assert_eq!(pasos(&mut t).len(), 1);
    // Deshacer quita la que esta sin fijar, no el paso anterior.
    arrastrar(&mut t, &[(20.0, 20.0), (60.0, 60.0)]);
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    arrastrar(&mut t, &[(200.0, 100.0), (300.0, 200.0)]);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!((px(&t, 250, 150), px(&t, 40, 40)), (BLANCO, AZUL));
    // Un clic suelto no deja figura ni paso.
    arrastrar(&mut t, &[(350.0, 50.0), (350.0, 50.0)]);
    assert!(!t.state_mut().p().ajustando());
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Elipse"]);
}

#[test]
fn se_fija_al_hacer_otra_cosa() {
    let mut t = figuras();
    let una = |t: &mut Harness<App>, x: f32| arrastrar(t, &[(x, 100.0), (x + 40.0, 140.0)]);
    // Empezar otra.
    una(&mut t, 20.0);
    una(&mut t, 100.0);
    assert_eq!(pasos(&mut t).len(), 2);
    // Cambiar de herramienta.
    tecla(&mut t, Modifiers::NONE, Key::B);
    assert_eq!(pasos(&mut t).len(), 3);
    assert!(!t.state_mut().p().ajustando());
    // Cambiar de capa o crear una.
    tecla(&mut t, Modifiers::NONE, Key::O);
    tecla(&mut t, Modifiers::NONE, Key::O);
    una(&mut t, 180.0);
    t.get_by_label("Capa nueva").click();
    t.run_steps(3);
    assert_eq!(pasos(&mut t)[3..], ["Rectángulo", "Capa nueva"]);
    assert_eq!(t.state_mut().p().doc.capas[0].px(180, 120), ROJO);
    // Otra pestana.
    una(&mut t, 260.0);
    t.state_mut().agregar("otra".into(), None, Documento::nuevo(100, 100, None));
    t.run_steps(3);
    assert!(!t.state().pestanas[0].ajustando());
    assert_eq!(t.state().pestanas[0].hist.pasos().len(), 6);
    // Cerrar pregunta, porque la figura cuenta como cambio.
    t.state_mut().actual = 1;
    tecla(&mut t, Modifiers::NONE, Key::O);
    t.run_steps(2);
    arrastrar(&mut t, &[(10.0, 10.0), (60.0, 60.0)]);
    orden(&mut t, Orden::Cerrar);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Cerrar(_))));
}

#[test]
fn figura_con_seleccion() {
    let mut t = figuras();
    t.state_mut().herramienta = H::SelRect;
    arrastrar(&mut t, &[(0.0, 0.0), (200.0, 300.0)]);
    t.state_mut().herramienta = H::Figuras;
    (t.state_mut().op.con_borde, t.state_mut().op.con_relleno) = (false, true);
    arrastrar(&mut t, &[(100.0, 100.0), (300.0, 200.0)]);
    assert_eq!((px(&t, 150, 150), px(&t, 250, 150)), (ROJO, BLANCO));
}

#[test]
fn galeria_de_figuras() {
    if std::env::var("CAPTURAS").is_err() {
        return;
    }
    let mut t = abrir(900, 600);
    t.state_mut().herramienta = H::Figuras;
    t.state_mut().primario.poner([20, 60, 120, 255]);
    t.state_mut().secundario.poner([255, 200, 90, 255]);
    let a = t.state_mut();
    (a.op.con_borde, a.op.con_relleno, a.op.diametro, a.op.radio) = (true, true, 5.0, 24.0);
    for (i, tipo) in TipoFigura::TODAS.into_iter().enumerate() {
        tecla(&mut t, Modifiers::NONE, Key::Enter);
        t.state_mut().op.figura = tipo;
        let (x, y) = ((i % 4) as f32 * 220.0 + 40.0, (i / 4) as f32 * 145.0 + 30.0);
        arrastrar(&mut t, &[(x, y), (x + 160.0, y + 110.0)]);
    }
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    captura(&mut t, "figuras-todas");
    t.state_mut().op.figura = TipoFigura::Bocadillo;
    t.run_steps(1);
    arrastrar(&mut t, &[(200.0, 120.0), (700.0, 460.0)]);
    captura(&mut t, "figuras-grande");
}

fn linea() -> Harness<'static, App> {
    let mut t = figuras();
    tecla(&mut t, Modifiers::NONE, Key::O);
    assert_eq!(t.state().herramienta, H::Linea);
    t
}

fn elegir_lista(t: &mut Harness<App>, lista: &str, opcion: &str) {
    t.get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, lista).click();
    t.run_steps(3);
    t.get_by_label(opcion).click();
    t.run_steps(3);
}

#[test]
fn linea_con_curva_y_puntas() {
    let mut t = linea();
    arrastrar(&mut t, &[(50.0, 150.0), (350.0, 150.0)]);
    assert_eq!((px(&t, 200, 150), px(&t, 200, 120)), (ROJO, BLANCO));
    assert_eq!(pasos(&mut t).len(), 1);
    // Los puntos del medio la curvan.
    arrastrar(&mut t, &[(150.0, 150.0), (150.0, 60.0)]);
    arrastrar(&mut t, &[(250.0, 150.0), (250.0, 60.0)]);
    assert_eq!((px(&t, 200, 150), px(&t, 150, 60)), (BLANCO, ROJO));
    captura(&mut t, "linea-curva");
    // El extremo se mueve sin deshacer la curva.
    arrastrar(&mut t, &[(350.0, 150.0), (350.0, 200.0)]);
    assert_eq!((px(&t, 150, 60), px(&t, 350, 199)), (ROJO, ROJO));
    // Puntas y rayas en vivo.
    let rojos = |t: &mut Harness<App>| t.state_mut().p().doc.capa().pixeles().iter().filter(|p| **p == ROJO).count();
    let liso = rojos(&mut t);
    elegir_lista(&mut t, "Fin", "Flecha");
    assert!(rojos(&mut t) > liso, "la punta agrega color");
    elegir_lista(&mut t, "Trazo", "Rayas");
    assert!(rojos(&mut t) < liso * 8 / 10);
    captura(&mut t, "linea-rayas");
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Línea"]);
    assert!(rojos(&mut t) > liso / 3, "queda fija en la capa");
}

#[test]
fn linea_con_mayus_opacidad_y_escape() {
    let mut t = linea();
    t.state_mut().op.opacidad = 50.0;
    arrastrar_con(&mut t, &[(50.0, 50.0), (250.0, 56.0)], PointerButton::Primary, Modifiers::SHIFT);
    let c = px(&t, 150, 50);
    assert!(c[0] == 255 && c[1].abs_diff(127) < 3, "horizontal y a media opacidad: {c:?}");
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!((px(&t, 150, 50), pasos(&mut t).len()), (BLANCO, 1));
    // Arrastrando la linea entre los puntos, se mueve entera.
    arrastrar(&mut t, &[(50.0, 100.0), (350.0, 100.0)]);
    arrastrar(&mut t, &[(200.0, 100.0), (200.0, 180.0)]);
    assert_eq!((px(&t, 200, 100), px(&t, 60, 100)), (BLANCO, BLANCO));
    assert_ne!(px(&t, 60, 180), BLANCO);
}
