use super::*;
use crate::ajustes::{CURVAS, DESENFOQUES, NIVELES, RUIDOS};
use crate::iconos::{Glifo, de_paso};
use crate::iconos_menu::de_orden;
use eframe::egui::Role;

fn todos_los_ajustes() -> Vec<Ajuste> {
    let mut v: Vec<Ajuste> = DESENFOQUES.into_iter().chain(RUIDOS).collect();
    v.extend([
        CURVAS,
        NIVELES,
        Ajuste::Enfocar { radio: 3.0, cantidad: 80.0 },
        Ajuste::Pixelar { lado: 10 },
        Ajuste::BrilloContraste { brillo: 0.0, contraste: 0.0 },
        Ajuste::TonoSaturacion { tono: 0.0, saturacion: 0.0, luz: 0.0 },
        Ajuste::Grises,
        Ajuste::Sepia,
        Ajuste::Invertir,
    ]);
    v
}

#[test]
fn cada_ajuste_y_efecto_tiene_icono_propio() {
    let mut vistos: Vec<(Glifo, &str)> = Vec::new();
    for a in todos_los_ajustes() {
        let g = de_paso(a.nombre()).unwrap_or_else(|| panic!("«{}» sin icono", a.nombre()));
        assert_eq!(g, de_orden(Orden::Ajustar(a)), "el menu y el historial usan el mismo");
        assert!(!matches!(g, Glifo::Efecto), "{} usa el generico", a.nombre());
        if let Some((_, otro)) = vistos.iter().find(|v| v.0 == g) {
            panic!("«{}» y «{otro}» comparten icono", a.nombre());
        }
        vistos.push((g, a.nombre()));
    }
}

fn abrir_menu(t: &mut Harness<App>, menu: &str) {
    t.get_by_role_and_label(Role::Button, menu).click();
    t.run_steps(4);
}

fn cerrar_menus(t: &mut Harness<App>) {
    for _ in 0..2 {
        t.key_press(Key::Escape);
        t.run_steps(3);
    }
}

#[test]
fn las_opciones_de_los_menus_se_encuentran_por_su_texto() {
    let mut t = abrir(300, 200);
    let ajustes = [
        "Brillo y contraste…",
        "Tono y saturación…",
        "Curvas…",
        "Niveles…",
        "Blanco y negro",
        "Sepia",
        "Invertir colores",
    ];
    let menus: [(&str, &[&str]); 7] = [
        ("Archivo", &["Importar como capa…"]),
        ("Editar", &["Difuminar borde de la selección…", "Rellenar con el color primario"]),
        ("Imagen", &["Aplanar"]),
        ("Capas", &["Voltear capa vertical"]),
        ("Ajustes", &ajustes),
        ("Efectos", &[]),
        ("Ver", &["Ajustar a los bordes"]),
    ];
    for (menu, opciones) in menus {
        abrir_menu(&mut t, menu);
        for o in opciones {
            t.get_by_label_contains(o);
        }
        captura(&mut t, &format!("opciones-{menu}"));
        cerrar_menus(&mut t);
    }
    for (menu, sub, lista) in [("Efectos", "Desenfoques", &DESENFOQUES[..]), ("Efectos", "Ruido", &RUIDOS[..])] {
        abrir_menu(&mut t, menu);
        t.get_by_label_contains(sub).click();
        t.run_steps(4);
        for a in lista {
            t.get_by_label_contains(a.nombre());
        }
        captura(&mut t, &format!("menu-{sub}"));
        cerrar_menus(&mut t);
    }
}

#[test]
fn menu_de_recientes_y_casilla_de_bordes() {
    let mut t = abrir(300, 200);
    t.state_mut().memoria.recientes = vec!["/tmp/paisaje.png".into(), "/tmp/retrato.jpg".into()];
    abrir_menu(&mut t, "Archivo");
    t.get_by_label_contains("Abrir reciente").click();
    t.run_steps(4);
    t.get_by_label("Vaciar lista");
    captura(&mut t, "menu-recientes");
    cerrar_menus(&mut t);
    let antes = t.state().op.iman;
    abrir_menu(&mut t, "Ver");
    captura(&mut t, "menu-Ver-casilla");
    t.get_by_label("Ajustar a los bordes").click();
    t.run_steps(3);
    assert_eq!(t.state().op.iman, !antes);
}
