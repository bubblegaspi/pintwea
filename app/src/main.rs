#![windows_subsystem = "windows"]

mod ajustes;
mod app;
mod clonar;
mod color;
mod configuracion;
mod elegir;
mod graficas;
mod herramientas;
mod iconos;
mod iconos_menu;
mod inicio;
mod jpg;
mod nueva;
mod numero;
mod pestana;
#[cfg(test)]
mod pruebas;
mod recordar;
mod recuperar;
#[cfg(target_os = "linux")]
mod soltar;
mod suave;
mod tema;
mod texto;
mod traer;
mod trazado;
mod vista;

use eframe::egui;

fn main() -> eframe::Result {
    let rutas: Vec<_> = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect();
    let (tamano, maximizada) = recordar::ventana_guardada();
    // En Wayland el icono sale del archivo .desktop; esto es para X11.
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono.png")).unwrap_or_default();
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pintwea")
            .with_app_id("pintwea")
            .with_icon(icono)
            .with_inner_size(tamano)
            .with_maximized(maximizada)
            .with_min_inner_size([760.0, 480.0]),
        // Ctrl+C, X y V llegan como teclas normales: ver `App::raw_input_hook`.
        clipboard_shortcuts: false,
        ..Default::default()
    };
    eframe::run_native(
        "pintwea",
        opciones,
        Box::new(|cc| {
            let mut app = app::App::nueva(&cc.egui_ctx, rutas);
            app.aceptar_soltados(cc);
            app.nombrar_ventana(cc);
            Ok(Box::new(app))
        }),
    )
}
