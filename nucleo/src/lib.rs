//! Nucleo de dibujo de Pintwea: capas, seleccion, pinceles, filtros, historial y archivos.
//! No sabe nada de la interfaz.

pub mod archivo;
pub mod capa;
pub mod documento;
pub mod efectos;
pub mod fallos;
pub mod figuras;
pub mod filtros;
pub mod flotante;
pub mod formas;
mod formatos;
pub mod historial;
pub mod iman;
pub mod mascara;
pub mod mezcla;
pub mod texto;
pub mod tonos;
pub mod trazo;

pub use capa::{Area, Bloque, Capa, LADO};
pub use documento::Documento;
pub use historial::Historial;
pub use mascara::{Combinar, Mascara};
pub use mezcla::Mezcla;

/// RGBA de 8 bits, alfa sin premultiplicar.
pub type Px = [u8; 4];
pub const NADA: Px = [0; 4];
