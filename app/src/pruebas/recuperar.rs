use super::*;
use crate::recordar::{Ajustes, Carpetas};
use crate::recuperar::{Plazos, buscar, escribir, leer};
use std::fs;
use std::io::Cursor;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Temporal(PathBuf);

impl Temporal {
    fn nuevo(nombre: &str) -> Self {
        let d = std::env::temp_dir().join(format!("pintwea-rec-{nombre}-{}", std::process::id()));
        _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn copias(&self) -> PathBuf {
        self.0.join("estado/pintwea/recuperacion")
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn rapido() -> Plazos {
    let ms = Duration::from_millis;
    Plazos { quieto: ms(20), minimo: ms(0), tope: ms(200), ..Plazos::default() }
}

/// Como arranca la de verdad: la memoria se activa antes del primer cuadro.
fn sesion(d: &Temporal, plazos: Plazos) -> Harness<'static, App> {
    let carpetas = Carpetas::en(&d.0);
    let mut t = Harness::builder().with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut a = App::nueva(&cc.egui_ctx, vec![]);
        a.activar_memoria(&cc.egui_ctx, Some(carpetas), Some(plazos));
        a.pestanas.clear();
        a.agregar("prueba".into(), None, Documento::nuevo(300, 200, Some(BLANCO)));
        a
    });
    t.run_steps(3);
    t
}

/// Los hilos avisan cuando pueden.
fn esperar(t: &mut Harness<App>, mut listo: impl FnMut(&mut App) -> bool) {
    for _ in 0..600 {
        t.step();
        if listo(t.state_mut()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no termino a tiempo");
}

fn reposar(t: &mut Harness<App>) {
    for _ in 0..30 {
        t.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Los archivos con esa extension en todas las sesiones.
fn hallar(d: &Temporal, ext: &str) -> Vec<PathBuf> {
    let dentro = |c: &Path| fs::read_dir(c).into_iter().flatten().map(|e| e.unwrap().path()).collect::<Vec<_>>();
    let mut v: Vec<PathBuf> = dentro(&d.copias()).iter().flat_map(|s| dentro(s)).collect();
    v.retain(|a| a.extension().is_some_and(|e| e == ext));
    v
}

fn ofrece(a: &mut App) -> bool {
    matches!(a.dialogo, Some(Dialogo::Recuperar(_)))
}

fn trazo(t: &mut Harness<App>, y: f32) {
    arrastrar(t, &[(50.0, y), (250.0, y)]);
}

/// Dibuja, espera la copia y corta sin salida normal.
fn dejar_copia(d: &Temporal, nombre: &str) {
    let antes = hallar(d, "copia").len();
    let mut t = sesion(d, rapido());
    t.state_mut().dialogo = None;
    t.state_mut().p().nombre = nombre.into();
    trazo(&mut t, 50.0);
    esperar(&mut t, |_| hallar(d, "copia").len() > antes);
}

#[test]
fn solo_copia_lo_que_cambia_y_lo_quita() {
    let d = Temporal::nuevo("cambios");
    let mut t = sesion(&d, rapido());
    reposar(&mut t);
    assert!(hallar(&d, "copia").is_empty(), "una imagen sin tocar no se copia");
    trazo(&mut t, 50.0);
    esperar(&mut t, |_| hallar(&d, "copia").len() == 1);
    let copia = hallar(&d, "copia")[0].clone();
    let permisos = |r: &Path| fs::metadata(r).unwrap().permissions().mode() & 0o777;
    assert_eq!((permisos(&copia), permisos(copia.parent().unwrap()), permisos(&d.copias())), (0o600, 0o700, 0o700));
    let inodo = fs::metadata(&copia).unwrap().ino();
    reposar(&mut t);
    assert_eq!(fs::metadata(&copia).unwrap().ino(), inodo, "sin cambios no se reescribe");
    trazo(&mut t, 80.0);
    esperar(&mut t, |_| fs::metadata(&copia).unwrap().ino() != inodo);
    assert!(hallar(&d, "tmp").is_empty());
    // Deshacer hasta lo guardado.
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    tecla(&mut t, Modifiers::COMMAND, Key::Z);
    esperar(&mut t, |_| !copia.exists());
    // Guardar.
    trazo(&mut t, 50.0);
    esperar(&mut t, |_| copia.exists());
    t.state_mut().p().ruta = Some(d.0.join("dibujo.png"));
    orden(&mut t, Orden::Guardar);
    esperar(&mut t, |a| !a.p().hist.modificado() && !copia.exists());
    // Cerrar descartando.
    trazo(&mut t, 90.0);
    esperar(&mut t, |_| hallar(&d, "copia").len() == 1);
    orden(&mut t, Orden::Cerrar);
    t.get_by_label("No guardar").click();
    esperar(&mut t, |_| hallar(&d, "copia").is_empty());
}

#[test]
fn salir_normal_no_deja_nada() {
    let d = Temporal::nuevo("salir");
    let mut t = sesion(&d, rapido());
    trazo(&mut t, 50.0);
    esperar(&mut t, |_| hallar(&d, "copia").len() == 1);
    // «Salir sin guardar».
    t.state_mut().salir = true;
    t.state_mut().terminar_memoria();
    drop(t);
    assert_eq!(fs::read_dir(d.copias()).unwrap().count(), 0);
}

#[test]
fn salida_sin_confirmar_conserva_las_copias() {
    let d = Temporal::nuevo("sinconfirmar");
    let mut t = sesion(&d, Plazos::default());
    trazo(&mut t, 50.0);
    // Aun no le tocaba copiar: se hace al terminar.
    assert!(hallar(&d, "copia").is_empty());
    t.state_mut().terminar_memoria();
    drop(t);
    assert_eq!(hallar(&d, "copia").len(), 1);
}

#[test]
fn recupera_tras_un_final_brusco() {
    let d = Temporal::nuevo("brusco");
    let original = d.0.join("Vacaciones ñ.png");
    {
        let mut t = sesion(&d, rapido());
        let p = t.state_mut().p();
        p.nombre = "Vacaciones ñ.png".into();
        p.ruta = Some(original.clone());
        trazo(&mut t, 50.0);
        orden(&mut t, Orden::CapaNueva);
        t.state_mut().primario.poner(ROJO);
        trazo(&mut t, 100.0);
        let p = t.state_mut().p();
        p.doc.capas[1].opacidad = 128;
        p.registrar("Opacidad de capa");
        t.step();
        esperar(&mut t, |_| hallar(&d, "copia").iter().any(|c| copia_tiene(c, 128)));
    }
    assert_eq!(hallar(&d, "copia").len(), 1);
    let vieja = hallar(&d, "copia")[0].clone();
    let mut t = sesion(&d, rapido());
    esperar(&mut t, ofrece);
    t.run_steps(3);
    captura(&mut t, "recuperar");
    t.get_by_label("Recuperar").click();
    esperar(&mut t, |a| a.pestanas.iter().any(|p| p.nombre == "Vacaciones ñ.png"));
    t.run_steps(3);
    captura(&mut t, "recuperada");
    assert_eq!(t.state().pestanas.len(), 1, "reemplaza a la imagen vacia");
    let p = t.state_mut().p();
    assert_eq!((p.doc.capas.len(), p.doc.activa, p.doc.capas[1].opacidad), (2, 1, 128));
    assert_eq!(p.ruta.as_ref(), Some(&original));
    assert!(p.hist.modificado());
    assert_eq!(px(&t, 150, 50), NEGRO);
    assert_eq!(px(&t, 150, 100), [255, 127, 127, 255]);
    // La copia paso a la sesion nueva y la vieja desaparecio.
    esperar(&mut t, |_| !vieja.parent().unwrap().exists());
    assert_eq!(hallar(&d, "copia").len(), 1);
    // Guardar va al archivo original (con capas pregunta, asi que se juntan antes).
    orden(&mut t, Orden::Aplanar);
    orden(&mut t, Orden::Guardar);
    esperar(&mut t, |a| !a.p().hist.modificado() && hallar(&d, "copia").is_empty());
    assert!(original.is_file());
}

fn copia_tiene(c: &Path, opacidad: u8) -> bool {
    fs::File::open(c)
        .ok()
        .and_then(|mut f| leer(&mut f).ok())
        .is_some_and(|d| d.capas.last().unwrap().opacidad == opacidad)
}

#[test]
fn dos_ventanas_no_se_molestan() {
    let d = Temporal::nuevo("dos");
    let mut a = sesion(&d, rapido());
    trazo(&mut a, 50.0);
    esperar(&mut a, |_| hallar(&d, "copia").len() == 1);
    let mut b = sesion(&d, rapido());
    reposar(&mut b);
    assert!(b.state().dialogo.is_none(), "lo de una ventana abierta no se ofrece");
    trazo(&mut b, 80.0);
    esperar(&mut b, |_| hallar(&d, "copia").len() == 2);
    b.state_mut().salir = true;
    b.state_mut().terminar_memoria();
    drop(b);
    assert_eq!(hallar(&d, "copia").len(), 1, "salir solo borra lo propio");
    // Y si una muere, otra la ofrece; mientras la ofrece, una tercera no.
    drop(a);
    let mut c = sesion(&d, rapido());
    esperar(&mut c, ofrece);
    let mut e = sesion(&d, rapido());
    reposar(&mut e);
    assert!(e.state().dialogo.is_none());
}

#[test]
fn mas_tarde_conserva_y_descartar_borra() {
    let d = Temporal::nuevo("tarde");
    dejar_copia(&d, "uno");
    dejar_copia_junto(&d, "dos");
    let mut t = sesion(&d, rapido());
    esperar(&mut t, ofrece);
    t.run_steps(3);
    captura(&mut t, "recuperar-dos");
    t.get_by_label("Más tarde").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    drop(t);
    assert_eq!(hallar(&d, "copia").len(), 2);
    let mut t = sesion(&d, rapido());
    esperar(&mut t, ofrece);
    t.run_steps(3);
    // Sin marcar «uno» solo se descarta «dos».
    t.get_by_label("Elegir uno").click();
    t.run_steps(3);
    t.get_by_label("Descartar").click();
    t.run_steps(3);
    assert!(ofrece(t.state_mut()));
    assert_eq!(hallar(&d, "copia").len(), 1);
    // Lo que no se marco sigue sin marcar, para no borrarlo de un segundo clic.
    t.get_by_label("Elegir uno").click();
    t.run_steps(3);
    t.get_by_label("Descartar").click();
    t.run_steps(3);
    assert!(t.state().dialogo.is_none());
    assert!(hallar(&d, "copia").is_empty());
}

#[test]
fn una_copia_cortada_se_dice_y_las_demas_se_recuperan() {
    let d = Temporal::nuevo("cortada");
    dejar_copia(&d, "rota");
    let rota = hallar(&d, "copia")[0].clone();
    let largo = fs::metadata(&rota).unwrap().len();
    fs::OpenOptions::new().write(true).open(&rota).unwrap().set_len(largo - 40).unwrap();
    dejar_copia_junto(&d, "sana");
    let mut t = sesion(&d, rapido());
    esperar(&mut t, ofrece);
    t.run_steps(3);
    captura(&mut t, "recuperar-danada");
    t.get_by_label("Recuperar").click();
    esperar(&mut t, |a| {
        matches!(a.dialogo, Some(Dialogo::Error { .. })) && a.pestanas.iter().any(|p| p.nombre == "sana")
    });
    t.run_steps(3);
    captura(&mut t, "recuperar-error");
    assert!(!t.state().pestanas.iter().any(|p| p.nombre == "rota"));
    assert_eq!(hallar(&d, "danada").len(), 1);
    drop(t);
    let mut t = sesion(&d, rapido());
    esperar(&mut t, ofrece);
    let Some(Dialogo::Recuperar(v)) = &t.state().dialogo else { unreachable!() };
    assert_eq!(v.len(), 1, "la dañada no se vuelve a ofrecer");
}

/// Otra copia sin que la sesion nueva se quede con la anterior.
fn dejar_copia_junto(d: &Temporal, nombre: &str) {
    let antes = hallar(d, "copia").len();
    let mut t = sesion(d, rapido());
    esperar(&mut t, ofrece);
    t.run_steps(3);
    t.get_by_label("Más tarde").click();
    t.run_steps(3);
    t.state_mut().p().nombre = nombre.into();
    trazo(&mut t, 50.0);
    esperar(&mut t, |_| hallar(d, "copia").len() > antes);
}

#[test]
fn caducan_y_no_pasan_del_tope() {
    let d = Temporal::nuevo("tope");
    for n in ["a", "b", "c"] {
        let s = d.copias().join(n);
        fs::create_dir_all(&s).unwrap();
        let mut f = fs::File::create(s.join("1.copia")).unwrap();
        escribir(&mut f, n, None, &Documento::nuevo(64, 64, Some(BLANCO))).unwrap();
    }
    let largo = fs::metadata(hallar(&d, "copia")[0].clone()).unwrap().len();
    let v = buscar(&d.copias(), &Plazos { maximo: largo * 2, ..Plazos::default() });
    assert_eq!((v.len(), hallar(&d, "copia").len()), (2, 2));
    drop(v);
    std::thread::sleep(Duration::from_millis(20));
    let v = buscar(&d.copias(), &Plazos { vejez: Duration::from_millis(1), ..Plazos::default() });
    assert!(v.is_empty());
    assert_eq!(fs::read_dir(d.copias()).unwrap().count(), 0);
}

#[test]
fn el_formato_va_y_vuelve() {
    let (w, h) = (200, 150);
    let ruido: Vec<[u8; 4]> = (0..w * h).map(|i| ((i as u32).wrapping_mul(2654435761)).to_le_bytes()).collect();
    let rayas: Vec<[u8; 4]> = (0..w * h).map(|i| if i / w % 7 == 0 { ROJO } else { [0; 4] }).collect();
    let mut doc = Documento::nuevo(w, h, Some(BLANCO));
    for (n, pix) in [("ruido", &ruido), ("rayas", &rayas)] {
        doc.capas.push(nucleo::Capa::desde_pixeles(n, w, h, pix));
    }
    doc.capas.push(nucleo::Capa::nueva("vacía", w, h));
    (doc.capas[1].mezcla, doc.capas[2].visible, doc.activa, doc.ppp) = (nucleo::Mezcla::Trama, false, 2, 300.0);
    let mut v = Cursor::new(vec![]);
    escribir(&mut v, "a", None, &doc).unwrap();
    let v = v.into_inner();
    let r = leer(&mut &v[..]).unwrap();
    assert_eq!((r.w, r.h, r.activa, r.ppp, r.capas.len()), (w, h, 2, 300.0, 4));
    for (a, b) in doc.capas.iter().zip(&r.capas) {
        assert_eq!((&a.nombre, a.visible, a.opacidad, a.mezcla), (&b.nombre, b.visible, b.opacidad, b.mezcla));
        assert!(a.pixeles() == b.pixeles(), "{}", a.nombre);
    }
    for n in (0..v.len()).step_by(997).chain([v.len() - 1]) {
        assert!(leer(&mut &v[..n]).is_err(), "cortada en {n}");
    }
    // Basura en cualquier sitio: error o imagen, nunca un panico.
    for n in (0..v.len()).step_by(211) {
        let mut m = v.clone();
        m[n] = !m[n];
        _ = leer(&mut &m[..]);
    }
}

#[test]
fn recientes_en_orden_con_tope_y_archivos_que_faltan() {
    let d = Temporal::nuevo("recientes");
    let rutas: Vec<PathBuf> = (0..12).map(|i| d.0.join(format!("foto {i}.png"))).collect();
    for r in &rutas {
        nucleo::archivo::guardar(&Documento::nuevo(8, 8, Some(BLANCO)), r).unwrap();
    }
    let mut t = sesion(&d, rapido());
    for r in &rutas {
        t.state_mut().anotar_reciente(r);
    }
    t.state_mut().anotar_reciente(&rutas[5]);
    let v = t.state().memoria.recientes.clone();
    assert_eq!((v.len(), &v[0], &v[1], v.contains(&rutas[1])), (10, &rutas[5], &rutas[11], false));
    drop(t);
    fs::remove_file(&rutas[11]).unwrap();
    let mut t = sesion(&d, rapido());
    assert_eq!(t.state().memoria.recientes, v, "se recuerdan");
    t.get_by_role_and_label(eframe::egui::Role::Button, "Archivo").click();
    t.run_steps(4);
    t.get_by_label_contains("Abrir reciente").hover();
    t.run_steps(6);
    captura(&mut t, "recientes");
    t.get_by_label("foto 11.png").click();
    t.run_steps(4);
    assert!(matches!(t.state().dialogo, Some(Dialogo::Error { .. })));
    captura(&mut t, "recientes-falta");
    assert!(!t.state().memoria.recientes.contains(&rutas[11]));
    t.get_by_label("Entendido").click();
    t.run_steps(3);
    let ctx = t.ctx.clone();
    t.state_mut().abrir_reciente(&ctx, rutas[5].clone());
    esperar(&mut t, |a| a.p().nombre == "foto 5.png");
    t.get_by_role_and_label(eframe::egui::Role::Button, "Archivo").click();
    t.run_steps(4);
    t.get_by_label_contains("Abrir reciente").hover();
    t.run_steps(6);
    t.get_by_label("Vaciar lista").click();
    t.run_steps(4);
    drop(t);
    assert!(sesion(&d, rapido()).state().memoria.recientes.is_empty());
}

#[test]
fn ajustes_se_recuerdan_y_los_rotos_no_estorban() {
    let d = Temporal::nuevo("ajustes");
    let config = d.0.join("config/pintwea");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("ajustes"), b"\xff\0ventana=axb\nalto_color=nan\nancho_paneles=-3\n???").unwrap();
    // Una carpeta donde deberia haber un archivo.
    fs::create_dir(config.join("recientes")).unwrap();
    let mut t = sesion(&d, rapido());
    assert_eq!(t.state().memoria.ajustes.ancho_paneles, None);
    // Estirar la columna y el panel de color, y abrirlo con «Más».
    t.state_mut().color.mas = true;
    t.run_steps(3);
    let y = |t: &Harness<App>, n: &'static str| {
        t.get_all_by_label(n).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap()
    };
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
    let c = y(&t, "Capas");
    mover(&mut t, Pos2::new(1130.0, c.top() - 7.0), vec2(0.0, -70.0));
    let h = y(&t, "Historial");
    mover(&mut t, Pos2::new(1130.0, h.top() - 7.0), vec2(0.0, 40.0));
    let x = y(&t, "Historial").left();
    mover(&mut t, Pos2::new(x - 8.0, 400.0), vec2(-90.0, 0.0));
    let (capas, hist) = (y(&t, "Capas"), y(&t, "Historial"));
    let a = t.state().memoria.ajustes.clone();
    assert!(a.ancho_paneles.is_some() && a.alto_color_mas.is_some() && a.alto_capas.is_some(), "{a:?}");
    drop(t);
    let guardado = Ajustes::leer(&Carpetas::en(&d.0));
    assert_eq!(guardado, a);
    assert_eq!(Ajustes::de_texto(&a.texto()), a);
    let mut t = sesion(&d, rapido());
    t.run_steps(5);
    assert!(t.state().color.mas);
    let cerca = |a: eframe::egui::Rect, b: eframe::egui::Rect| (a.min - b.min).length() < 1.5;
    assert!(cerca(y(&t, "Capas"), capas), "{:?} {capas:?}", y(&t, "Capas"));
    assert!(cerca(y(&t, "Historial"), hist), "{:?} {hist:?}", y(&t, "Historial"));
}

#[test]
fn sin_carpetas_no_se_toca_el_disco() {
    let mut t = abrir(300, 200);
    trazo(&mut t, 50.0);
    assert!(t.state().memoria.trabajador.is_none());
    assert!(Carpetas::del_usuario().is_none());
}

/// `cargo test --release -p pintwea medir_copia_4k -- --ignored --nocapture`
#[test]
#[ignore]
fn medir_copia_4k() {
    let (w, h) = (3840usize, 2160usize);
    let foto = |k: usize| -> Vec<[u8; 4]> {
        (0..w * h).map(|i| (((i + k) as u32).wrapping_mul(2654435761) | 0xff00_0000).to_le_bytes()).collect()
    };
    let dibujo = |k: usize| -> Vec<[u8; 4]> {
        (0..w * h).map(|i| if (i % w + i / w + k * 90) % 400 < 30 { ROJO } else { [0; 4] }).collect()
    };
    let d = Temporal::nuevo("medir");
    for (nombre, capas) in [
        ("peor caso (5 capas de ruido)", (0..5).map(foto).collect::<Vec<_>>()),
        ("foto + 4 capas de dibujo", vec![foto(0), dibujo(1), dibujo(2), dibujo(3), dibujo(4)]),
    ] {
        let capas = capas.iter().map(|p| nucleo::Capa::desde_pixeles("c", w, h, p)).collect();
        let doc = Documento::de_capas(w, h, capas);
        let ruta = d.0.join("x.copia");
        let t0 = Instant::now();
        let mut f = fs::File::create(&ruta).unwrap();
        let bytes = escribir(&mut f, "x", None, &doc).unwrap();
        let escrito = t0.elapsed();
        f.sync_all().unwrap();
        let total = t0.elapsed();
        let t0 = Instant::now();
        leer(&mut std::io::BufReader::new(fs::File::open(&ruta).unwrap())).unwrap();
        let leido = t0.elapsed();
        let t0 = Instant::now();
        nucleo::archivo::guardar(&doc, &d.0.join("x.ora")).unwrap();
        let ora = t0.elapsed();
        println!(
            "{nombre}: {} MB, escribir {escrito:?} (con fsync {total:?}), leer {leido:?}, .ora {ora:?}",
            bytes >> 20
        );
        // Lo que paga la ventana: un cuadro en el que cambio algo.
        let mut app = sesion(&d, Plazos::default());
        app.state_mut().dialogo = None;
        app.state_mut().pestanas.clear();
        app.state_mut().agregar("4k".into(), None, doc);
        app.run_steps(3);
        let ctx = app.ctx.clone();
        let mut ui = vec![];
        let mut quieto = vec![];
        for _ in 0..50 {
            app.state_mut().p().registrar("Pincel");
            let t0 = Instant::now();
            app.state_mut().recordar_cambios(&ctx);
            ui.push(t0.elapsed());
            let t0 = Instant::now();
            app.state_mut().recordar_cambios(&ctx);
            quieto.push(t0.elapsed());
        }
        ui.sort();
        quieto.sort();
        println!("  hilo de la ventana: con cambio {:?} (peor {:?}), sin cambio {:?}", ui[25], ui[49], quieto[25]);
        app.state_mut().salir = true;
        app.state_mut().terminar_memoria();
    }
}

/// El hilo ya en marcha pasa a los plazos nuevos.
#[test]
fn cambiar_los_plazos_con_la_app_abierta() {
    let d = Temporal::nuevo("plazos");
    let ms = Duration::from_millis;
    let mut t = sesion(&d, Plazos { quieto: ms(600_000), minimo: ms(0), tope: ms(600_000), ..Plazos::default() });
    trazo(&mut t, 50.0);
    reposar(&mut t);
    assert!(hallar(&d, "copia").is_empty(), "faltan diez minutos");
    t.state().memoria.trabajador.as_ref().unwrap().cambiar_plazos(rapido());
    esperar(&mut t, |_| hallar(&d, "copia").len() == 1);
}
