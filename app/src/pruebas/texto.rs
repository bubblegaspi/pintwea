//! Herramienta de texto.
use super::*;
use eframe::egui::{ImeEvent, OutputCommand};
use nucleo::texto::Alineacion;

fn con_texto(w: usize, h: usize) -> Harness<'static, App> {
    let mut t = abrir(w, h);
    tecla(&mut t, Modifiers::NONE, Key::T);
    assert_eq!(t.state().herramienta, H::Texto);
    for _ in 0..2000 {
        if crate::texto::listo() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    t.run_steps(2);
    t
}

fn clic(t: &mut Harness<App>, x: f32, y: f32) {
    // Sin esto dos clics seguidos en una prueba podrian contar como doble.
    arrastrar(t, &[(x, y), (x, y)]);
}

fn escribir(t: &mut Harness<App>, s: &str) {
    t.event(Event::Text(s.into()));
    t.run_steps(2);
}

fn evento(t: &mut Harness<App>, e: Event) {
    t.event(e);
    t.run_steps(2);
}

/// Pixeles que no son blancos dentro de un rectangulo.
fn tinta(t: &Harness<App>, x0: i32, y0: i32, x1: i32, y1: i32) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px(t, x, y) != BLANCO).count()
}

fn pasos(t: &mut Harness<App>) -> Vec<String> {
    t.state_mut().p().hist.pasos().iter().map(|p| p.nombre.clone()).collect()
}

fn todo(t: &Harness<App>) -> Vec<[u8; 4]> {
    let a = t.state();
    a.pestanas[a.actual].doc.capa().pixeles()
}

#[test]
fn escribir_con_tildes_y_terminar_con_escape() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 100.0, 100.0);
    escribir(&mut t, "Can");
    evento(&mut t, Event::Ime(ImeEvent::Preedit { text: "ci".into(), active_range_chars: None }));
    let componiendo = todo(&t);
    evento(&mut t, Event::Ime(ImeEvent::Preedit { text: String::new(), active_range_chars: None }));
    assert_ne!(componiendo, todo(&t), "lo que se compone se ve");
    evento(&mut t, Event::Ime(ImeEvent::Commit("ción".into())));
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    escribir(&mut t, "año ñandú");
    assert!(tinta(&t, 100, 70, 400, 130) > 200);
    assert!(tinta(&t, 100, 135, 400, 190) > 200, "segunda linea");
    assert_eq!(tinta(&t, 0, 0, 99, 400), 0);
    assert_eq!(pasos(&mut t).len(), 1, "mientras se escribe no hay pasos");
    captura(&mut t, "texto-escribiendo");
    let antes = todo(&t);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state_mut().p().texto.is_none());
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Texto"]);
    assert_eq!(antes, todo(&t), "lo que se veia es lo que queda");
    captura(&mut t, "texto-terminado");
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(tinta(&t, 0, 0, 600, 400), 0);
}

#[test]
fn escribiendo_las_letras_no_son_atajos() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 100.0, 100.0);
    for k in [Key::B, Key::X, Key::T, Key::S, Key::Space, Key::OpenBracket, Key::Delete, Key::Backspace] {
        tecla(&mut t, Modifiers::NONE, k);
    }
    let a = t.state();
    assert_eq!(a.herramienta, H::Texto);
    assert_eq!((a.primario.px(), a.op.diametro), (NEGRO, 12.0));
    assert_eq!(tinta(&t, 0, 0, 600, 400), 0, "Retroceso no rellena");
    tecla(&mut t, Modifiers::COMMAND, Key::B);
    assert!(t.state().op.texto.negrita);
    assert!(t.state_mut().p().texto.is_some());
    // Vacio no deja paso.
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(pasos(&mut t).len(), 1);
    tecla(&mut t, Modifiers::NONE, Key::B);
    assert_eq!(t.state().herramienta, H::Pincel);
}

#[test]
fn editar_elegir_copiar_pegar_y_deshacer() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 100.0, 100.0);
    escribir(&mut t, "uno");
    let uno = todo(&t);
    escribir(&mut t, " ");
    escribir(&mut t, "dos");
    let dos = todo(&t);
    // Elegir la ultima palabra con el teclado y reemplazarla.
    tecla(&mut t, Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowLeft);
    captura(&mut t, "texto-eligiendo");
    t.event(Event::Copy);
    t.step();
    let copiado = t.output().platform_output.commands.iter().any(|c| *c == OutputCommand::CopyText("dos".into()));
    assert!(copiado);
    escribir(&mut t, "tres");
    assert_ne!(todo(&t), dos);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(todo(&t), dos);
    tecla(&mut t, Modifiers::COMMAND, Key::Y);
    assert_ne!(todo(&t), dos);
    tecla(&mut t, Modifiers::COMMAND, Key::A);
    evento(&mut t, Event::Paste("uno".into()));
    assert_eq!(todo(&t), uno);
    // Inicio, borrar adelante y atras.
    tecla(&mut t, Modifiers::NONE, Key::Home);
    tecla(&mut t, Modifiers::NONE, Key::Delete);
    tecla(&mut t, Modifiers::NONE, Key::End);
    tecla(&mut t, Modifiers::NONE, Key::Backspace);
    tecla(&mut t, Modifiers::NONE, Key::Backspace);
    assert_eq!(tinta(&t, 0, 0, 600, 400), 0);
    // Deshacer desde el menu actua sobre lo escrito; cuando no queda, sobre el historial.
    for _ in 0..30 {
        if t.state_mut().p().texto.is_none() {
            break;
        }
        orden(&mut t, Orden::Deshacer);
    }
    assert_eq!((pasos(&mut t).len(), tinta(&t, 0, 0, 600, 400)), (1, 0));
}

#[test]
fn terminar_al_cambiar_de_herramienta_imagen_capa_o_cerrar() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 100.0, 80.0);
    escribir(&mut t, "uno");
    // Un clic en otro lado termina y empieza otro.
    clic(&mut t, 100.0, 200.0);
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Texto"]);
    escribir(&mut t, "dos");
    t.state_mut().herramienta = H::Pincel;
    t.run_steps(2);
    assert!(t.state_mut().p().texto.is_none());
    assert_eq!(pasos(&mut t).len(), 3);

    t.state_mut().herramienta = H::Texto;
    clic(&mut t, 100.0, 300.0);
    escribir(&mut t, "tres");
    orden(&mut t, Orden::CapaNueva);
    assert_eq!(pasos(&mut t)[3..], ["Texto", "Capa nueva"]);

    // Cambiar la capa desde el panel deja el texto en su propio paso.
    clic(&mut t, 300.0, 100.0);
    escribir(&mut t, "cuatro");
    let p = t.state_mut().p();
    p.doc.capa_mut().opacidad = 100;
    p.registrar("Opacidad de capa");
    assert!(p.texto.is_none());
    p.viajar(|h| h.deshacer());
    assert_eq!(p.doc.capa().opacidad, 255);
    assert!(!p.doc.capa().contenido().is_none());

    clic(&mut t, 300.0, 200.0);
    escribir(&mut t, "cinco");
    let antes = t.state_mut().p().hist.pos();
    t.state_mut().agregar("otra".into(), None, Documento::nuevo(100, 100, Some(BLANCO)));
    t.run_steps(2);
    assert!(t.state().pestanas[0].texto.is_none());
    assert_eq!(t.state().pestanas[0].hist.pos(), antes + 1);

    t.state_mut().actual = 0;
    t.run_steps(2);
    clic(&mut t, 300.0, 300.0);
    escribir(&mut t, "seis");
    orden(&mut t, Orden::Cerrar);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Cerrar(_))));
    assert_eq!(t.state().pestanas[0].hist.pos(), antes + 2);
}

#[test]
fn opciones_en_vivo_seleccion_y_mover() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 300.0, 100.0);
    escribir(&mut t, "MMMM");
    let negro = todo(&t);
    t.state_mut().primario.poner(ROJO);
    t.run_steps(2);
    assert!(todo(&t).contains(&ROJO) && !todo(&t).contains(&NEGRO));
    t.state_mut().op.texto.alineacion = Alineacion::Derecha;
    t.run_steps(2);
    assert_eq!(tinta(&t, 301, 0, 600, 400), 0);
    assert!(tinta(&t, 0, 0, 300, 400) > 100);
    t.state_mut().op.texto.alineacion = Alineacion::Izquierda;
    t.state_mut().primario.poner(NEGRO);
    t.run_steps(2);
    assert_eq!(todo(&t), negro);

    // Ctrl+arrastrar lo mueve sin redibujar otra cosa.
    let a = tinta(&t, 300, 70, 600, 130);
    arrastrar_con(&mut t, &[(320.0, 100.0), (270.0, 200.0), (220.0, 300.0)], PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(tinta(&t, 200, 270, 500, 330), a);
    assert_eq!(tinta(&t, 0, 0, 600, 200), 0);
    // Tambien arrastrando el borde del marco (empieza en el ancla, con 5 puntos de margen).
    let borde = pos(&t, 200.0, 300.0) - vec2(5.0, 0.0);
    let destino = borde + vec2(0.0, -150.0);
    t.event(Event::PointerMoved(borde));
    t.step();
    boton(&mut t, borde, PointerButton::Primary, true, Modifiers::NONE);
    t.event(Event::PointerMoved(destino));
    t.step();
    boton(&mut t, destino, PointerButton::Primary, false, Modifiers::NONE);
    t.step();
    assert!(t.state_mut().p().texto.is_some());
    assert_eq!(tinta(&t, 0, 250, 600, 400), 0);
    assert!(tinta(&t, 0, 0, 600, 250) > 100);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(pasos(&mut t), ["Nueva imagen", "Texto"]);

    // Con seleccion solo se pinta dentro.
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    t.state_mut().herramienta = H::SelRect;
    arrastrar(&mut t, &[(100.0, 250.0), (130.0, 350.0)]);
    t.state_mut().herramienta = H::Texto;
    clic(&mut t, 60.0, 300.0);
    escribir(&mut t, "MMMMMMMM");
    assert!(tinta(&t, 100, 250, 130, 350) > 20);
    assert_eq!(tinta(&t, 0, 0, 100, 400) + tinta(&t, 130, 0, 600, 400), 0);
}

#[test]
fn elegir_con_el_mouse() {
    let mut t = con_texto(600, 400);
    clic(&mut t, 100.0, 100.0);
    escribir(&mut t, "hola mundo");
    let largo = todo(&t);
    // Arrastrar desde antes del principio hasta despues del final elige todo.
    arrastrar(&mut t, &[(101.0, 100.0), (250.0, 100.0), (500.0, 100.0)]);
    captura(&mut t, "texto-elegido");
    escribir(&mut t, "x");
    assert!(tinta(&t, 0, 0, 600, 400) < largo.iter().filter(|&&p| p != BLANCO).count() / 4);
}

#[test]
fn barra_y_lista_de_fuentes() {
    let mut t = con_texto(800, 500);
    t.state_mut().op.texto.tam = 72.0;
    clic(&mut t, 80.0, 120.0);
    escribir(&mut t, "Texto de prueba\ncon dos líneas");
    t.get_by_label("Negrita").click();
    t.run_steps(3);
    assert!(t.state().op.texto.negrita);
    assert!(t.state_mut().p().texto.is_some(), "usar la barra no termina el texto");
    escribir(&mut t, " y más");
    captura(&mut t, "texto-barra");
    t.get_by_role_and_label(eframe::egui::Role::ComboBox, "Fuente").click();
    t.run_steps(8);
    captura(&mut t, "texto-fuentes");
    escribir(&mut t, "int");
    let busqueda = t.get_by_label("Buscar fuente").value();
    assert_eq!(busqueda.as_deref(), Some("int"), "al abrir la lista se escribe en la busqueda");
    captura(&mut t, "texto-buscar");
    assert!(t.state_mut().p().texto.is_some());
}

/// Medida (no falla por tiempos): letras de 400 px sobre 4K.
#[test]
fn texto_grande_en_4k() {
    let mut t = con_texto(3840, 2160);
    t.state_mut().op.texto.tam = 400.0;
    clic(&mut t, 200.0, 600.0);
    escribir(&mut t, "Texto muy gran");
    let cuadro = |t: &mut Harness<App>, e: Event| {
        t.event(e);
        let inicio = std::time::Instant::now();
        t.step();
        inicio.elapsed()
    };
    let nada = cuadro(&mut t, Event::PointerGone);
    let tecla = cuadro(&mut t, Event::Text("d".into()));
    let a = pos(&t, 900.0, 600.0);
    cuadro(&mut t, Event::ModifiersChanged(Modifiers::CTRL));
    boton(&mut t, a, PointerButton::Primary, true, Modifiers::CTRL);
    let mover = cuadro(&mut t, Event::PointerMoved(a + vec2(40.0, 30.0)));
    boton(&mut t, a + vec2(40.0, 30.0), PointerButton::Primary, false, Modifiers::CTRL);
    eprintln!("4K, 400 px: cuadro quieto {nada:?}, al escribir {tecla:?}, al mover {mover:?}");
}
