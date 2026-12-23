//! Pruebas que manejan la ventana de verdad (sin mostrarla) con mouse y teclado simulados.
//! Con `CAPTURAS=carpeta` ademas guardan imagenes de como se ve.
use crate::app::{App, Dialogo, Orden};
use crate::herramientas::Herramienta as H;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use nucleo::filtros::{Ajuste, Borde};
use nucleo::{Combinar, Documento};

const NEGRO: [u8; 4] = [0, 0, 0, 255];
mod clonar;
mod curvas;
mod formatos;
mod iconos;
mod juntas;
mod numeros;
mod preferencias;
mod recuperar;
mod temas;
mod texto;

const BLANCO: [u8; 4] = [255; 4];
const ROJO: [u8; 4] = [255, 0, 0, 255];

fn abrir(w: usize, h: usize) -> Harness<'static, App> {
    let mut t = Harness::builder().with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut a = App::nueva(&cc.egui_ctx, vec![]);
        a.pestanas.clear();
        a.agregar("prueba".into(), None, Documento::nuevo(w, h, Some(BLANCO)));
        a
    });
    t.run_steps(3);
    t
}

fn pos(t: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let a = t.state();
    a.pestanas[a.actual].vista.a_pantalla([x, y])
}

fn boton(t: &mut Harness<App>, p: Pos2, b: PointerButton, pressed: bool, m: Modifiers) {
    t.event(Event::ModifiersChanged(m));
    t.event(Event::PointerButton { pos: p, button: b, pressed, modifiers: m });
    t.step();
}

fn arrastrar_con(t: &mut Harness<App>, puntos: &[(f32, f32)], b: PointerButton, m: Modifiers) {
    let v: Vec<Pos2> = puntos.iter().map(|p| pos(t, p.0, p.1)).collect();
    t.event(Event::PointerMoved(v[0]));
    t.step();
    boton(t, v[0], b, true, m);
    for p in &v[1..] {
        t.event(Event::PointerMoved(*p));
        t.step();
    }
    boton(t, *v.last().unwrap(), b, false, m);
    t.event(Event::ModifiersChanged(Modifiers::NONE));
    t.step();
}

fn arrastrar(t: &mut Harness<App>, puntos: &[(f32, f32)]) {
    arrastrar_con(t, puntos, PointerButton::Primary, Modifiers::NONE);
}

fn tecla(t: &mut Harness<App>, m: Modifiers, k: Key) {
    t.key_press_modifiers(m, k);
    t.run_steps(2);
}

fn px(t: &Harness<App>, x: i32, y: i32) -> [u8; 4] {
    let a = t.state();
    a.pestanas[a.actual].doc.color_en(x, y)
}

fn orden(t: &mut Harness<App>, o: Orden) {
    let ctx = t.ctx.clone();
    t.state_mut().ejecutar(&ctx, o);
    t.run_steps(3);
    esperar_calculo(t);
}

/// La vista previa de los ajustes se calcula en otro hilo.
fn esperar_calculo(t: &mut Harness<App>) {
    for _ in 0..2000 {
        if !t.state().calculando() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
        t.step();
    }
    panic!("el calculo no termino");
}

fn captura(t: &mut Harness<App>, nombre: &str) {
    if let Ok(d) = std::env::var("CAPTURAS") {
        t.render().unwrap().save(format!("{d}/{nombre}.png")).unwrap();
    }
}

#[test]
fn pincel_deshacer_y_color_secundario() {
    let mut t = abrir(400, 300);
    arrastrar(&mut t, &[(50.0, 50.0), (200.0, 50.0)]);
    assert_eq!(px(&t, 120, 50), NEGRO);
    assert_eq!(px(&t, 120, 80), BLANCO);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(px(&t, 120, 50), BLANCO);
    tecla(&mut t, Modifiers::COMMAND, Key::Y);
    assert_eq!(px(&t, 120, 50), NEGRO);
    t.state_mut().secundario.poner(ROJO);
    arrastrar_con(&mut t, &[(50.0, 100.0), (200.0, 100.0)], PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(px(&t, 120, 100), ROJO);
    // Borrador por teclado.
    tecla(&mut t, Modifiers::NONE, Key::E);
    assert_eq!(t.state().herramienta, H::Borrador);
    arrastrar(&mut t, &[(120.0, 30.0), (120.0, 120.0)]);
    assert_eq!(px(&t, 120, 50), [0; 4]);
}

#[test]
fn pintar_fuera_del_lienzo_no_salta() {
    // El mouse que sale y vuelve a entrar debe unir los puntos correctos.
    let mut t = abrir(200, 200);
    arrastrar(&mut t, &[(100.0, 100.0), (260.0, 100.0), (260.0, 150.0), (100.0, 150.0)]);
    assert_eq!(px(&t, 195, 100), NEGRO);
    assert_eq!(px(&t, 195, 150), NEGRO);
    assert_eq!(px(&t, 150, 125), BLANCO);
}

#[test]
fn seleccion_sumar_restar_y_borrar() {
    let mut t = abrir(400, 300);
    t.state_mut().herramienta = H::SelRect;
    arrastrar(&mut t, &[(50.0, 50.0), (150.0, 150.0)]);
    arrastrar_con(&mut t, &[(200.0, 50.0), (250.0, 100.0)], PointerButton::Primary, Modifiers::CTRL);
    arrastrar_con(&mut t, &[(50.0, 50.0), (100.0, 150.0)], PointerButton::Primary, Modifiers::ALT);
    let s = t.state_mut().p().doc.seleccion.clone().unwrap();
    assert_eq!((s.en(75, 75), s.en(125, 75), s.en(225, 75), s.en(180, 75)), (0, 255, 255, 0));
    tecla(&mut t, Modifiers::NONE, Key::Delete);
    assert_eq!(px(&t, 125, 75)[3], 0);
    assert_eq!(px(&t, 75, 75), BLANCO);
    // Un clic suelto quita la seleccion.
    arrastrar(&mut t, &[(300.0, 200.0), (300.0, 200.0)]);
    assert!(t.state_mut().p().doc.seleccion.is_none());
    t.state_mut().herramienta = H::Lazo;
    arrastrar(&mut t, &[(200.0, 200.0), (300.0, 200.0), (300.0, 280.0), (200.0, 280.0)]);
    assert_eq!(t.state_mut().p().doc.seleccion.as_ref().unwrap().en(250, 240), 255);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state_mut().p().doc.seleccion.is_none());
}

#[test]
fn varita_con_tolerancia_viva() {
    let mut t = abrir(300, 200);
    t.state_mut().op.suavizado = false;
    arrastrar(&mut t, &[(150.0, -20.0), (150.0, 220.0)]);
    t.state_mut().herramienta = H::Varita;
    arrastrar(&mut t, &[(50.0, 100.0)]);
    let n = |t: &mut Harness<App>| {
        t.state_mut().p().doc.seleccion.as_ref().map_or(0, |s| s.d.iter().filter(|v| **v > 0).count())
    };
    let pasos = t.state_mut().p().hist.pasos().len();
    let una = n(&mut t);
    assert!(una > 25000 && una < 30000, "{una}");
    let a = t.state_mut();
    a.op.tolerancia = 100.0;
    let i = a.actual;
    a.pestanas[i].repetir_varita(&a.op);
    t.step();
    assert_eq!(n(&mut t), 60000);
    assert_eq!(t.state_mut().p().hist.pasos().len(), pasos, "ajustar no agrega pasos");
}

#[test]
fn mover_seleccion_y_pegar() {
    let mut t = abrir(400, 300);
    t.state_mut().op.diametro = 20.0;
    arrastrar(&mut t, &[(100.0, 100.0), (101.0, 100.0)]);
    t.state_mut().herramienta = H::SelRect;
    arrastrar(&mut t, &[(80.0, 80.0), (120.0, 120.0)]);
    tecla(&mut t, Modifiers::NONE, Key::M);
    arrastrar(&mut t, &[(105.0, 105.0), (150.0, 105.0), (205.0, 105.0)]);
    assert_eq!(px(&t, 200, 100), NEGRO);
    assert_eq!(px(&t, 100, 100)[3], 0);
    tecla(&mut t, Modifiers::NONE, Key::ArrowRight);
    let c = t.state_mut().p().doc.seleccion.as_ref().unwrap().caja().unwrap();
    assert_eq!((c.x0, c.x1, c.y0), (181, 221, 80));
    // Estirar desde la esquina.
    arrastrar(&mut t, &[(221.0, 120.0), (261.0, 160.0)]);
    let c = t.state_mut().p().doc.seleccion.as_ref().unwrap().caja().unwrap();
    assert_eq!((c.x0, c.x1, c.y0, c.y1), (181, 261, 80, 160));
    captura(&mut t, "mover");
    orden(&mut t, Orden::Copiar);
    orden(&mut t, Orden::Pegar);
    assert_eq!(t.state_mut().p().doc.capas.len(), 2);
    assert!(t.state_mut().p().flotante.is_some());
    for _ in 0..3 {
        tecla(&mut t, Modifiers::COMMAND, Key::Z);
    }
    assert_eq!(t.state_mut().p().doc.capas.len(), 1);
    assert_eq!(px(&t, 200, 100), NEGRO);
}

#[test]
fn escape_cancela_el_trazo() {
    let mut t = abrir(300, 200);
    let (a, b) = (pos(&t, 50.0, 50.0), pos(&t, 150.0, 50.0));
    t.event(Event::PointerMoved(a));
    t.step();
    boton(&mut t, a, PointerButton::Primary, true, Modifiers::NONE);
    t.event(Event::PointerMoved(b));
    t.step();
    assert_eq!(px(&t, 100, 50), NEGRO);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(px(&t, 100, 50), BLANCO);
    boton(&mut t, b, PointerButton::Primary, false, Modifiers::NONE);
    assert!(!t.state_mut().p().hist.modificado());
}

#[test]
fn ajuste_con_vista_previa_aceptar_y_cancelar() {
    let mut t = abrir(300, 200);
    orden(&mut t, Orden::Ajustar(Ajuste::BrilloContraste { brillo: -50.0, contraste: 0.0 }));
    assert!(px(&t, 10, 10)[0] < 210, "se ve antes de aceptar");
    t.get_by_label("Cancelar").click();
    t.run_steps(3);
    assert_eq!(px(&t, 10, 10), BLANCO);
    assert!(t.state().dialogo.is_none());
    orden(&mut t, Orden::Ajustar(Ajuste::BrilloContraste { brillo: -50.0, contraste: 0.0 }));
    t.get_by_label("Aplicar").click();
    t.run_steps(3);
    assert!(px(&t, 10, 10)[0] < 210);
    assert!(t.state_mut().p().hist.modificado());
    // Con un dialogo abierto no se puede pintar.
    orden(&mut t, Orden::Nuevo);
    let antes = t.state_mut().p().hist.pasos().len();
    arrastrar(&mut t, &[(50.0, 150.0), (250.0, 150.0)]);
    assert_eq!(t.state_mut().p().hist.pasos().len(), antes);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_none());
}

#[test]
fn capas_desde_el_panel() {
    let mut t = abrir(300, 200);
    t.get_by_label("Capa nueva").click();
    t.run_steps(3);
    assert_eq!(t.state_mut().p().doc.capas.len(), 2);
    arrastrar(&mut t, &[(50.0, 50.0), (250.0, 50.0)]);
    assert_eq!(px(&t, 150, 50), NEGRO);
    t.get_by_label("Ver Capa 2").click();
    t.run_steps(3);
    assert_eq!(px(&t, 150, 50), BLANCO);
    let pasos = t.state_mut().p().hist.pasos().len();
    arrastrar(&mut t, &[(50.0, 80.0), (250.0, 80.0)]);
    assert_eq!(t.state_mut().p().hist.pasos().len(), pasos, "no se pinta en una capa oculta");
    t.get_by_label("Ver Capa 2").click();
    t.run_steps(3);
    t.get_by_label("Fusionar").click();
    t.run_steps(3);
    assert_eq!(t.state_mut().p().doc.capas.len(), 1);
    assert_eq!(px(&t, 150, 50), NEGRO);
}

#[test]
fn cerrar_con_cambios_pregunta() {
    let mut t = abrir(300, 200);
    arrastrar(&mut t, &[(50.0, 50.0), (250.0, 50.0)]);
    orden(&mut t, Orden::Cerrar);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Cerrar(_))));
    captura(&mut t, "cerrar");
    t.get_by_label("No guardar").click();
    t.run_steps(3);
    assert_eq!(t.state().pestanas.len(), 1);
    assert!(!t.state_mut().p().hist.modificado());
}

#[test]
fn guardar_y_abrir_en_segundo_plano() {
    let dir = std::env::temp_dir().join(format!("pintwea-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("dibujo.png");
    let mut t = abrir(300, 200);
    arrastrar(&mut t, &[(50.0, 50.0), (250.0, 50.0)]);
    t.state_mut().p().ruta = Some(ruta.clone());
    let esperar = |t: &mut Harness<App>, listo: &dyn Fn(&mut App) -> bool| {
        for _ in 0..500 {
            t.step();
            if listo(t.state_mut()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no termino a tiempo");
    };
    orden(&mut t, Orden::Guardar);
    esperar(&mut t, &|a| !a.p().hist.modificado());
    orden(&mut t, Orden::Cerrar);
    let ctx = t.ctx.clone();
    t.state_mut().abrir(&ctx, ruta);
    esperar(&mut t, &|a| a.p().nombre == "dibujo.png");
    t.run_steps(2);
    assert_eq!(t.state().pestanas.len(), 1, "reemplaza a la imagen vacia");
    assert_eq!(px(&t, 150, 50), NEGRO);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn lo_que_se_ve_es_lo_que_hay() {
    // Compara la pantalla con el documento tras pintar, deshacer y cambiar el zoom.
    let mut t = abrir(1500, 1100);
    t.state_mut().primario.poner(ROJO);
    t.state_mut().op.diametro = 80.0;
    t.state_mut().op.dureza = 100.0;
    arrastrar(&mut t, &[(200.0, 200.0), (1300.0, 900.0)]);
    let comparar = |t: &mut Harness<App>, puntos: &[(f32, f32)]| {
        t.remove_cursor();
        t.run_steps(2);
        let img = t.render().unwrap();
        for &(x, y) in puntos {
            let p = pos(t, x + 0.5, y + 0.5);
            let v = img.get_pixel(p.x as u32, p.y as u32).0;
            let e = px(t, x as i32, y as i32);
            assert!((0..3).all(|i| v[i].abs_diff(e[i]) <= 2), "en {x},{y}: pantalla {v:?}, documento {e:?}");
        }
    };
    let puntos = [(750.0, 550.0), (512.0, 398.0), (100.0, 1000.0), (1400.0, 100.0), (1020.0, 722.0)];
    comparar(&mut t, &puntos);
    assert_eq!(px(&t, 750, 550), ROJO);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    comparar(&mut t, &puntos);
    tecla(&mut t, Modifiers::COMMAND, Key::Y);
    orden(&mut t, Orden::ZoomReal);
    comparar(&mut t, &[(750.0, 550.0), (640.0, 640.0), (900.0, 400.0)]);
    t.state_mut().p().vista.acercar(20.0, None);
    comparar(&mut t, &[(750.0, 550.0), (755.0, 540.0)]);
    t.state_mut().p().vista.ajustar = true;
    t.state_mut().p().vista.acercar(0.05, None);
    comparar(&mut t, &puntos);
}

#[test]
fn recorrer_toda_la_interfaz() {
    // La libreria de pruebas falla si falta un glifo, un nombre accesible o si dos controles chocan.
    let mut t = abrir(300, 200);
    for h in H::TODAS {
        t.get_by_label(h.nombre()).click();
        t.run_steps(3);
        assert_eq!(t.state().herramienta, h);
        arrastrar(&mut t, &[(60.0, 60.0), (140.0, 120.0), (90.0, 150.0)]);
    }
    for m in ["Archivo", "Editar", "Imagen", "Capas", "Ajustes", "Efectos", "Ver", "Configuración", "Ayuda"] {
        t.get_by_role_and_label(eframe::egui::Role::Button, m).click();
        t.run_steps(4);
        captura(&mut t, &format!("menu-{m}"));
        assert!(eframe::egui::Popup::is_any_open(&t.ctx), "{m} no se abre");
        t.key_press(Key::Escape);
        t.run_steps(4);
    }
    for o in [
        Orden::Nuevo,
        Orden::Redimensionar,
        Orden::TamanoLienzo,
        Orden::Atajos,
        Orden::Ajustar(Ajuste::Desenfoque { radio: 5.0, borde: Borde::Extender }),
        Orden::Ajustar(Ajuste::Enfocar { radio: 3.0, cantidad: 80.0 }),
        Orden::Ajustar(Ajuste::Pixelar { lado: 10 }),
        Orden::Ajustar(Ajuste::TonoSaturacion { tono: 90.0, saturacion: 10.0, luz: 0.0 }),
    ] {
        orden(&mut t, o);
        assert!(t.state().dialogo.is_some(), "{o:?}");
        tecla(&mut t, Modifiers::NONE, Key::Escape);
        assert!(t.state().dialogo.is_none(), "{o:?}");
    }
    use Orden::*;
    for o in [
        Todo,
        SuavizarSel,
        Nada,
        CapaNueva,
        CapaDuplicar,
        CapaBajar,
        CapaSubir,
        CapaVoltearH,
        CapaVoltearV,
        Rellenar,
        CapaFusionar,
        GirarDer,
        GirarIzq,
        VoltearH,
        VoltearV,
        CopiarTodo,
        Aplanar,
        CapaBorrar,
        Invertir,
        Recortar,
        ZoomMas,
        ZoomMenos,
        ZoomReal,
        ZoomAjustar,
        Ajustar(Ajuste::Sepia),
        Ajustar(Ajuste::Grises),
        Ajustar(Ajuste::Invertir),
    ] {
        orden(&mut t, o);
        t.state_mut().dialogo = None;
    }
    t.set_size(vec2(1280.0, 1500.0));
    t.run_steps(3);
    captura(&mut t, "historial");
    t.set_size(vec2(1280.0, 800.0));
    t.run_steps(3);
    let nombres: Vec<String> = t.state_mut().p().hist.pasos().iter().map(|p| p.nombre.clone()).collect();
    assert!(nombres.len() > 30);
    for n in nombres {
        assert!(crate::iconos::de_paso(&n).is_some(), "«{n}» no tiene icono propio");
    }
    while t.state_mut().p().hist.pos() > 0 {
        orden(&mut t, Deshacer);
    }
    assert_eq!(px(&t, 60, 60), BLANCO);
}

/// No comprueba nada: arma un dibujo de ejemplo para mirar la interfaz.
#[test]
fn galeria() {
    if std::env::var("CAPTURAS").is_err() {
        return;
    }
    let mut t = abrir(900, 600);
    let a = t.state_mut();
    a.herramienta = H::Degradado;
    a.primario.poner([33, 150, 243, 255]);
    a.secundario.poner([255, 205, 178, 255]);
    arrastrar(&mut t, &[(450.0, 0.0), (450.0, 600.0)]);
    orden(&mut t, Orden::CapaNueva);
    let a = t.state_mut();
    a.herramienta = H::Figuras;
    a.op.figura = nucleo::formas::TipoFigura::Elipse;
    (a.op.con_borde, a.op.con_relleno) = (false, true);
    a.primario.poner([255, 235, 59, 255]);
    arrastrar(&mut t, &[(620.0, 80.0), (760.0, 220.0)]);
    orden(&mut t, Orden::CapaNueva);
    let a = t.state_mut();
    a.herramienta = H::Pincel;
    a.op.diametro = 60.0;
    a.op.dureza = 20.0;
    a.primario.poner([56, 142, 60, 255]);
    let onda: Vec<_> = (0..46).map(|i| (i as f32 * 20.0, 480.0 + 50.0 * (i as f32 / 5.0).sin())).collect();
    arrastrar(&mut t, &onda);
    let a = t.state_mut();
    a.op.diametro = 10.0;
    a.op.dureza = 100.0;
    a.primario.poner([114, 9, 183, 255]);
    let espiral: Vec<_> =
        (0..90).map(|i| i as f32 / 9.0).map(|k| (250.0 + 14.0 * k * k.cos(), 230.0 + 14.0 * k * k.sin())).collect();
    arrastrar(&mut t, &espiral);
    captura(&mut t, "pincel");
    t.state_mut().herramienta = H::Lazo;
    let lazo: Vec<_> = (0..40)
        .map(|i| i as f32 / 40.0 * std::f32::consts::TAU)
        .map(|k| (250.0 + (170.0 + 20.0 * (5.0 * k).cos()) * k.cos(), 230.0 + 150.0 * k.sin()))
        .collect();
    arrastrar(&mut t, &lazo);
    captura(&mut t, "lazo");
    t.state_mut().herramienta = H::Varita;
    t.state_mut().op.modo_sel = Combinar::Reemplazar;
    orden(&mut t, Orden::Ajustar(Ajuste::Desenfoque { radio: 14.0, borde: Borde::Extender }));
    captura(&mut t, "desenfoque");
    t.get_by_label("Cancelar").click();
    t.run_steps(2);
    t.state_mut().herramienta = H::Pincel;
    let p = pos(&t, 310.0, 250.0);
    t.state_mut().p().vista.acercar(18.0, Some(p));
    orden(&mut t, Orden::Nada);
    captura(&mut t, "zoom");
    orden(&mut t, Orden::Redimensionar);
    captura(&mut t, "dialogo");
}

/// Escalar una imagen pegada con un mouse de 1000 Hz (16 eventos por cuadro) no debe trabarse.
#[test]
fn escalar_lo_pegado_es_fluido() {
    let mut t = abrir(1280, 720);
    let pix: Vec<[u8; 4]> = (0..790 * 493).map(|i| [(i % 255) as u8, (i / 790 % 255) as u8, 90, 255]).collect();
    t.state_mut().copiado = Some((790, 493, pix));
    orden(&mut t, Orden::Pegar);
    let c = t.state_mut().p().doc.seleccion.as_ref().unwrap().caja().unwrap();
    let a = pos(&t, c.x1 as f32, c.y1 as f32);
    t.event(Event::PointerMoved(a));
    t.step();
    boton(&mut t, a, PointerButton::Primary, true, Modifiers::NONE);
    let mut tiempos = vec![];
    for k in 0..30 {
        for j in 0..16 {
            let d = -(k as f32 * 16.0 + j as f32) * 0.5;
            // Directo a la entrada: `event` haria un cuadro por cada uno.
            t.input_mut().events.push(Event::PointerMoved(a + vec2(d, d * 0.6)));
        }
        let ini = std::time::Instant::now();
        t.step();
        tiempos.push(ini.elapsed().as_secs_f64() * 1000.0);
    }
    // Las demas pruebas corren a la vez: los cuadros mas rapidos son los que miden el trabajo real.
    tiempos.sort_by(f64::total_cmp);
    let ms = tiempos[4];
    println!("escalar: {ms:.1} ms por cuadro");
    boton(&mut t, a - vec2(240.0, 144.0), PointerButton::Primary, false, Modifiers::NONE);
    let c2 = t.state_mut().p().doc.seleccion.as_ref().unwrap().caja().unwrap();
    assert!(c2.ancho() < c.ancho() && (c2.x0, c2.y0) == (c.x0, c.y0));
    // Sola tarda unos 8 ms.
    assert!(ms < 60.0, "{ms:.1} ms por cuadro");
}

#[test]
fn el_zoom_no_mueve_lo_que_hay_bajo_el_mouse() {
    use eframe::egui::{MouseWheelUnit, TouchPhase};
    let mut t = abrir(1000, 700);
    // En una esquina es donde antes saltaba.
    for (x, y) in [(3.0, 5.0), (990.0, 690.0), (400.0, 300.0)] {
        orden(&mut t, Orden::ZoomAjustar);
        let p = pos(&t, x, y);
        t.event(Event::PointerMoved(p));
        t.step();
        let [x, y] = t.state_mut().p().vista.a_imagen_exacto(p);
        for signo in [1.0, -1.0, 1.0] {
            for _ in 0..12 {
                t.event(Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    source: eframe::egui::MouseWheelSource::Wheel,
                    delta: vec2(0.0, signo),
                    phase: TouchPhase::Move,
                    modifiers: Modifiers::COMMAND,
                });
                t.step();
                let q = pos(&t, x, y);
                assert!(q.distance(p) <= 0.8, "se movio de {p:?} a {q:?} con zoom {}", t.state_mut().p().vista.zoom);
            }
        }
        // Al parar la rueda no queda inercia.
        let (z, q) = (t.state_mut().p().vista.zoom, pos(&t, x, y));
        assert!(z > 1.0);
        t.run_steps(10);
        assert_eq!((t.state_mut().p().vista.zoom, pos(&t, x, y)), (z, q));
    }
}

#[test]
fn paneles_con_tamano_ajustable() {
    let mut t = abrir(300, 200);
    // «Capas» tambien es un menu: el titulo del panel es el de mas abajo.
    let y = |t: &Harness<App>, n: &'static str| {
        t.get_all_by_label(n).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap()
    };
    let (capas, hist) = (y(&t, "Capas"), y(&t, "Historial"));
    let mover = |t: &mut Harness<App>, a: Pos2, d: eframe::egui::Vec2| {
        t.event(Event::PointerMoved(a));
        t.run_steps(2);
        boton(t, a, PointerButton::Primary, true, Modifiers::NONE);
        for k in 1..=5 {
            t.event(Event::PointerMoved(a + d * (k as f32 / 5.0)));
            t.step();
        }
        boton(t, a + d, PointerButton::Primary, false, Modifiers::NONE);
        t.run_steps(3);
    };
    // Borde entre capas e historial.
    let borde = Pos2::new(1130.0, hist.top() - 7.0);
    mover(&mut t, borde, vec2(0.0, -60.0));
    let h2 = y(&t, "Historial");
    assert!((h2.top() - hist.top() + 60.0).abs() < 3.0, "historial de {} a {}", hist.top(), h2.top());
    // Borde entre color y capas.
    mover(&mut t, Pos2::new(1130.0, capas.top() - 7.0), vec2(0.0, -80.0));
    let c2 = y(&t, "Capas");
    assert!((c2.top() - capas.top() + 80.0).abs() < 3.0, "capas de {} a {}", capas.top(), c2.top());
    // Ancho de la columna.
    let antes = y(&t, "Historial").left();
    mover(&mut t, Pos2::new(antes - 8.0, 400.0), vec2(-120.0, 0.0));
    let ahora = y(&t, "Historial").left();
    assert!((ahora - antes + 120.0).abs() < 3.0, "columna de {antes} a {ahora}");
    captura(&mut t, "paneles");
}

#[test]
fn arrastrar_capas_para_ordenarlas() {
    let mut t = abrir(300, 200);
    for _ in 0..3 {
        orden(&mut t, Orden::CapaNueva);
    }
    let nombres = |t: &mut Harness<App>| {
        t.state_mut().p().doc.capas.iter().map(|c| c.nombre.clone()).collect::<Vec<_>>().join(",")
    };
    assert_eq!(nombres(&mut t), "Fondo,Capa 2,Capa 3,Capa 4");
    let arrastra = |t: &mut Harness<App>, de: &str, a: &str, dy: f32, foto: bool| {
        let (a0, a1) = (t.get_by_label(de).rect().center(), t.get_by_label(a).rect().center() + vec2(0.0, dy));
        t.event(Event::PointerMoved(a0));
        t.run_steps(2);
        boton(t, a0, PointerButton::Primary, true, Modifiers::NONE);
        for k in 1..=6 {
            t.event(Event::PointerMoved(a0 + (a1 - a0) * (k as f32 / 6.0)));
            t.step();
        }
        if foto {
            captura(t, "arrastrar-capa");
        }
        boton(t, a1, PointerButton::Primary, false, Modifiers::NONE);
        t.run_steps(3);
    };
    // De arriba al fondo de todo y de vuelta.
    arrastra(&mut t, "Capa 4", "Capa 2", 8.0, true);
    assert_eq!(nombres(&mut t), "Fondo,Capa 4,Capa 2,Capa 3");
    arrastra(&mut t, "Capa 4", "Capa 3", -8.0, false);
    assert_eq!(nombres(&mut t), "Fondo,Capa 2,Capa 3,Capa 4");
    arrastra(&mut t, "Capa 3", "Capa 3", 4.0, false);
    assert_eq!(nombres(&mut t), "Fondo,Capa 2,Capa 3,Capa 4", "soltar en su sitio no cambia nada");
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    assert_eq!(nombres(&mut t), "Fondo,Capa 4,Capa 2,Capa 3", "se puede deshacer");
}

#[test]
fn panel_de_color() {
    use crate::color::{Tono, a_hex, leer_hex};
    // HSV no pierde precision para ningun color.
    for r in (0..256).step_by(15) {
        for g in (0..256).step_by(5) {
            for b in (0..256).step_by(17) {
                let p = [r as u8, g as u8, b as u8, 200];
                assert_eq!(Tono::de(p).px(), p);
            }
        }
    }
    assert_eq!(leer_hex(&a_hex([1, 171, 255, 9])), Some([1, 171, 255, 9]));
    assert_eq!(leer_hex("#ñ12345"), None);

    let mut t = abrir(300, 200);
    let clic = |t: &mut Harness<App>, n: &str, u: f32, v: f32, b: PointerButton| {
        let r = t.get_by_label(n).rect();
        let p = r.min + vec2(r.width() * u, r.height() * v);
        t.event(Event::PointerMoved(p));
        t.run_steps(2);
        boton(t, p, b, true, Modifiers::NONE);
        boton(t, p, b, false, Modifiers::NONE);
        t.run_steps(2);
    };
    let izq = PointerButton::Primary;
    // Tercer color de la primera fila de la paleta: rojo puro.
    clic(&mut t, "Paleta", 2.5 / 16.0, 0.1, izq);
    assert_eq!(t.state().primario.px(), ROJO);
    clic(&mut t, "Paleta", 11.5 / 16.0, 0.1, PointerButton::Secondary);
    assert_eq!(t.state().secundario.px(), [0, 0x26, 0xFF, 255]);
    // Arriba del todo de la rueda: tono de 90 grados, saturacion completa.
    clic(&mut t, "Rueda de color", 0.5, 0.0, izq);
    let c = t.state().primario;
    assert!((c.h - 0.25).abs() < 0.01 && c.s > 0.99, "{} {}", c.h, c.s);
    t.get_by_label("Más").click();
    t.run_steps(3);
    clic(&mut t, "Verde", 0.0, 0.5, izq);
    assert_eq!(t.state().primario.px()[1], 0);
    // Editar el secundario no toca el primario.
    let antes = t.state().primario.px();
    t.get_by_label("Color secundario").click();
    t.run_steps(2);
    // Las barras de abajo se alcanzan desplazando el panel.
    t.get_by_label("Opacidad del color").scroll_to_me();
    t.run_steps(20);
    clic(&mut t, "Opacidad del color", 0.0, 0.5, izq);
    assert_eq!((t.state().primario.px(), t.state().secundario.px()[3]), (antes, 0));
    t.get_by_label("Rueda de color").scroll_to_me();
    t.run_steps(20);
    t.get_by_label("Cuadro").click();
    t.run_steps(3);
    clic(&mut t, "Cuadro de color", 0.0, 0.0, izq);
    assert_eq!(t.state().secundario.px()[..3], [255; 3]);
    t.get_by_label("Intercambiar colores").click();
    t.run_steps(2);
    assert_eq!(t.state().secundario.px(), antes);
    captura(&mut t, "color");
}

#[test]
fn ajustes_en_segundo_plano() {
    let mut t = abrir(300, 200);
    let ctx = t.ctx.clone();
    // Aplicar sin esperar a la vista previa: se aplica cuando termina, no antes ni a medias.
    t.state_mut().ejecutar(&ctx, Orden::Ajustar(Ajuste::BrilloContraste { brillo: -50.0, contraste: 0.0 }));
    t.run_steps(2);
    t.get_by_label("Aplicar").click();
    for _ in 0..500 {
        t.step();
        if t.state().dialogo.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    assert!(t.state().dialogo.is_none());
    let oscuro = px(&t, 10, 10);
    assert!(oscuro[0] < 210);
    assert_eq!(t.state_mut().p().hist.pasos().last().unwrap().nombre, "Brillo y contraste");
    // Cancelar sin esperar: un resultado que llega tarde no cambia la imagen.
    t.state_mut().ejecutar(&ctx, Orden::Ajustar(Ajuste::Desenfoque { radio: 100.0, borde: Borde::Extender }));
    t.step();
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    std::thread::sleep(std::time::Duration::from_millis(100));
    t.run_steps(3);
    assert_eq!(px(&t, 10, 10), oscuro);
    assert_eq!(t.state_mut().p().hist.pasos().len(), 2);
}

#[test]
fn dialogos_de_los_desenfoques() {
    let mut t = abrir(300, 200);
    t.state_mut().op.diametro = 30.0;
    arrastrar(&mut t, &[(100.0, 40.0), (180.0, 150.0)]);
    let foto = |t: &mut Harness<App>| t.state_mut().p().doc.componer().pixeles();
    let original = foto(&mut t);
    // Se llega por el submenu.
    t.get_by_role_and_label(eframe::egui::Role::Button, "Efectos").click();
    t.run_steps(4);
    t.get_by_label_contains("Desenfoques").hover();
    t.run_steps(30);
    captura(&mut t, "menu-desenfoques");
    t.get_by_label_contains("Desenfoque radial").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Ajuste { ajuste: Ajuste::Radial { .. }, .. })));
    // Mover el centro cambia el resultado y «Restablecer» lo devuelve.
    let antes = foto(&mut t);
    assert_ne!(antes, original);
    let r = t.get_by_label("Centro, recuadro").rect();
    let p = r.min + r.size() * 0.1;
    t.event(Event::PointerMoved(p));
    t.run_steps(2);
    boton(&mut t, p, PointerButton::Primary, true, Modifiers::NONE);
    boton(&mut t, p, PointerButton::Primary, false, Modifiers::NONE);
    t.run_steps(3);
    esperar_calculo(&mut t);
    assert_ne!(foto(&mut t), antes);
    captura(&mut t, "radial");
    t.get_by_label("Restablecer").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    assert_eq!(foto(&mut t), antes);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(foto(&mut t), original);
    // Los demas se abren, cambian la imagen y quedan en el historial con su icono.
    for a in crate::ajustes::DESENFOQUES {
        orden(&mut t, Orden::Ajustar(a));
        assert_ne!(foto(&mut t), original, "{a:?}");
        t.run_steps(3);
        esperar_calculo(&mut t);
        captura(&mut t, &format!("dialogo-{}", a.nombre()));
        t.get_by_label("Aplicar").click();
        t.run_steps(3);
        assert!(t.state().dialogo.is_none());
        let n = t.state_mut().p().hist.pasos().last().unwrap().nombre.clone();
        assert!(n == a.nombre() && crate::iconos::de_paso(&n).is_some(), "{n}");
        orden(&mut t, Orden::Deshacer);
        assert_eq!(foto(&mut t), original);
    }
}

/// Abre la lista que muestra `actual` y elige `opcion`.
fn elegir(t: &mut Harness<App>, actual: &str, opcion: &str) {
    t.get_by_role_and_label(eframe::egui::Role::ComboBox, actual).click();
    t.run_steps(3);
    captura(t, &format!("lista-{opcion}"));
    t.get_by_label(opcion).click();
    t.run_steps(3);
    esperar_calculo(t);
}

#[test]
fn opciones_de_los_desenfoques() {
    let mut t = abrir(300, 200);
    t.state_mut().op.diametro = 30.0;
    arrastrar(&mut t, &[(5.0, 5.0), (290.0, 190.0)]);
    let foto = |t: &mut Harness<App>| t.state_mut().p().doc.componer().pixeles();
    orden(&mut t, Orden::Ajustar(crate::ajustes::DESENFOQUES[0]));
    let antes = foto(&mut t);
    elegir(&mut t, "Bordes", "Transparente");
    assert_ne!(foto(&mut t), antes);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    orden(&mut t, Orden::Ajustar(crate::ajustes::DESENFOQUES[4]));
    let antes = foto(&mut t);
    elegir(&mut t, "Forma", "Hexágono");
    assert_ne!(foto(&mut t), antes);
    captura(&mut t, "lente-hexagono");
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    orden(&mut t, Orden::Ajustar(crate::ajustes::DESENFOQUES[3]));
    let antes = foto(&mut t);
    elegir(&mut t, "Dirección", "Hacia dentro");
    assert_ne!(foto(&mut t), antes);
    captura(&mut t, "zoom-dentro");
}

#[test]
fn dialogos_de_ruido() {
    let mut t = abrir(300, 200);
    let foto = |t: &mut Harness<App>| t.state_mut().p().doc.componer().pixeles();
    let [agregar, reducir] = crate::ajustes::RUIDOS;
    orden(&mut t, Orden::Ajustar(agregar));
    let a = foto(&mut t);
    assert!(a.iter().filter(|p| **p != BLANCO).count() > 20000);
    t.get_by_label("Otro patrón").click();
    t.run_steps(3);
    esperar_calculo(&mut t);
    let b = foto(&mut t);
    assert_ne!(a, b);
    captura(&mut t, "ruido");
    t.get_by_label("Aplicar").click();
    t.run_steps(3);
    assert_eq!(foto(&mut t), b, "se aplica lo que se veia");
    orden(&mut t, Orden::Ajustar(reducir));
    t.get_by_label("Aplicar").click();
    t.run_steps(3);
    let desvio = |v: &[[u8; 4]]| v.iter().map(|p| (255 - p[1] as u64).pow(2)).sum::<u64>();
    assert!(desvio(&foto(&mut t)) < desvio(&b));
    let nombres: Vec<_> = t.state_mut().p().hist.pasos().iter().map(|p| p.nombre.clone()).collect();
    assert_eq!(nombres[1..], ["Agregar ruido", "Reducir ruido"]);
    assert!(nombres.iter().all(|n| crate::iconos::de_paso(n).is_some()));
    captura(&mut t, "ruido-historial");
}

#[test]
fn f11_pide_pantalla_completa() {
    use eframe::egui::ViewportCommand;
    let mut t = abrir(300, 200);
    // Tambien con un dialogo abierto.
    for dialogo in [false, true] {
        if dialogo {
            orden(&mut t, Orden::Nuevo);
        }
        t.key_down(Key::F11);
        let mut pedidos = vec![];
        for _ in 0..3 {
            t.step();
            pedidos.extend(t.output().viewport_output.values().flat_map(|v| v.commands.clone()));
        }
        t.key_up(Key::F11);
        t.step();
        assert_eq!(pedidos.iter().filter(|c| **c == ViewportCommand::Fullscreen(true)).count(), 1, "{pedidos:?}");
    }
}

#[test]
fn teclas_del_portapapeles() {
    let mut t = abrir(300, 200);
    let tecla = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let mut v = [
        tecla(Key::C, Modifiers::COMMAND),
        tecla(Key::X, Modifiers::COMMAND),
        tecla(Key::V, Modifiers::COMMAND),
        tecla(Key::X, Modifiers::COMMAND | Modifiers::SHIFT),
        tecla(Key::V, Modifiers::NONE),
    ];
    let iguales = v[3..].to_vec();
    t.state_mut().teclas_portapapeles(&mut v, false);
    assert_eq!(v[..3], [Event::Copy, Event::Cut, Event::Paste(String::new())]);
    assert_eq!(v[3..], iguales, "Ctrl+Mayus+X recorta y V sola no hace nada");
    // Varias imagenes copiadas a la vez: una capa para cada una.
    let traida = |n: usize| crate::traer::Traida {
        nombre: "x".into(),
        ruta: None,
        doc: Documento::nuevo(20 * n, 20, Some(ROJO)),
    };
    t.state_mut().pegar_traidas(vec![traida(1), traida(2)]);
    t.run_steps(2);
    assert_eq!(t.state_mut().p().doc.capas.len(), 3);
    assert_eq!(px(&t, 150, 100), ROJO);
}

#[test]
fn soltar_imagenes_en_la_ventana() {
    let mut t = abrir(300, 200);
    let traida =
        || crate::traer::Traida { nombre: "gato.png".into(), ruta: None, doc: Documento::nuevo(40, 40, Some(ROJO)) };
    // Con la imagen vacia del principio se abre sin preguntar.
    t.state_mut().soltadas(vec![traida()]);
    t.run_steps(3);
    assert_eq!((t.state().pestanas.len(), t.state_mut().p().doc.w), (2, 40));
    for (boton, pestanas, capas) in [("Agregar como capa", 2, 2), ("Abrir aparte", 3, 1), ("Cancelar", 3, 1)] {
        t.state_mut().soltadas(vec![traida()]);
        t.run_steps(3);
        if boton == "Cancelar" {
            captura(&mut t, "soltar");
        }
        t.get_by_label(boton).click();
        t.run_steps(3);
        assert!(t.state().dialogo.is_none());
        assert_eq!((t.state().pestanas.len(), t.state_mut().p().doc.capas.len()), (pestanas, capas), "{boton}");
    }
}

#[test]
fn se_reajusta_con_la_ventana_hasta_que_se_cambia_el_zoom() {
    let mut t = abrir(1600, 900);
    t.state_mut().herramienta = crate::herramientas::Herramienta::Mover;
    t.run_steps(2);
    let zoom = |t: &mut Harness<App>| t.state_mut().p().vista.zoom;
    let grande = zoom(&mut t);
    t.set_size(eframe::egui::vec2(900.0, 700.0));
    t.run_steps(3);
    let chica = zoom(&mut t);
    assert!(chica < grande * 0.7, "{chica} {grande}");
    // En la barra de estado el texto de ayuda deja sitio a los datos.
    let ayuda = t.get_by_label_contains("Arrastra para mover").rect();
    let datos = t.get_all_by_label("1600 × 900 px").map(|n| n.rect()).find(|r| r.top() > 600.0).unwrap();
    assert!(ayuda.right() <= datos.left(), "{ayuda} {datos}");
    captura(&mut t, "angosta");
    t.state_mut().p().vista.poner_zoom(0.4, None);
    t.set_size(eframe::egui::vec2(1280.0, 800.0));
    t.run_steps(3);
    assert_eq!(zoom(&mut t), 0.4);
}

#[test]
fn iman_al_mover_girar_y_estirar() {
    let mut t = abrir(400, 300);
    t.state_mut().herramienta = H::Mover;
    t.state_mut().p().pegar(100, 60, vec![ROJO; 6000]);
    t.run_steps(3);
    let flotante = |t: &mut Harness<App>| t.state_mut().p().flotante.clone().unwrap();
    let inicial = flotante(&mut t).limites();
    let deshacer = |t: &mut Harness<App>| {
        orden(t, Orden::Deshacer);
        t.state_mut().p().pegar(100, 60, vec![ROJO; 6000]);
        t.run_steps(3);
        assert_eq!(t.state_mut().p().flotante.as_ref().unwrap().limites(), inicial);
    };
    let [[x0, x1], [y0, y1]] = inicial;
    let centro = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // Deja el borde izquierdo a `x` y el de arriba a `y`.
    let a = |x: f32, y: f32| (centro.0 + x - x0, centro.1 + y - y0);

    for zoom in [0.5, 1.0, 4.0] {
        t.state_mut().p().vista.poner_zoom(zoom, None);
        t.state_mut().p().vista.centro = [200.0, 150.0];
        t.run_steps(2);
        // A 5 puntos de pantalla se pega; a 12 queda donde se deja.
        let (cerca, lejos) = ((5.0 / zoom).round(), (12.0 / zoom).round());
        arrastrar(&mut t, &[centro, a(cerca, 40.0)]);
        assert_eq!(flotante(&mut t).limites()[0][0], 0.0, "zoom {zoom}");
        deshacer(&mut t);
        arrastrar(&mut t, &[centro, a(lejos, 40.0)]);
        assert_eq!(flotante(&mut t).limites()[0][0], lejos, "zoom {zoom}");
        deshacer(&mut t);
    }
    t.state_mut().p().vista.poner_zoom(1.0, None);
    t.run_steps(2);

    // Pasar de largo lo suelta, y Ctrl o el menu lo apagan.
    arrastrar(&mut t, &[centro, a(3.0, 40.0), a(-20.0, 40.0)]);
    assert_eq!(flotante(&mut t).limites()[0][0], -20.0);
    deshacer(&mut t);
    arrastrar_con(&mut t, &[centro, a(5.0, 40.0)], PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(flotante(&mut t).limites()[0][0], 5.0);
    deshacer(&mut t);
    t.state_mut().op.iman = false;
    arrastrar(&mut t, &[centro, a(5.0, 40.0)]);
    assert_eq!(flotante(&mut t).limites()[0][0], 5.0);
    t.state_mut().op.iman = true;
    deshacer(&mut t);

    // Estirar la esquina hasta cerca de la derecha; con Mayus sin cambiar la relacion.
    let esquina = (x1, y1);
    arrastrar(&mut t, &[esquina, (395.0, 296.0)]);
    let f = flotante(&mut t);
    assert!((f.limites()[0][1] - 400.0).abs() < 1e-3 && (f.limites()[1][1] - 300.0).abs() < 1e-3);
    deshacer(&mut t);
    let k = (400.0 - x0) / 100.0;
    let cerca = (396.0, y0 + 60.0 * k - 2.0);
    arrastrar_con(&mut t, &[esquina, cerca], PointerButton::Primary, Modifiers::SHIFT);
    let f = flotante(&mut t);
    assert!((f.escala[0] - f.escala[1]).abs() < 1e-5, "{:?}", f.escala);
    assert!((f.limites()[0][1] - 400.0).abs() < 1e-3, "{:?}", f.limites());
    deshacer(&mut t);

    // Girar: el tirador esta 24 puntos por encima. A 88 grados queda en 90 justos.
    let tirador = (centro.0, y0 - 24.0);
    let en = |g: f32| {
        let (s, c) = g.to_radians().sin_cos();
        (centro.0 + 120.0 * s, centro.1 - 120.0 * c)
    };
    for (grados, queda) in [(88.0, 90.0), (43.5, 45.0), (80.0, 80.0), (182.0, 180.0)] {
        arrastrar(&mut t, &[tirador, en(grados)]);
        let angulo = flotante(&mut t).angulo.to_degrees().rem_euclid(360.0);
        assert!((angulo - queda).abs() < 0.6, "{grados}: {angulo}");
        if queda == 90.0 || queda == 180.0 {
            assert_eq!(flotante(&mut t).angulo, f32::to_radians(queda));
            assert!(flotante(&mut t).limites().as_flattened().iter().all(|v| (v - v.round()).abs() < 1e-3));
        }
        deshacer(&mut t);
    }
    arrastrar_con(&mut t, &[tirador, en(88.0)], PointerButton::Primary, Modifiers::CTRL);
    assert!((flotante(&mut t).angulo.to_degrees() - 88.0).abs() < 0.6);
    deshacer(&mut t);

    // Fotos con el boton apretado, para ver las guias y el angulo.
    for (nombre, desde, hasta) in [("iman-guias", centro, a(4.0, 3.0)), ("iman-giro", tirador, en(88.0))] {
        let (p0, p1) = (pos(&t, desde.0, desde.1), pos(&t, hasta.0, hasta.1));
        t.event(Event::PointerMoved(p0));
        t.step();
        boton(&mut t, p0, PointerButton::Primary, true, Modifiers::NONE);
        t.event(Event::PointerMoved(p1));
        t.run_steps(2);
        captura(&mut t, nombre);
        boton(&mut t, p1, PointerButton::Primary, false, Modifiers::NONE);
        deshacer(&mut t);
    }
}

#[test]
fn borde_de_la_rueda_suavizado() {
    let mut t = abrir(300, 200);
    let r = t.get_by_label("Rueda de color").rect();
    captura(&mut t, "rueda");
    let img = t.render().unwrap();
    let ppp = t.ctx.pixels_per_point();
    let fondo = img.get_pixel(((r.left() + 1.0) * ppp) as u32, ((r.top() + 1.0) * ppp) as u32).0;
    let lejos = |p: [u8; 4]| (0..3).map(|i| p[i].abs_diff(fondo[i]) as u32).sum::<u32>();
    // Cuanto cubre cada pixel del borde, mirando en direccion al centro desde afuera.
    let c = r.center();
    let mut parciales = 0;
    for k in 0..24 {
        let a = (k as f32 * 15.0 + 7.0).to_radians();
        let en = |d: f32| {
            let q = (c + vec2(a.cos(), -a.sin()) * d) * ppp;
            lejos(img.get_pixel(q.x as u32, q.y as u32).0)
        };
        let radio = r.width() / 2.0 - 7.0;
        let lleno = en(radio - 2.0);
        assert!(lleno > 90, "{lleno}");
        assert_eq!(en(radio + 2.0), 0, "halo fuera del borde");
        parciales +=
            (-10..=10).map(|i| en(radio + i as f32 * 0.1)).any(|v| v > lleno / 10 && v < lleno * 9 / 10) as u32;
    }
    assert!(parciales >= 18, "el borde sigue cortado: {parciales} de 24");
}

/// Clic en un punto (de 0 a 1) del control con ese nombre.
fn clic_en(t: &mut Harness<App>, n: &str, u: f32, v: f32, b: PointerButton) {
    let r = t.get_by_label(n).rect();
    let p = r.min + vec2(r.width() * u, r.height() * v);
    t.event(Event::PointerMoved(p));
    t.run_steps(2);
    boton(t, p, b, true, Modifiers::NONE);
    boton(t, p, b, false, Modifiers::NONE);
    t.run_steps(2);
}

#[test]
fn muestras_intercambio_y_blanco_y_negro() {
    let mut t = abrir(300, 200);
    let izq = PointerButton::Primary;
    let colores = |t: &Harness<App>| (t.state().primario.px(), t.state().secundario.px());
    // La esquina que las dos muestras comparten es del primario, que va encima.
    clic_en(&mut t, "Color secundario", 0.8, 0.8, izq);
    clic_en(&mut t, "Paleta", 2.5 / 16.0, 0.1, izq);
    assert_eq!(colores(&t), (NEGRO, ROJO), "se edita el secundario");
    clic_en(&mut t, "Paleta", 11.5 / 16.0, 0.1, PointerButton::Secondary);
    let azul = [0, 0x26, 0xFF, 255];
    assert_eq!(colores(&t), (azul, ROJO), "el clic derecho va al otro");
    clic_en(&mut t, "Color primario", 0.9, 0.9, izq);
    clic_en(&mut t, "Paleta", 0.5 / 16.0, 0.3, izq);
    assert_eq!(colores(&t), (BLANCO, ROJO));
    clic_en(&mut t, "Intercambiar colores", 0.5, 0.5, izq);
    assert_eq!(colores(&t), (ROJO, BLANCO));
    clic_en(&mut t, "Volver a blanco y negro", 0.5, 0.5, izq);
    assert_eq!(colores(&t), (NEGRO, BLANCO));
}

#[test]
fn vista_compacta_y_ampliada() {
    let mut t = abrir(300, 200);
    let barras = ["Rojo", "Verde", "Azul", "Tono", "Saturación", "Brillo del color", "Opacidad del color"];
    let hay = |t: &Harness<App>, n: &str| t.query_by_label(n).is_some();
    // Lo que queda por encima del titulo de capas se ve sin desplazarse.
    let visible = |t: &Harness<App>, n: &str| {
        let fin = t.get_all_by_label("Capas").map(|n| n.rect().top()).fold(0.0, f32::max);
        // El titulo de abajo deja un margen de separacion.
        t.get_by_label(n).rect().bottom() < fin - 8.0
    };
    for n in ["Color primario", "Color secundario", "Intercambiar colores", "Volver a blanco y negro", "Más"] {
        assert!(visible(&t, n), "{n}");
    }
    let grupos = ["RGB", "HSV"];
    // «Opacidad» tambien esta en el panel de capas.
    let opacidades = |t: &Harness<App>| t.query_all_by_label("Opacidad").count();
    let solo_capas = opacidades(&t);
    assert!(barras.iter().chain(&grupos).all(|n| !hay(&t, n)) && !hay(&t, "Cuadro"));
    // Con colores ya usados, la paleta y los recientes entran enteros.
    t.run_steps(2);
    arrastrar(&mut t, &[(50.0, 50.0), (100.0, 50.0)]);
    t.run_steps(2);
    assert!(visible(&t, "Rueda de color") && visible(&t, "Paleta") && visible(&t, "Recientes"));
    captura(&mut t, "compacta");
    t.get_by_label("Más").click();
    t.run_steps(3);
    assert!(barras.iter().all(|n| hay(&t, n)) && hay(&t, "Cuadro") && !hay(&t, "Más"));
    assert!(grupos.iter().all(|n| hay(&t, n)) && opacidades(&t) == solo_capas + 1);
    captura(&mut t, "ampliada");
    // El codigo escrito a mano cambia el color.
    t.get_by_label("#").click();
    t.run_steps(2);
    tecla(&mut t, Modifiers::COMMAND, Key::A);
    t.event(Event::Text("FF000080".into()));
    t.run_steps(3);
    assert_eq!(t.state().primario.px(), [255, 0, 0, 128]);
    t.get_by_label("Menos").click();
    t.run_steps(3);
    assert!(barras.iter().all(|n| !hay(&t, n)) && hay(&t, "Más"));
    // Capturas en los anchos extremos, compacta y ampliada.
    if std::env::var("CAPTURAS").is_ok() {
        t.state_mut().primario.poner([33, 150, 243, 160]);
        for (nombre, dx) in [("angosta", 60.0), ("ancha", -220.0)] {
            let borde = Pos2::new(t.get_by_label("Historial").rect().left() - 8.0, 400.0);
            t.event(Event::PointerMoved(borde));
            t.run_steps(2);
            boton(&mut t, borde, PointerButton::Primary, true, Modifiers::NONE);
            for k in 1..=4 {
                t.event(Event::PointerMoved(borde + vec2(dx * k as f32 / 4.0, 0.0)));
                t.step();
            }
            boton(&mut t, borde + vec2(dx, 0.0), PointerButton::Primary, false, Modifiers::NONE);
            t.run_steps(3);
            captura(&mut t, &format!("{nombre}-compacta"));
            t.get_by_label("Más").click();
            t.run_steps(3);
            captura(&mut t, &format!("{nombre}-ampliada"));
            t.set_size(vec2(1280.0, 1400.0));
            t.run_steps(3);
            // Se estira el panel de color para verlo entero.
            let y = t.get_all_by_label("Capas").map(|n| n.rect().top()).fold(0.0, f32::max) - 7.0;
            let x = t.get_by_label("Historial").rect().left() + 60.0;
            t.event(Event::PointerMoved(Pos2::new(x, y)));
            t.run_steps(2);
            boton(&mut t, Pos2::new(x, y), PointerButton::Primary, true, Modifiers::NONE);
            t.event(Event::PointerMoved(Pos2::new(x, 900.0)));
            t.run_steps(2);
            boton(&mut t, Pos2::new(x, 900.0), PointerButton::Primary, false, Modifiers::NONE);
            t.run_steps(3);
            captura(&mut t, &format!("{nombre}-entera"));
            boton(&mut t, Pos2::new(x, 900.0), PointerButton::Primary, true, Modifiers::NONE);
            t.event(Event::PointerMoved(Pos2::new(x, y)));
            t.run_steps(2);
            boton(&mut t, Pos2::new(x, y), PointerButton::Primary, false, Modifiers::NONE);
            t.set_size(vec2(1280.0, 800.0));
            t.run_steps(3);
            t.get_by_label("Menos").click();
            t.run_steps(3);
        }
    }
    // En gris o negro no se pierde el tono.
    t.state_mut().primario.h = 0.6;
    t.state_mut().primario.poner([90, 90, 90, 255]);
    assert_eq!(t.state().primario.h, 0.6);
}

#[test]
fn el_panel_de_color_crece_con_mas() {
    let mut t = abrir(300, 200);
    let capas = |t: &Harness<App>| t.get_by_label("Mezcla").rect().top();
    let antes = capas(&t);
    t.get_by_label("Más").click();
    t.run_steps(4);
    assert!(capas(&t) > antes + 40.0);
    captura(&mut t, "color-mas");
    t.get_by_label("Menos").click();
    t.run_steps(4);
    assert_eq!(capas(&t), antes);
}

fn nueva<'a>(t: &'a Harness<App>) -> &'a crate::nueva::Nueva {
    match &t.state().dialogo {
        Some(Dialogo::Nuevo(n)) => n,
        _ => panic!("no esta el dialogo de imagen nueva"),
    }
}

/// Reemplaza el texto del campo y sigue en el.
fn escribir(t: &mut Harness<App>, campo: &str, texto: &str) {
    t.get_by_label(campo).click();
    t.run_steps(2);
    tecla(t, Modifiers::COMMAND, Key::A);
    t.event(Event::Text(texto.into()));
    t.run_steps(2);
}

fn elegir_en_nueva(t: &mut Harness<App>, lista: &str, opcion: &str) {
    t.get_by_label(lista).click();
    t.run_steps(3);
    // El panel de color tiene nombres parecidos: vale la opcion que esta sobre el dialogo.
    t.get_all_by_label_contains(opcion).find(|n| n.rect().right() < 980.0).unwrap().click();
    t.run_steps(3);
}

#[test]
fn imagen_nueva_con_teclado() {
    let mut t = abrir(300, 200);
    tecla(&mut t, Modifiers::COMMAND, Key::N);
    t.run_steps(3);
    captura(&mut t, "nueva");
    // El foco empieza en el ancho con todo seleccionado; Tab pasa al alto y Enter crea.
    t.event(Event::Text("640".into()));
    t.run_steps(2);
    tecla(&mut t, Modifiers::NONE, Key::Tab);
    t.event(Event::Text("480".into()));
    t.run_steps(2);
    assert_eq!(nueva(&t).m.px, [640, 480]);
    tecla(&mut t, Modifiers::NONE, Key::Enter);
    assert!(t.state().dialogo.is_none());
    let d = &t.state_mut().p().doc;
    assert_eq!((d.w, d.h, d.ppp), (640, 480, 96.0));
    // Se abre con lo ultimo que se uso, y Esc cancela.
    orden(&mut t, Orden::Nuevo);
    assert_eq!(nueva(&t).m.px, [640, 480]);
    let n = t.state().pestanas.len();
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_none());
    assert_eq!(t.state().pestanas.len(), n);
}

#[test]
fn imagen_nueva_unidades_y_resolucion() {
    let mut t = abrir(300, 200);
    orden(&mut t, Orden::Nuevo);
    // 25,4 cm a 96 ppp son 960 px.
    escribir(&mut t, "Ancho impreso", "25,4");
    assert_eq!(nueva(&t).m.px, [960, 720]);
    escribir(&mut t, "Alto impreso", "12.7");
    assert_eq!(nueva(&t).m.px, [960, 480]);
    // La resolucion conserva el tamano de impresion, tambien escribiendo cifra a cifra.
    escribir(&mut t, "Valor de resolución", "300");
    assert_eq!(nueva(&t).m.px, [3000, 1500]);
    escribir(&mut t, "Valor de resolución", "96");
    assert_eq!(nueva(&t).m.px, [960, 480]);
    elegir_en_nueva(&mut t, "Unidad de impresión", "pulgadas");
    escribir(&mut t, "Ancho impreso", "2");
    assert_eq!(nueva(&t).m.px[0], 192);
    elegir_en_nueva(&mut t, "Unidad de resolución", "píxeles/cm");
    assert_eq!((nueva(&t).m.px[0], nueva(&t).m.ppp), (192, 96.0), "cambiar de unidad no cambia nada");
    escribir(&mut t, "Valor de resolución", "100");
    assert_eq!((nueva(&t).m.ppp, nueva(&t).m.px[0]), (254.0, 508));
    // Pasar por los campos sin escribir no cambia nada.
    let antes = nueva(&t).m;
    t.get_by_label("Valor de resolución").click();
    t.run_steps(2);
    for _ in 0..6 {
        tecla(&mut t, Modifiers::NONE, Key::Tab);
    }
    assert_eq!(nueva(&t).m, antes);
}

#[test]
fn imagen_nueva_proporcion_predefinidos_y_girar() {
    let mut t = abrir(300, 200);
    t.state_mut().copiado = Some((790, 493, vec![ROJO; 790 * 493]));
    orden(&mut t, Orden::Nuevo);
    assert_eq!(nueva(&t).m.px, [790, 493], "empieza con lo copiado");
    elegir_en_nueva(&mut t, "Tamaño predefinido", "Full HD");
    assert_eq!(nueva(&t).m.px, [1920, 1080]);
    t.get_by_label("Mantener proporción").click();
    t.run_steps(2);
    escribir(&mut t, "Ancho en píxeles", "1280");
    assert_eq!(nueva(&t).m.px, [1280, 720]);
    escribir(&mut t, "Alto en píxeles", "1080");
    assert_eq!(nueva(&t).m.px, [1920, 1080]);
    t.get_by_label("Ancho ↔ Alto").click();
    t.run_steps(2);
    assert_eq!(nueva(&t).m.px, [1080, 1920]);
    escribir(&mut t, "Ancho en píxeles", "90");
    assert_eq!(nueva(&t).m.px, [90, 160]);
    // Con la proporcion fija, el otro lado tampoco pasa del tope.
    escribir(&mut t, "Ancho en píxeles", "99999");
    assert_eq!(nueva(&t).m.px, [9216, 16384]);
    t.get_by_label("Mantener proporción").click();
    t.run_steps(2);
    for (opcion, px) in [
        ("A4", [794, 1123]),
        ("Carta", [816, 1056]),
        ("Cuadrado", [1080, 1080]),
        ("Tamaño del portapapeles", [790, 493]),
        ("Igual que la imagen actual", [300, 200]),
        ("4K", [3840, 2160]),
    ] {
        elegir_en_nueva(&mut t, "Tamaño predefinido", opcion);
        assert_eq!(nueva(&t).m.px, px, "{opcion}");
    }
    // Esc con la lista abierta solo cierra la lista.
    t.get_by_label("Tamaño predefinido").click();
    t.run_steps(3);
    captura(&mut t, "nueva-lista");
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert_eq!(nueva(&t).m.px, [3840, 2160]);
    // El papel enorme se limita y se avisa.
    escribir(&mut t, "Ancho impreso", "900");
    assert_eq!(nueva(&t).m.px[0], 16384);
    captura(&mut t, "nueva-aviso");
    t.get_by_label_contains("Se limitó");
}

#[test]
fn imagen_nueva_fondos() {
    let mut t = abrir(300, 200);
    t.state_mut().secundario.poner(ROJO);
    for (fondo, color) in [("Transparente", [0; 4]), ("Color secundario", ROJO), ("Blanco", BLANCO)] {
        orden(&mut t, Orden::Nuevo);
        elegir_en_nueva(&mut t, "Color de fondo", fondo);
        if fondo == "Color secundario" {
            captura(&mut t, "nueva-secundario");
        }
        t.get_by_label("Crear").click();
        t.run_steps(3);
        assert_eq!(px(&t, 5, 5), color, "{fondo}");
    }
}

#[test]
fn imagen_nueva_portapapeles_que_llega_tarde() {
    let mut t = abrir(300, 200);
    let llega = |t: &mut Harness<App>, px| {
        let Some(Dialogo::Nuevo(n)) = &mut t.state_mut().dialogo else { panic!() };
        n.simular_portapapeles(px);
        t.run_steps(3);
    };
    orden(&mut t, Orden::Nuevo);
    llega(&mut t, [800, 600]);
    assert_eq!(nueva(&t).m.px, [800, 600]);
    // El ancho sigue seleccionado entero: escribir lo reemplaza.
    t.event(Event::Text("50".into()));
    t.run_steps(2);
    assert_eq!(nueva(&t).m.px, [50, 600]);
    // Lo que ya se escribio no se pisa.
    llega(&mut t, [40, 40]);
    assert_eq!(nueva(&t).m.px, [50, 600]);
}

#[test]
fn los_errores_se_entienden() {
    use crate::traer::Fallo;
    let mut t = abrir(300, 200);
    let dir = std::env::temp_dir().join(format!("pintwea-fallos-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let video = dir.join("vacaciones.mp4");
    std::fs::write(&video, b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2").unwrap();
    let ctx = t.ctx.clone();
    t.state_mut().abrir(&ctx, video);
    for _ in 0..200 {
        if t.state().dialogo.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        t.step();
    }
    t.run_steps(2);
    t.get_by_label("No se pudo abrir «vacaciones.mp4»");
    t.get_by_label_contains("Es un video, no una imagen");
    captura(&mut t, "error");
    // Otro fallo igual se suma al que ya se ve.
    let otro = Fallo { que: "notas.txt".into(), motivo: "Es un archivo de texto, no una imagen.".into() };
    t.state_mut().fallar("abrir", vec![otro.clone()]);
    t.run_steps(2);
    t.get_by_label("No se pudieron abrir 2 archivos");
    captura(&mut t, "errores");
    t.get_by_label("Entendido").click();
    t.run_steps(2);
    assert!(t.state().dialogo.is_none());
    // Con otro dialogo abierto no lo pisa.
    orden(&mut t, Orden::TamanoLienzo);
    t.state_mut().fallar("abrir", vec![otro]);
    t.run_steps(2);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Lienzo { .. })));
    t.get_by_label_contains("No se pudo abrir «notas.txt»: Es un archivo de texto");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pegar_algo_mas_grande_que_el_lienzo() {
    let traida = |w, h| crate::traer::Traida::de_pixeles(w, h, &vec![ROJO; w * h]);
    let tam = |t: &mut Harness<App>| (t.state_mut().p().doc.w, t.state_mut().p().doc.h);
    let mut t = abrir(300, 200);
    // Si entra justo no se pregunta.
    t.state_mut().pegar_o_preguntar(vec![traida(300, 200)]);
    assert!(t.state().dialogo.is_none());
    orden(&mut t, Orden::Deshacer);
    for (medida, boton, queda) in [
        ((500, 100), "Agrandar ancho", (500, 200)),
        ((100, 350), "Agrandar alto", (300, 350)),
        ((500, 350), "Agrandar lienzo", (500, 350)),
        ((500, 350), "Dejarlo igual", (300, 200)),
    ] {
        t.state_mut().pegar_o_preguntar(vec![traida(medida.0, medida.1)]);
        t.run_steps(3);
        assert_eq!(t.state_mut().p().doc.capas.len(), 1, "todavia no se pego");
        if boton == "Agrandar ancho" {
            captura(&mut t, "agrandar");
        }
        t.get_by_label(boton).click();
        t.run_steps(3);
        assert_eq!(tam(&mut t), queda, "{boton}");
        assert_eq!(t.state_mut().p().doc.capas.len(), 2);
        if boton == "Agrandar ancho" {
            // El fondo sigue opaco y la imagen queda entera.
            assert_eq!((px(&t, 499, 199), px(&t, 0, 100), px(&t, 499, 100)), (BLANCO, ROJO, ROJO));
        }
        // Agrandar y pegar se deshacen juntos.
        orden(&mut t, Orden::Deshacer);
        assert_eq!((tam(&mut t), t.state_mut().p().doc.capas.len()), ((300, 200), 1), "{boton}");
    }
    // Cancelar no toca nada.
    t.state_mut().pegar_o_preguntar(vec![traida(500, 350)]);
    t.run_steps(2);
    tecla(&mut t, Modifiers::NONE, Key::Escape);
    assert!(t.state().dialogo.is_none());
    assert_eq!((tam(&mut t), t.state_mut().p().doc.capas.len()), ((300, 200), 1));
    // Lo que se suelta con el mouse usa sus propias opciones y no pregunta por el tamano.
    t.state_mut().p().editar("x", |_| true);
    t.state_mut().soltadas(vec![traida(500, 350)]);
    t.run_steps(3);
    t.get_by_label("Agregar como capa").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    assert_eq!((tam(&mut t), t.state_mut().p().doc.capas.len()), ((300, 200), 2));
}

#[test]
fn pestanas_con_vista_previa() {
    let mut t = abrir(300, 200);
    let a = t.state_mut();
    a.agregar(
        "vertical con un nombre larguisimo que no entra.png".into(),
        None,
        Documento::nuevo(200, 900, Some(ROJO)),
    );
    a.agregar("transparente".into(), None, Documento::nuevo(400, 300, None));
    t.run_steps(3);
    t.state_mut().op.diametro = 60.0;
    arrastrar(&mut t, &[(50.0, 50.0), (350.0, 250.0)]);
    t.run_steps(2);
    captura(&mut t, "pestanas");
    t.get_by_label("prueba").click();
    t.run_steps(3);
    assert_eq!(t.state().actual, 0);
    t.get_by_label("Cerrar prueba").click();
    t.run_steps(3);
    assert_eq!(t.state().pestanas.len(), 2);
    t.get_by_label("transparente •").click();
    t.run_steps(3);
    assert_eq!(t.state_mut().p().nombre, "transparente");
    t.get_by_label("Cerrar transparente").click();
    t.run_steps(3);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Cerrar(_))), "con cambios se pregunta");
}
