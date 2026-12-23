//! Relleno y degradados (las figuras estan en `formas`). Todas parten de `base` y escriben en `capa`,
//! para poder redibujar la vista previa mientras se arrastra.
use crate::mezcla::{con_alfa, interpolar, sobre};
use crate::{Capa, Mascara, Mezcla, Px};

pub fn rellenar(capa: &mut Capa, zona: &Mascara, sel: Option<&Mascara>, color: Px) {
    let Some(area) = zona.caja() else { return };
    let base = capa.clone();
    capa.aplicar(&base, area, sel, |x, y, p| sobre(p, con_alfa(color, zona.en(x, y)), Mezcla::Normal));
}

pub fn borrar(capa: &mut Capa, sel: Option<&Mascara>) {
    let base = capa.clone();
    let area = sel.map_or(Some(base.area()), |s| s.caja());
    if let Some(area) = area {
        capa.aplicar(&base, area, sel, |_, _, _| crate::NADA);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Degradado {
    pub desde: [f32; 2],
    pub hasta: [f32; 2],
    pub radial: bool,
    pub c0: Px,
    pub c1: Px,
}

pub fn degradado(capa: &mut Capa, base: &Capa, sel: Option<&Mascara>, g: Degradado) {
    capa.bloques.clone_from(&base.bloques);
    let v = [g.hasta[0] - g.desde[0], g.hasta[1] - g.desde[1]];
    let l2 = (v[0] * v[0] + v[1] * v[1]).max(1e-6);
    capa.aplicar(base, base.area(), sel, |x, y, p| {
        let q = [x as f32 + 0.5 - g.desde[0], y as f32 + 0.5 - g.desde[1]];
        let t = if g.radial { ((q[0] * q[0] + q[1] * q[1]) / l2).sqrt() } else { (q[0] * v[0] + q[1] * v[1]) / l2 };
        sobre(p, interpolar(g.c0, g.c1, (t.clamp(0.0, 1.0) * 255.0 + 0.5) as u8), Mezcla::Normal)
    });
}
