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
