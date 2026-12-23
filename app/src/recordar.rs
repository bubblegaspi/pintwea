//! Lo que se recuerda entre sesiones: ventana, paneles e imagenes recientes. Son dos archivos de
//! texto «clave=valor»: no hace falta ninguna dependencia y una linea rota solo se ignora.
use crate::app::{App, Dialogo};
use crate::configuracion::Preferencias;
use crate::elegir::tipo_de;
use crate::iconos::Glifo;
use crate::iconos_menu::{Dibujo, icono, preparar};
use crate::recuperar::crear_carpeta;
use crate::traer::Fallo;
use eframe::egui::{self, RichText, Ui};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, percent_encode};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Nombre de la carpeta de la aplicacion, tanto en el estado como en la configuracion.
const CARPETA: &str = "pintwea";
pub const AJUSTES: &str = "ajustes";
const RECIENTES: &str = "recientes";
const MAX_RECIENTES: usize = 10;

#[derive(Clone, Debug)]
pub struct Carpetas {
    pub estado: PathBuf,
    pub config: PathBuf,
}

impl Carpetas {
    /// Las del usuario. En las pruebas no hay: cada una da las suyas con `en`.
    pub fn del_usuario() -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let base = |variable: &str, casa: &str| {
            let dada = std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute());
            let casa = || std::env::var_os("HOME").map(|h| Path::new(&h).join(casa));
            Some(dada.or_else(casa)?.join(CARPETA))
        };
        Some(Self { estado: base("XDG_STATE_HOME", ".local/state")?, config: base("XDG_CONFIG_HOME", ".config")? })
    }

    #[cfg(test)]
    pub fn en(base: &Path) -> Self {
        Self { estado: base.join("estado").join(CARPETA), config: base.join("config").join(CARPETA) }
    }
}

/// Tamanos de la ventana y de los paneles de la derecha, en puntos.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Ajustes {
    pub ventana: Option<[f32; 2]>,
    pub maximizada: bool,
    pub ancho_paneles: Option<f32>,
    pub alto_color: Option<f32>,
    pub alto_color_mas: Option<f32>,
    pub alto_capas: Option<f32>,
    pub color_mas: bool,
    pub pref: Preferencias,
    /// Extension con la que se guardo la ultima imagen de una capa, y la ultima de varias.
    pub formato: Option<String>,
    pub formato_capas: Option<String>,
}

impl Ajustes {
    pub fn texto(&self) -> String {
        let mut s = String::new();
        let mut linea = |k: &str, v: Option<String>| {
            if let Some(v) = v {
                s += &format!("{k}={v}\n");
            }
        };
        linea("ventana", self.ventana.map(|[w, h]| format!("{w}x{h}")));
        linea("maximizada", Some(self.maximizada.to_string()));
        linea("color_mas", Some(self.color_mas.to_string()));
        for (k, v) in self.pref.lineas() {
            linea(k, Some(v));
        }
        linea("formato", self.formato.clone());
        linea("formato_capas", self.formato_capas.clone());
        for (k, v) in [
            ("ancho_paneles", self.ancho_paneles),
            ("alto_color", self.alto_color),
            ("alto_color_mas", self.alto_color_mas),
            ("alto_capas", self.alto_capas),
        ] {
            linea(k, v.map(|v| v.to_string()));
        }
        s
    }

    pub fn de_texto(s: &str) -> Self {
        let mut a = Self::default();
        let medida = |v: &str| v.parse::<f32>().ok().filter(|v| (50.0..=16384.0).contains(v));
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "ventana" => a.ventana = v.split_once('x').and_then(|(w, h)| Some([medida(w)?, medida(h)?])),
                "maximizada" => a.maximizada = v == "true",
                "color_mas" => a.color_mas = v == "true",
                "formato" => a.formato = Some(v.into()),
                "formato_capas" => a.formato_capas = Some(v.into()),
                "ancho_paneles" => a.ancho_paneles = medida(v),
                "alto_color" => a.alto_color = medida(v),
                "alto_color_mas" => a.alto_color_mas = medida(v),
                "alto_capas" => a.alto_capas = medida(v),
                _ => a.pref.leer(k, v),
            }
        }
        a
    }

    /// Posicion en `TIPOS` del formato que se propone para una imagen que todavia no tiene.
    pub fn tipo(&self, con_capas: bool) -> usize {
        let (mejor, normal) = if con_capas {
            (&self.formato_capas, "ora")
        } else {
            (if self.pref.formato.is_some() { &self.pref.formato } else { &self.formato }, "png")
        };
        mejor.as_ref().and_then(|e| tipo_de(e)).or_else(|| tipo_de(normal)).unwrap_or(0)
    }

    pub fn leer(c: &Carpetas) -> Self {
        Self::de_texto(&leer_texto(&c.config.join(AJUSTES)))
    }
}

/// Como mucho 64 KB; si no esta o no se entiende, queda vacio.
fn leer_texto(ruta: &Path) -> String {
    let mut v = vec![];
    // Solo archivos normales: abrir una tuberia se quedaria esperando.
    if std::fs::metadata(ruta).is_ok_and(|m| m.is_file())
        && let Ok(f) = std::fs::File::open(ruta)
    {
        _ = f.take(1 << 16).read_to_end(&mut v);
    }
    String::from_utf8_lossy(&v).into_owned()
}

/// Las rutas van codificadas: pueden tener saltos de linea o no ser UTF-8.
fn codificar(r: &Path) -> String {
    percent_encode(r.as_os_str().as_bytes(), NON_ALPHANUMERIC).to_string()
}

fn leer_recientes(c: &Carpetas) -> Vec<PathBuf> {
    let texto = leer_texto(&c.config.join(RECIENTES));
    let ruta = |l: &str| PathBuf::from(OsString::from_vec(percent_decode_str(l).collect()));
    texto.lines().map(ruta).filter(|r| r.is_absolute()).take(MAX_RECIENTES).collect()
}

/// Tamano y estado con los que abrir la ventana.
pub fn ventana_guardada() -> ([f32; 2], bool) {
    let a = Carpetas::del_usuario().map(|c| Ajustes::leer(&c)).unwrap_or_default();
    let [w, h] = a.ventana.unwrap_or([1280.0, 800.0]);
    ([w.max(760.0), h.max(480.0)], a.maximizada)
}

impl App {
    /// Deja la ruta la primera de las recientes, o la quita.
    fn cambiar_reciente(&mut self, ruta: &Path, poner: bool) {
        // Otra ventana puede haber anotado las suyas.
        if let Some(c) = &self.memoria.carpetas {
            self.memoria.recientes = leer_recientes(c);
        }
        let v = &mut self.memoria.recientes;
        v.retain(|r| r != ruta);
        if poner {
            v.insert(0, ruta.to_owned());
            v.truncate(MAX_RECIENTES);
        }
        self.guardar_recientes();
    }

    /// Se escribe en el acto (es un archivo diminuto y sin esperar al disco), para que la
    /// siguiente lectura ya lo vea.
    fn guardar_recientes(&mut self) {
        let Some(c) = &self.memoria.carpetas else { return };
        let texto: String = self.memoria.recientes.iter().map(|r| codificar(r) + "\n").collect();
        let tmp = c.config.join(format!("{RECIENTES}.{}.tmp", std::process::id()));
        let mut op = std::fs::OpenOptions::new();
        _ = crear_carpeta(&c.config)
            .and_then(|()| op.write(true).create(true).truncate(true).mode(0o600).open(&tmp))
            .and_then(|mut f| f.write_all(texto.as_bytes()))
            .and_then(|()| std::fs::rename(&tmp, c.config.join(RECIENTES)));
    }

    pub fn anotar_reciente(&mut self, ruta: &Path) {
        if let Ok(r) = std::path::absolute(ruta)
            && r.is_file()
        {
            self.cambiar_reciente(&r, true);
        }
    }

    pub fn cargar_recientes(&mut self) {
        if let Some(c) = &self.memoria.carpetas {
            self.memoria.recientes = leer_recientes(c);
        }
    }

    pub fn menu_recientes(&mut self, ui: &mut Ui) {
        let (mut abrir, mut vaciar) = (None, false);
        let reloj = icono(Glifo::Menu(Dibujo::Reciente));
        ui.menu_button((reloj, "Abrir reciente"), |ui| {
            preparar(ui, 230.0);
            if self.memoria.recientes.is_empty() {
                ui.label(RichText::new("Todavía no hay ninguna").weak());
                return;
            }
            for r in &self.memoria.recientes {
                let nombre = r.file_name().unwrap_or_default().to_string_lossy();
                let b = egui::Button::new(crate::app::corto(&nombre));
                if ui.add(b).on_hover_text(r.display().to_string()).clicked() {
                    abrir = Some(r.clone());
                }
            }
            ui.separator();
            vaciar = ui.button((icono(Glifo::Menu(Dibujo::Vaciar)), "Vaciar lista")).clicked();
        });
        if vaciar {
            self.memoria.recientes.clear();
            self.guardar_recientes();
        }
        if let Some(r) = abrir {
            self.abrir_reciente(ui.ctx(), r);
        }
    }

    pub fn abrir_reciente(&mut self, ctx: &egui::Context, r: PathBuf) {
        if r.is_file() || self.pestanas.iter().any(|p| p.ruta.as_ref() == Some(&r)) {
            return self.abrir(ctx, r);
        }
        self.cambiar_reciente(&r, false);
        let que = r.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let motivo = format!(
            "El archivo ya no está en {}.\nSe quitó de la lista de recientes.",
            r.parent().unwrap_or(&r).display()
        );
        if self.dialogo.is_none() {
            self.dialogo = Some(Dialogo::Error { accion: "abrir", fallos: vec![Fallo { que, motivo }] });
        }
    }
}
