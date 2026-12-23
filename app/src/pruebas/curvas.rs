//! Curvas y niveles.
use super::*;
use eframe::egui::Rect;
use nucleo::tonos::{Curvas, Mapa, Niveles};

const GRAFICA: &str = "Gráfica de curvas";

/// Imagen de poco contraste, con color, para que se note lo que hace cada cosa.
fn foto(w: usize, h: usize) -> Harness<'static, App> {
    let mut t = abrir(w, h);
    let pix: Vec<_> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let v = 70.0 + 100.0 * x * x.sqrt() + 25.0 * (y * 9.0).sin();
            [(v + 25.0 * y) as u8, v as u8, (v - 30.0 * y + 20.0) as u8, 255]
        })
        .collect();
    t.state_mut().p().editar("Rellenar", |d| {
        *d.capa_mut() = d.capa().con_pixeles(w, h, &pix);
        true
    });
    t.run_steps(3);
    t
}

fn pixeles(t: &mut Harness<App>) -> Vec<[u8; 4]> {
    t.state_mut().p().doc.capa().pixeles()
}

fn listo(t: &mut Harness<App>) {
    for _ in 0..1000 {
        t.step();
        if t.state().graficas.listo() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    t.run_steps(3);
    esperar_calculo(t);
    t.run_steps(2);
}

fn curvas(t: &Harness<App>) -> Curvas {
    match t.state().dialogo {
        Some(Dialogo::Ajuste { ajuste: Ajuste::Curvas(c), .. }) => c,
        _ => panic!("no esta el dialogo de curvas"),
    }
}

fn niveles(t: &Harness<App>) -> Niveles {
    match t.state().dialogo {
        Some(Dialogo::Ajuste { ajuste: Ajuste::Niveles(n), .. }) => n,
        _ => panic!("no esta el dialogo de niveles"),
    }
}

/// Posicion en pantalla del valor (x, y) de la grafica.
fn en(r: Rect, x: f32, y: f32) -> Pos2 {
    let g = r.shrink(6.0);
    Pos2::new(g.left() + x / 255.0 * g.width(), g.bottom() - y / 255.0 * g.height())
}

fn mouse(t: &mut Harness<App>, puntos: &[Pos2], b: PointerButton) {
    t.event(Event::PointerMoved(puntos[0]));
    t.step();
    boton(t, puntos[0], b, true, Modifiers::NONE);
    for p in &puntos[1..] {
        t.event(Event::PointerMoved(*p));
        t.step();
    }
    boton(t, *puntos.last().unwrap(), b, false, Modifiers::NONE);
    t.run_steps(2);
    esperar_calculo(t);
}

#[test]
fn curvas_puntos_con_mouse_y_teclado() {
    let mut t = foto(400, 300);
    let original = pixeles(&mut t);
    tecla(&mut t, Modifiers::COMMAND | Modifiers::SHIFT, Key::M);
    listo(&mut t);
    assert_eq!(curvas(&t), Curvas::NUEVAS);
    assert_eq!(pixeles(&mut t), original);
    let r = t.get_by_label(GRAFICA).rect();
    captura(&mut t, "curvas-inicial");

    // Un clic agrega un punto y arrastrarlo lo mueve.
    mouse(&mut t, &[en(r, 64.0, 40.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 0], [64, 40], [255, 255]]);
    mouse(&mut t, &[en(r, 190.0, 190.0), en(r, 190.0, 225.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 0], [64, 40], [190, 225], [255, 255]]);
    assert_ne!(pixeles(&mut t), original);
    captura(&mut t, "curvas-luz");

    // No pasa por encima de sus vecinos.
    mouse(&mut t, &[en(r, 64.0, 40.0), en(r, 230.0, 60.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).luz.puntos()[1], [189, 60]);
    // Agarrarlo sin moverse no lo cambia.
    let antes = curvas(&t);
    mouse(&mut t, &[en(r, 189.0, 60.0) + vec2(4.0, 3.0)], PointerButton::Primary);
    assert_eq!(curvas(&t), antes);

    // Flechas y Supr sobre el elegido.
    tecla(&mut t, Modifiers::NONE, Key::ArrowUp);
    tecla(&mut t, Modifiers::NONE, Key::ArrowLeft);
    tecla(&mut t, Modifiers::SHIFT, Key::ArrowDown);
    assert_eq!(curvas(&t).luz.puntos()[1], [188, 51]);
    tecla(&mut t, Modifiers::NONE, Key::Delete);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 0], [190, 225], [255, 255]]);

    // Arrastrar bien afuera lo quita; si vuelve antes de soltar, sigue.
    let lejos = en(r, 120.0, 0.0) + vec2(0.0, 80.0);
    mouse(&mut t, &[en(r, 190.0, 225.0), lejos, en(r, 100.0, 120.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 0], [100, 120], [255, 255]]);
    mouse(&mut t, &[en(r, 100.0, 120.0), lejos], PointerButton::Primary);
    assert_eq!(curvas(&t), Curvas::NUEVAS);
    // Clic derecho tambien.
    mouse(&mut t, &[en(r, 100.0, 180.0)], PointerButton::Primary);
    mouse(&mut t, &[en(r, 100.0, 180.0)], PointerButton::Secondary);
    assert_eq!(curvas(&t), Curvas::NUEVAS);

    // Los extremos solo suben y bajan.
    mouse(&mut t, &[en(r, 0.0, 0.0), en(r, 80.0, 50.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 50], [255, 255]]);
    mouse(&mut t, &[en(r, 255.0, 255.0)], PointerButton::Secondary);
    assert_eq!(curvas(&t).luz.puntos(), [[0, 50], [255, 255]]);

    // Restablecer, aplicar y deshacer.
    t.get_by_label("Restablecer").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    assert_eq!(curvas(&t), Curvas::NUEVAS);
    assert_eq!(pixeles(&mut t), original);
    mouse(&mut t, &[en(r, 128.0, 180.0)], PointerButton::Primary);
    let cambiada = pixeles(&mut t);
    assert_ne!(cambiada, original);
    t.get_by_label("Aplicar").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    assert_eq!(pixeles(&mut t), cambiada);
    let paso = t.state_mut().p().hist.pasos().last().unwrap().nombre.clone();
    assert!(paso == "Curvas" && crate::iconos::de_paso(&paso).is_some());
    captura(&mut t, "curvas-historial");
    orden(&mut t, Orden::Deshacer);
    assert_eq!(pixeles(&mut t), original);
}

#[test]
fn curvas_rgb_por_canal_y_cancelar() {
    let mut t = foto(400, 300);
    let original = pixeles(&mut t);
    orden(&mut t, Orden::Ajustar(crate::ajustes::CURVAS));
    listo(&mut t);
    t.get_by_label("RGB").click();
    t.run_steps(3);
    assert_eq!(curvas(&t).mapa, Mapa::Rgb);
    assert_eq!(pixeles(&mut t), original);
    let r = t.get_by_label(GRAFICA).rect();
    // Con los tres marcados se mueven juntas.
    mouse(&mut t, &[en(r, 128.0, 150.0)], PointerButton::Primary);
    assert!(curvas(&t).canales.iter().all(|c| c.puntos()[1] == [128, 150]));
    // Solo el rojo.
    t.get_by_label("Verde").click();
    t.run_steps(2);
    t.get_by_label("Azul").click();
    t.run_steps(2);
    mouse(&mut t, &[en(r, 128.0, 150.0), en(r, 100.0, 200.0)], PointerButton::Primary);
    let c = curvas(&t);
    assert_eq!((c.canales[0].puntos()[1], c.canales[1].puntos()[1]), ([100, 200], [128, 150]));
    assert_eq!(c.luz, Curvas::NUEVAS.luz);
    let a = pixeles(&mut t);
    assert!(a.iter().zip(&original).all(|(a, b)| a[0] >= b[0] && a[3] == b[3]));
    // El ultimo canal marcado no se puede quitar.
    t.get_by_label("Rojo").click();
    t.run_steps(2);
    mouse(&mut t, &[en(r, 200.0, 120.0)], PointerButton::Primary);
    assert_eq!(curvas(&t).canales[0].puntos().len(), 4);
    captura(&mut t, "curvas-rgb");
    t.get_by_label("Cancelar").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    assert_eq!(pixeles(&mut t), original);
}

#[test]
fn niveles_tiradores_automatico_y_aplicar() {
    let mut t = foto(400, 300);
    let original = pixeles(&mut t);
    tecla(&mut t, Modifiers::COMMAND, Key::L);
    listo(&mut t);
    assert_eq!(niveles(&t), Niveles::NUEVOS);
    assert_eq!(pixeles(&mut t), original);
    captura(&mut t, "niveles-inicial");
    let entrada = t.get_by_label("Niveles de entrada").rect();
    let salida = t.get_by_label("Niveles de salida").rect();
    let en = |r: Rect, v: f32| Pos2::new(r.left() + 6.0 + v / 255.0 * (r.width() - 12.0), r.bottom() - 7.0);
    let igual = |a: u8, b: u8| assert!(a.abs_diff(b) <= 1, "{a} {b}");

    mouse(&mut t, &[en(entrada, 0.0), en(entrada, 60.0)], PointerButton::Primary);
    igual(niveles(&t).todos.negro, 60);
    mouse(&mut t, &[en(entrada, 255.0), en(entrada, 200.0)], PointerButton::Primary);
    igual(niveles(&t).todos.blanco, 200);
    let medio = niveles(&t).todos.medio();
    mouse(&mut t, &[en(entrada, medio), en(entrada, 95.0)], PointerButton::Primary);
    assert!(niveles(&t).todos.gamma > 1.3, "{:?}", niveles(&t));
    // El negro no pasa al blanco.
    let n = niveles(&t).todos;
    mouse(&mut t, &[en(entrada, n.negro as f32), en(entrada, 250.0)], PointerButton::Primary);
    assert_eq!(niveles(&t).todos.negro, n.blanco - 1);
    mouse(&mut t, &[en(salida, 255.0), en(salida, 220.0)], PointerButton::Primary);
    igual(niveles(&t).todos.salida_blanco, 220);
    mouse(&mut t, &[en(salida, 0.0), en(salida, 30.0)], PointerButton::Primary);
    igual(niveles(&t).todos.salida_negro, 30);
    assert_ne!(pixeles(&mut t), original);

    t.get_by_label("Restablecer").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    assert_eq!(pixeles(&mut t), original);

    t.get_by_label("Automático").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    let n = niveles(&t).todos;
    assert!(n.negro > 40 && n.blanco < 215, "{n:?}");
    let estirada = pixeles(&mut t);
    let rango = |v: &[[u8; 4]]| v.iter().map(|p| p[1]).max().unwrap() - v.iter().map(|p| p[1]).min().unwrap();
    assert!(rango(&estirada) > rango(&original) + 40);
    captura(&mut t, "niveles-auto");

    // Un canal solo.
    t.get_by_label("Azul").click();
    t.run_steps(3);
    let entrada = t.get_by_label("Niveles de entrada").rect();
    mouse(&mut t, &[en(entrada, 0.0), en(entrada, 100.0)], PointerButton::Primary);
    let n = niveles(&t);
    igual(n.canales[2].negro, 100);
    assert_eq!((n.canales[0], n.canales[1]), (Niveles::NUEVOS.todos, Niveles::NUEVOS.todos));
    let azul = pixeles(&mut t);
    assert!(azul.iter().zip(&estirada).all(|(a, b)| a[0] == b[0] && a[1] == b[1]));
    captura(&mut t, "niveles-azul");

    t.get_by_label("Aplicar").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    assert_eq!(pixeles(&mut t), azul);
    assert_eq!(t.state_mut().p().hist.pasos().last().unwrap().nombre, "Niveles");
    orden(&mut t, Orden::Deshacer);
    assert_eq!(pixeles(&mut t), original);
}

#[test]
fn tonos_en_el_menu_con_seleccion() {
    let mut t = foto(900, 600);
    t.state_mut().herramienta = H::SelRect;
    arrastrar(&mut t, &[(0.0, 0.0), (450.0, 600.0)]);
    let original = pixeles(&mut t);
    t.get_by_role_and_label(eframe::egui::Role::Button, "Ajustes").click();
    t.run_steps(4);
    captura(&mut t, "menu-ajustes");
    t.get_by_label_contains("Niveles…").click();
    t.run_steps(3);
    listo(&mut t);
    t.get_by_label("Automático").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    let cambiada = pixeles(&mut t);
    assert!((0..600).all(|y| cambiada[y * 900 + 700] == original[y * 900 + 700]));
    assert_ne!(cambiada, original);
    captura(&mut t, "niveles-ventana");
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(pixeles(&mut t), original);
    orden(&mut t, Orden::Ajustar(crate::ajustes::CURVAS));
    listo(&mut t);
    let r = t.get_by_label(GRAFICA).rect();
    mouse(&mut t, &[en(r, 70.0, 40.0)], PointerButton::Primary);
    mouse(&mut t, &[en(r, 180.0, 215.0)], PointerButton::Primary);
    t.event(Event::PointerMoved(en(r, 120.0, 100.0)));
    t.run_steps(3);
    captura(&mut t, "curvas-ventana");
}
