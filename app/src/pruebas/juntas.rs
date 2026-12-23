//! Funciones que se cruzan: texto, figuras, pegar y cambiar de herramienta a medias.
use super::*;
use crate::traer::Traida;

fn pasos(t: &mut Harness<App>) -> Vec<String> {
    t.state_mut().p().hist.pasos().iter().map(|p| p.nombre.clone()).collect()
}

fn escribir_texto(t: &mut Harness<App>) {
    tecla(t, Modifiers::NONE, Key::T);
    for _ in 0..2000 {
        if crate::texto::listo() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    arrastrar(t, &[(40.0, 40.0), (40.0, 40.0)]);
    t.event(Event::Text("Hola".into()));
    t.run_steps(2);
}

fn dibujar_figura(t: &mut Harness<App>) {
    t.state_mut().herramienta = H::Figuras;
    t.run_steps(2);
    arrastrar(t, &[(150.0, 100.0), (250.0, 160.0)]);
}

#[test]
fn texto_y_figura_seguidos() {
    let mut t = abrir(300, 200);
    escribir_texto(&mut t);
    dibujar_figura(&mut t);
    escribir_texto(&mut t);
    t.state_mut().herramienta = H::Pincel;
    t.run_steps(2);
    arrastrar(&mut t, &[(10.0, 180.0), (90.0, 180.0)]);
    assert_eq!(pasos(&mut t)[1..], ["Texto", "Rectángulo", "Texto", "Pincel"]);
    for _ in 0..4 {
        orden(&mut t, Orden::Deshacer);
    }
    assert!(t.state_mut().p().doc.capa().pixeles().iter().all(|p| *p == BLANCO));
}

/// Pegar algo grande con un texto o una figura a medias: primero se terminan, y agrandar y pegar
/// siguen siendo un solo paso.
#[test]
fn pegar_grande_con_algo_a_medias() {
    for (con, empezar) in [("Texto", escribir_texto as fn(&mut Harness<App>)), ("Rectángulo", dibujar_figura)] {
        let mut t = abrir(300, 200);
        empezar(&mut t);
        t.state_mut().pegar_o_preguntar(vec![Traida::de_pixeles(500, 100, &vec![ROJO; 50000])]);
        t.run_steps(3);
        t.get_by_label("Agrandar ancho").click();
        t.run_steps(3);
        assert_eq!(pasos(&mut t)[1..], [con, "Pegar"]);
        orden(&mut t, Orden::Deshacer);
        let p = t.state_mut().p();
        assert_eq!((p.doc.w, p.doc.capas.len()), (300, 1), "{con}");
        assert!(p.doc.capa().pixeles().iter().any(|p| *p != BLANCO), "{con} sigue ahi");
    }
}

/// Un ajuste abierto con algo a medias parte de lo que se ve.
#[test]
fn ajuste_con_figura_a_medias() {
    let mut t = abrir(300, 200);
    dibujar_figura(&mut t);
    orden(&mut t, Orden::Ajustar(Ajuste::Pixelar { lado: 10 }));
    esperar_calculo(&mut t);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(pasos(&mut t)[1..], ["Rectángulo"]);
    assert_ne!(px(&t, 150, 130), BLANCO);
}

/// Pasar por todas las herramientas y deshacer todo deja la imagen como estaba.
#[test]
fn todas_las_herramientas() {
    let mut t = abrir(300, 200);
    for h in H::TODAS {
        t.state_mut().herramienta = h;
        t.run_steps(2);
        arrastrar(&mut t, &[(60.0, 60.0), (120.0, 90.0), (160.0, 120.0)]);
        t.event(Event::Text("a".into()));
        t.run_steps(2);
    }
    captura(&mut t, "todas");
    t.state_mut().p().soltar();
    let n = pasos(&mut t).len();
    for _ in 1..n {
        orden(&mut t, Orden::Deshacer);
    }
    assert!(t.state_mut().p().doc.capa().pixeles().iter().all(|p| *p == BLANCO));
}
