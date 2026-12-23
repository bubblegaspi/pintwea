//! Relleno, degradados y formas. Todas parten de `base` y escriben en `capa`,
//! para poder redibujar la vista previa mientras se arrastra.
use crate::mezcla::{con_alfa, interpolar, sobre};
use crate::{Area, Capa, Mascara, Mezcla, Px};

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
        let t = if g.radial {
            ((q[0] * q[0] + q[1] * q[1]) / l2).sqrt()
        } else {
            (q[0] * v[0] + q[1] * v[1]) / l2
        };
        sobre(p, interpolar(g.c0, g.c1, (t.clamp(0.0, 1.0) * 255.0 + 0.5) as u8), Mezcla::Normal)
    });
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forma {
    pub elipse: bool,
    pub desde: [f32; 2],
    pub hasta: [f32; 2],
    pub grosor: f32,
    pub borde: Option<Px>,
    pub relleno: Option<Px>,
}

pub fn forma(capa: &mut Capa, base: &Capa, sel: Option<&Mascara>, f: Forma) {
    capa.bloques.clone_from(&base.bloques);
    let c = [(f.desde[0] + f.hasta[0]) / 2.0, (f.desde[1] + f.hasta[1]) / 2.0];
    let r = [(f.hasta[0] - f.desde[0]).abs() / 2.0, (f.hasta[1] - f.desde[1]).abs() / 2.0];
    // Distancia con signo al contorno: negativa por dentro.
    let dist = |x: f32, y: f32| -> f32 {
        let q = [(x - c[0]).abs(), (y - c[1]).abs()];
        if f.elipse {
            let r = [r[0].max(0.5), r[1].max(0.5)];
            let k = (q[0] / r[0]).hypot(q[1] / r[1]);
            let g = (q[0] / (r[0] * r[0])).hypot(q[1] / (r[1] * r[1]));
            if g < 1e-9 { -r[0].min(r[1]) } else { k * (k - 1.0) / g }
        } else {
            let d = [q[0] - r[0], q[1] - r[1]];
            d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0)
        }
    };
    let cubre = |d: f32| ((0.5 - d).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let m = f.grosor / 2.0 + 1.0;
    let area = Area::new(
        (c[0] - r[0] - m).floor() as i32,
        (c[1] - r[1] - m).floor() as i32,
        (c[0] + r[0] + m).ceil() as i32,
        (c[1] + r[1] + m).ceil() as i32,
    );
    capa.aplicar(base, area, sel, |x, y, mut p| {
        let d = dist(x as f32 + 0.5, y as f32 + 0.5);
        if let Some(c) = f.relleno {
            p = sobre(p, con_alfa(c, cubre(d)), Mezcla::Normal);
        }
        if let Some(c) = f.borde {
            p = sobre(p, con_alfa(c, cubre(d.abs() - f.grosor / 2.0)), Mezcla::Normal);
        }
        p
    });
}
