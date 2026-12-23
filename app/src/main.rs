#![windows_subsystem = "windows"]

mod ajustes;
mod app;
mod color;
mod herramientas;
mod iconos;
mod pestana;
#[cfg(test)]
mod pruebas;
mod vista;

use eframe::egui;

fn main() -> eframe::Result {
    let rutas: Vec<_> = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect();
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lienzo")
            .with_app_id("lienzo")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("lienzo", opciones, Box::new(|cc| Ok(Box::new(app::App::nueva(&cc.egui_ctx, rutas)))))
}
