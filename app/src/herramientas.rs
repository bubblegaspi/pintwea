use nucleo::flotante::Flotante;
use nucleo::iman::Guias;
use nucleo::trazo::Trazo;
use nucleo::{Capa, Combinar, Mascara};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Herramienta {
    SelRect,
    SelElipse,
    Lazo,
    Varita,
    Mover,
    Mano,
    Pincel,
    Lapiz,
    Borrador,
    Difuminar,
    Bote,
    Degradado,
    Cuentagotas,
    Linea,
    Rectangulo,
    Elipse,
    Texto,
}

use Herramienta::*;

impl Herramienta {
    pub const TODAS: [Herramienta; 17] = [
        SelRect,
        Mover,
        Lazo,
        SelElipse,
        Varita,
        Mano,
        Pincel,
        Lapiz,
        Borrador,
        Difuminar,
        Bote,
        Degradado,
        Cuentagotas,
        Texto,
        Linea,
        Rectangulo,
        Elipse,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            SelRect => "Selección rectangular",
            SelElipse => "Selección elíptica",
            Lazo => "Lazo",
            Varita => "Varita mágica",
            Mover => "Mover y transformar",
            Mano => "Mano",
            Pincel => "Pincel",
            Lapiz => "Lápiz",
            Borrador => "Borrador",
            Difuminar => "Difuminar",
            Bote => "Bote de pintura",
            Degradado => "Degradado",
            Cuentagotas => "Cuentagotas",
            Linea => "Línea",
            Rectangulo => "Rectángulo",
            Elipse => "Elipse",
            Texto => "Texto",
        }
    }

    pub fn tecla(self) -> &'static str {
        match self {
            SelRect | SelElipse | Lazo | Varita => "S",
            Mover => "M",
            Mano => "H",
            Pincel => "B",
            Lapiz => "P",
            Borrador => "E",
            Difuminar => "U",
            Bote => "F",
            Degradado => "G",
            Cuentagotas => "K",
            Texto => "T",
            Linea | Rectangulo | Elipse => "O",
        }
    }

    pub fn ayuda(self) -> &'static str {
        match self {
            SelRect | SelElipse => "Arrastra para seleccionar. Ctrl suma, Alt resta, Mayús hace cuadrado o círculo.",
            Lazo => "Dibuja el contorno a mano alzada. Ctrl suma, Alt resta.",
            Varita => "Clic en un color. Después puedes mover la tolerancia y la selección se actualiza.",
            Mover => {
                "Arrastra para mover, tiradores para escalar, por fuera para girar. Ctrl: sin imán. Flechas: 1 px."
            }
            Mano => "Arrastra para desplazarte. También con el botón central o la barra espaciadora.",
            Pincel => "Clic izquierdo: color primario. Clic derecho: secundario. [ y ] cambian el tamaño.",
            Lapiz => "Pinta píxel a píxel, sin suavizar.",
            Borrador => "Borra hasta dejar transparente.",
            Difuminar => "Pasa por encima para desenfocar. Cada pasada difumina más.",
            Bote => "Rellena la zona de color parecido.",
            Degradado => "Arrastra desde donde empieza hasta donde termina el degradado.",
            Cuentagotas => "Clic izquierdo o derecho para tomar el color primario o secundario.",
            Linea => "Arrastra para trazar una recta. Mayús fija el ángulo.",
            Rectangulo | Elipse => "Arrastra para dibujar. Mayús mantiene la proporción.",
            Texto => "Clic y escribe. Para moverlo, arrastra el marco o Ctrl+arrastra. Esc termina.",
        }
    }

    pub fn es_seleccion(self) -> bool {
        matches!(self, SelRect | SelElipse | Lazo | Varita)
    }

    pub fn usa_color(self) -> bool {
        matches!(self, Pincel | Lapiz | Bote | Degradado | Linea | Rectangulo | Elipse | Texto)
    }

    /// Herramientas con punta redonda de tamano ajustable.
    pub fn es_pincel(self) -> bool {
        matches!(self, Pincel | Borrador | Difuminar | Linea)
    }
}

/// Que se agarro con la herramienta mover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Agarre {
    Cuerpo,
    Tirador(f32, f32),
    Giro,
}

/// Lo que esta pasando mientras el boton sigue apretado.
pub enum Accion {
    Trazo {
        trazo: Trazo,
        lapiz: bool,
        nombre: &'static str,
    },
    Linea {
        trazo: Trazo,
        desde: [f32; 2],
    },
    Forma {
        base: Capa,
        desde: [f32; 2],
        secundario: bool,
    },
    Degradado {
        base: Capa,
        desde: [f32; 2],
        secundario: bool,
    },
    Seleccion {
        puntos: Vec<[f32; 2]>,
        modo: Combinar,
    },
    Mover {
        agarre: Agarre,
        inicio: [f32; 2],
        original: Box<Flotante>,
        movido: bool,
        guias: Guias,
    },
    Mano,
    Gotero {
        secundario: bool,
    },
    /// Elegir o mover el texto que se esta escribiendo.
    Texto,
}

/// Ultimo clic de la varita, para poder cambiar la tolerancia despues.
pub struct UltimaVarita {
    pub punto: (usize, usize),
    pub modo: Combinar,
    pub previa: Option<Arc<Mascara>>,
    pub paso: u64,
}

pub struct Opciones {
    pub diametro: f32,
    pub dureza: f32,
    pub opacidad: f32,
    pub suavizado: bool,
    pub fuerza: f32,
    pub tolerancia: f32,
    pub contigua: bool,
    pub toda_la_imagen: bool,
    pub modo_sel: Combinar,
    pub radial: bool,
    pub a_transparente: bool,
    pub con_borde: bool,
    pub con_relleno: bool,
    /// Ajustar a bordes y angulos al mover y transformar.
    pub iman: bool,
    pub texto: nucleo::texto::Estilo,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            diametro: 12.0,
            dureza: 80.0,
            opacidad: 100.0,
            suavizado: true,
            fuerza: 4.0,
            tolerancia: 25.0,
            contigua: true,
            toda_la_imagen: false,
            modo_sel: Combinar::Reemplazar,
            radial: false,
            a_transparente: false,
            con_borde: true,
            con_relleno: false,
            iman: true,
            texto: Default::default(),
        }
    }
}
