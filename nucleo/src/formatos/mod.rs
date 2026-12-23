//! Formatos que no lee la libreria `image`.
mod avif;
mod otros;
mod pdn;
mod psd;

pub use avif::leer as avif;
pub use otros::{heic, jxl, kra, svg};
pub use pdn::leer as pdn;
pub use psd::leer as psd;

use crate::documento::MAX_LADO;
use crate::{Capa, Documento, Px};

pub(crate) type Res<T> = Result<T, String>;

/// Comprueba las medidas antes de pedir memoria.
pub(crate) fn medir(w: impl TryInto<usize>, h: impl TryInto<usize>) -> Res<(usize, usize)> {
    let (w, h) = (w.try_into().unwrap_or(0), h.try_into().unwrap_or(0));
    if w == 0 || h == 0 {
        return Err("El archivo está dañado: no indica bien su tamaño.".into());
    }
    if w > MAX_LADO || h > MAX_LADO {
        return Err(format!("La imagen mide {w} × {h} píxeles y el máximo es {MAX_LADO} por lado."));
    }
    Ok((w, h))
}

fn una_capa(w: usize, h: usize, pix: &[Px]) -> Documento {
    Documento::de_capas(w, h, vec![Capa::desde_pixeles("Fondo", w, h, pix)])
}
