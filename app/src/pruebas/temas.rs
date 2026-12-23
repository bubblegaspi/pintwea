//! Temas.
use super::*;
use crate::tema::Tema;
use eframe::egui::{Color32, Role};

fn brillo(c: Color32) -> f32 {
    let f = |v: u8| if v < 11 { v as f32 / 3294.6 } else { ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

fn contraste(a: Color32, b: Color32) -> f32 {
    let (a, b) = (brillo(a) + 0.05, brillo(b) + 0.05);
    a.max(b) / a.min(b)
}

fn elegir(t: &mut Harness<App>, tema: Tema) {
    for (n, rol) in [("Configuración", Role::Button), ("Tema", Role::Button), (tema.nombre(), Role::Button)] {
        t.get_by_role_and_label(rol, n).click();
        t.run_steps(4);
    }
    t.key_press(Key::Escape);
    t.run_steps(4);
}

#[test]
fn elegir_tema_y_que_todo_se_lea() {
    let mut t = abrir(500, 350);
    arrastrar(&mut t, &[(50.0, 60.0), (300.0, 250.0)]);
    orden(&mut t, Orden::CapaNueva);
    for tema in Tema::TODOS {
        elegir(&mut t, tema);
        assert_eq!(t.state().memoria.ajustes.tema, tema);
        let v = t.ctx.global_style().visuals.clone();
        assert_eq!(v.dark_mode, tema != Tema::Claro);
        let w = &v.widgets;
        for e in [&w.noninteractive, &w.inactive, &w.hovered, &w.active, &w.open] {
            let c = contraste(e.fg_stroke.color, e.weak_bg_fill);
            assert!(c >= 4.5, "{tema:?}: contraste {c}");
        }
        assert!(contraste(v.warn_fg_color, v.panel_fill) >= 4.5, "{tema:?}: los avisos");
        t.state_mut().avisar("Guardado en dibujo.png");
        t.state_mut().color.mas = false;
        t.run_steps(3);
        let n = tema.clave();
        captura(&mut t, &format!("tema-{n}"));
        t.state_mut().color.mas = true;
        for (nombre, o) in [
            ("nueva", Orden::Nuevo),
            ("curvas", Orden::Ajustar(crate::ajustes::CURVAS)),
            ("niveles", Orden::Ajustar(crate::ajustes::NIVELES)),
            ("radial", Orden::Ajustar(crate::ajustes::DESENFOQUES[2])),
        ] {
            orden(&mut t, o);
            captura(&mut t, &format!("tema-{n}-{nombre}"));
            tecla(&mut t, Modifiers::NONE, Key::Escape);
        }
        t.state_mut().herramienta = H::Texto;
        t.run_steps(3);
        t.get_by_role_and_label(Role::Button, "Editar").click();
        t.run_steps(4);
        captura(&mut t, &format!("tema-{n}-menu"));
        t.key_press(Key::Escape);
        t.run_steps(4);
        t.state_mut().herramienta = H::Pincel;
    }
}

#[test]
fn el_tema_se_recuerda() {
    use crate::recordar::Ajustes;
    for tema in Tema::TODOS {
        let a = Ajustes { tema, ..Default::default() };
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
    }
    assert_eq!(Ajustes::de_texto("tema=rosa\n").tema, Tema::Oscuro);
    assert_eq!(Ajustes::de_texto("color_mas=true\n").tema, Tema::Oscuro, "los ajustes de antes no lo traen");
}
