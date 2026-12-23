//! Temas y transiciones al pasar el mouse.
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
        assert_eq!(t.state().memoria.ajustes.pref.tema, tema);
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
    use crate::configuracion::Preferencias;
    use crate::recordar::Ajustes;
    for tema in Tema::OPCIONES {
        let a = Ajustes { pref: Preferencias { tema, ..Default::default() }, ..Default::default() };
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
    }
    assert_eq!(Ajustes::de_texto("tema=rosa\n").pref.tema, Tema::Oscuro);
    assert_eq!(Ajustes::de_texto("color_mas=true\n").pref.tema, Tema::Oscuro, "los ajustes de antes no lo traen");
}

#[test]
fn al_abrir_se_pone_el_tema_guardado() {
    use crate::recordar::{AJUSTES, Carpetas};
    use crate::recuperar::Plazos;
    let d = std::env::temp_dir().join(format!("pintwea-tema-{}", std::process::id()));
    let c = Carpetas::en(&d);
    std::fs::create_dir_all(&c.config).unwrap();
    std::fs::write(c.config.join(AJUSTES), "tema=claro\n").unwrap();
    let mut t = Harness::builder().with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut a = App::nueva(&cc.egui_ctx, vec![]);
        a.activar_memoria(&cc.egui_ctx, Some(c.clone()), Plazos::default());
        a
    });
    t.run_steps(3);
    assert!(!t.ctx.global_style().visuals.dark_mode);
    // Y al elegir otro se escribe.
    elegir(&mut t, Tema::MuyOscuro);
    for _ in 0..200 {
        t.step();
        if std::fs::read_to_string(c.config.join(AJUSTES)).unwrap().contains("tema=muy_oscuro\n") {
            drop(t);
            return std::fs::remove_dir_all(&d).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("el tema no se guardo");
}

/// El color de la pantalla a la izquierda del texto de un boton, donde solo hay relleno.
fn relleno(t: &mut Harness<App>, n: &str) -> i32 {
    let r = t.get_by_label(n).rect();
    let img = t.render().unwrap();
    img.get_pixel(r.left() as u32 + 4, r.center().y as u32).0[0] as i32
}

#[test]
fn el_resaltado_se_va_de_a_poco_y_despues_se_queda_quieto() {
    // Un boton de egui y una herramienta, que se dibuja a mano.
    for nombre in ["Duplicar", "Lazo"] {
        let mut t = Harness::builder()
            .with_size(vec2(1280.0, 800.0))
            .with_step_dt(1.0 / 60.0)
            .wgpu()
            .build_eframe(|cc| App::nueva(&cc.egui_ctx, vec![]));
        t.run_steps(60);
        let quieto = relleno(&mut t, nombre);
        let p = t.get_by_label(nombre).rect().center();
        t.event(Event::PointerMoved(p));
        t.run_steps(12);
        let encima = relleno(&mut t, nombre);
        assert!(encima > quieto + 8, "{nombre}: {quieto} y {encima}");
        t.event(Event::PointerMoved(Pos2::new(500.0, 780.0)));
        let mut v = vec![];
        for _ in 0..30 {
            t.step();
            v.push(relleno(&mut t, nombre));
        }
        assert!(v.windows(2).all(|w| w[1] <= w[0]), "{nombre}: baja sin saltos {v:?}");
        assert!(v.iter().filter(|c| **c < encima && **c > quieto).count() >= 4, "{nombre}: {v:?}");
        assert_eq!(*v.last().unwrap(), quieto);
        // Ya quieto, nadie pide redibujar: con el mouse parado la app no gasta nada.
        assert!(!t.ctx.has_requested_repaint(), "{nombre} sigue pidiendo cuadros");
    }
}
