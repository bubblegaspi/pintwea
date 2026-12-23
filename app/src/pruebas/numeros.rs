//! Cajitas de pixeles: flechas, rueda y tamanos sin el tope de antes.
use super::*;
use crate::numero::MAX_PX;
use eframe::egui::{MouseWheelSource, MouseWheelUnit, Role, TouchPhase};

fn caja(t: &Harness<App>, nombre: &str) -> Pos2 {
    t.get_by_role_and_label(Role::SpinButton, nombre).rect().center()
}

fn rueda(t: &mut Harness<App>, p: Pos2, unit: MouseWheelUnit, y: f32, m: Modifiers) {
    t.event(Event::PointerMoved(p));
    t.run_steps(2);
    let (source, phase) = (MouseWheelSource::Wheel, TouchPhase::Move);
    t.event(Event::MouseWheel { unit, source, delta: vec2(0.0, y), phase, modifiers: m });
    t.run_steps(2);
}

#[test]
fn flechas_y_rueda_en_el_tamano() {
    let mut t = abrir(400, 300);
    for h in [H::Pincel, H::Borrador, H::Difuminar, H::Clonar, H::Linea, H::Figuras] {
        t.state_mut().herramienta = h;
        t.state_mut().op.diametro = 498.0;
        t.run_steps(2);
        let nombre = if matches!(h, H::Linea | H::Figuras) { "Grosor" } else { "Tamaño" };
        let p = caja(&t, nombre);
        t.get_by_role_and_label(Role::SpinButton, nombre).click();
        t.run_steps(2);
        let d = |t: &Harness<App>| t.state().op.diametro;
        for (m, k, v) in [
            (Modifiers::NONE, Key::ArrowUp, 499.0),
            (Modifiers::COMMAND, Key::ArrowUp, 509.0),
            (Modifiers::NONE, Key::ArrowDown, 508.0),
            (Modifiers::COMMAND, Key::ArrowDown, 498.0),
        ] {
            tecla(&mut t, m, k);
            assert_eq!(d(&t), v, "{h:?} {k:?}");
        }
        tecla(&mut t, Modifiers::NONE, Key::Enter);
        rueda(&mut t, p, MouseWheelUnit::Line, 1.0, Modifiers::NONE);
        assert_eq!(d(&t), 499.0);
        rueda(&mut t, p, MouseWheelUnit::Line, -1.0, Modifiers::COMMAND);
        assert_eq!(d(&t), 489.0);
        // Media vuelta de una rueda fina no cambia nada hasta completar el paso.
        rueda(&mut t, p, MouseWheelUnit::Line, 0.5, Modifiers::NONE);
        assert_eq!(d(&t), 489.0);
        rueda(&mut t, p, MouseWheelUnit::Line, 0.5, Modifiers::NONE);
        assert_eq!(d(&t), 490.0);
        rueda(&mut t, p, MouseWheelUnit::Point, 48.0, Modifiers::NONE);
        assert_eq!(d(&t), 492.0);
    }
    // Fuera de la cajita, la rueda no toca el tamano.
    let p = pos(&t, 200.0, 150.0);
    rueda(&mut t, p, MouseWheelUnit::Line, 1.0, Modifiers::NONE);
    assert_eq!(t.state().op.diametro, 492.0);
}

#[test]
fn escribir_un_tamano_enorme_y_pintar() {
    let mut t = abrir(400, 300);
    t.get_by_role_and_label(Role::SpinButton, "Tamaño").click();
    t.run_steps(2);
    t.event(Event::Text("4000".into()));
    t.run_steps(2);
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    assert_eq!(t.state().op.diametro, 4000.0);
    captura(&mut t, "tamano-enorme");
    t.state_mut().op.dureza = 100.0;
    arrastrar(&mut t, &[(200.0, 150.0), (210.0, 150.0)]);
    assert_eq!((px(&t, 0, 0), px(&t, 399, 299)), (NEGRO, NEGRO));
    // Ni las flechas ni los corchetes pasan de lo que entra en 16 bits, ni bajan de 1.
    t.state_mut().op.diametro = MAX_PX - 3.0;
    tecla(&mut t, Modifiers::NONE, Key::CloseBracket);
    assert_eq!(t.state().op.diametro, MAX_PX);
    let p = caja(&t, "Tamaño");
    rueda(&mut t, p, MouseWheelUnit::Line, 1.0, Modifiers::COMMAND);
    assert_eq!(t.state().op.diametro, MAX_PX);
    t.state_mut().op.diametro = 4.0;
    rueda(&mut t, p, MouseWheelUnit::Line, -1.0, Modifiers::COMMAND);
    assert_eq!(t.state().op.diametro, 1.0);
}

#[test]
fn bordes_enormes_en_figuras() {
    let mut t = abrir(400, 300);
    let a = t.state_mut();
    a.herramienta = H::Figuras;
    (a.op.diametro, a.op.radio) = (MAX_PX, MAX_PX);
    arrastrar(&mut t, &[(100.0, 100.0), (300.0, 200.0)]);
    assert_eq!((px(&t, 0, 0), px(&t, 200, 150)), (NEGRO, NEGRO));
    t.state_mut().herramienta = H::Linea;
    t.state_mut().op.flechas = [true; 2];
    arrastrar(&mut t, &[(100.0, 100.0), (300.0, 200.0)]);
}

#[test]
fn flechas_y_rueda_en_el_resto_de_los_pixeles() {
    let mut t = abrir(400, 300);
    // Texto.
    t.state_mut().herramienta = H::Texto;
    t.state_mut().op.texto.tam = 40.0;
    t.run_steps(2);
    let p = caja(&t, "Tamaño");
    rueda(&mut t, p, MouseWheelUnit::Line, 2.0, Modifiers::NONE);
    assert_eq!(t.state().op.texto.tam, 42.0);
    t.get_by_role_and_label(Role::SpinButton, "Tamaño").click();
    t.run_steps(2);
    tecla(&mut t, Modifiers::COMMAND, Key::ArrowDown);
    assert_eq!(t.state().op.texto.tam, 32.0);
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    // Cambiar tamano: el otro lado sigue la proporcion.
    orden(&mut t, Orden::Redimensionar);
    let p = caja(&t, "Ancho");
    rueda(&mut t, p, MouseWheelUnit::Line, 4.0, Modifiers::COMMAND);
    let Some(Dialogo::Redimensionar { w, h, .. }) = t.state().dialogo else { panic!() };
    assert_eq!((w, h), (440, 330));
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    // Imagen nueva.
    orden(&mut t, Orden::Nuevo);
    let nueva = |t: &Harness<App>| {
        let Some(Dialogo::Nuevo(n)) = &t.state().dialogo else { panic!() };
        n.m.px
    };
    let [w, h] = nueva(&t);
    let p = caja(&t, "Ancho en píxeles");
    rueda(&mut t, p, MouseWheelUnit::Line, 1.0, Modifiers::COMMAND);
    assert_eq!(nueva(&t), [w + 10, h]);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    // Efectos.
    orden(&mut t, Orden::Ajustar(Ajuste::Desenfoque { radio: 5.0, borde: Borde::Extender }));
    let p = caja(&t, "Radio, valor");
    rueda(&mut t, p, MouseWheelUnit::Line, 1.0, Modifiers::NONE);
    let Some(Dialogo::Ajuste { ajuste: Ajuste::Desenfoque { radio, .. }, .. }) = t.state().dialogo else { panic!() };
    assert_eq!(radio, 6.0);
}

#[test]
fn todo_centrado_en_la_barra() {
    // El nombre, la barra y la cajita de cada opcion quedan a la misma altura.
    let mut t = abrir(400, 300);
    for h in [H::Pincel, H::Clonar, H::Difuminar, H::Varita, H::Linea, H::Figuras, H::Texto] {
        t.state_mut().herramienta = h;
        t.run_steps(3);
        captura(&mut t, &format!("barra-{}", h.nombre()));
        // La herramienta tambien se nombra en otros sitios: solo cuenta lo que esta en la barra.
        let barra = t.get_all_by_role(Role::SpinButton).map(|n| n.rect().center().y).reduce(f32::min).unwrap();
        let roles = [Role::SpinButton, Role::Slider, Role::CheckBox, Role::Label, Role::ComboBox];
        for r in roles {
            for n in t.get_all_by_role(r).filter(|n| (n.rect().center().y - barra).abs() < 14.0) {
                let y = n.rect().center().y;
                assert!((y - barra).abs() <= 1.0, "{h:?}: {r:?} en {y}, no en {barra}");
            }
        }
    }
}
