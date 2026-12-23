use crate::{NADA, Px};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mezcla {
    #[default]
    Normal,
    Multiplicar,
    Trama,
    Superponer,
    Oscurecer,
    Aclarar,
    Sumar,
    Diferencia,
    Negacion,
    Quemar,
    Sobreexponer,
    Reflejo,
    Brillo,
    Xor,
}

impl Mezcla {
    pub const TODAS: [Mezcla; 14] = [
        Mezcla::Normal,
        Mezcla::Multiplicar,
        Mezcla::Trama,
        Mezcla::Superponer,
        Mezcla::Oscurecer,
        Mezcla::Aclarar,
        Mezcla::Sumar,
        Mezcla::Diferencia,
        Mezcla::Negacion,
        Mezcla::Quemar,
        Mezcla::Sobreexponer,
        Mezcla::Reflejo,
        Mezcla::Brillo,
        Mezcla::Xor,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Mezcla::Normal => "Normal",
            Mezcla::Multiplicar => "Multiplicar",
            Mezcla::Trama => "Trama",
            Mezcla::Superponer => "Superponer",
            Mezcla::Oscurecer => "Oscurecer",
            Mezcla::Aclarar => "Aclarar",
            Mezcla::Sumar => "Sumar",
            Mezcla::Diferencia => "Diferencia",
            Mezcla::Negacion => "Negación",
            Mezcla::Quemar => "Quemar color",
            Mezcla::Sobreexponer => "Sobreexponer color",
            Mezcla::Reflejo => "Reflejo",
            Mezcla::Brillo => "Brillo",
            Mezcla::Xor => "Xor",
        }
    }

    /// Nombre en el formato OpenRaster. Los que no tiene llevan prefijo propio.
    pub fn ora(self) -> &'static str {
        match self {
            Mezcla::Normal => "svg:src-over",
            Mezcla::Multiplicar => "svg:multiply",
            Mezcla::Trama => "svg:screen",
            Mezcla::Superponer => "svg:overlay",
            Mezcla::Oscurecer => "svg:darken",
            Mezcla::Aclarar => "svg:lighten",
            Mezcla::Sumar => "svg:plus",
            Mezcla::Diferencia => "svg:difference",
            Mezcla::Negacion => "pdn:negation",
            Mezcla::Quemar => "svg:color-burn",
            Mezcla::Sobreexponer => "svg:color-dodge",
            Mezcla::Reflejo => "pdn:reflect",
            Mezcla::Brillo => "pdn:glow",
            Mezcla::Xor => "pdn:xor",
        }
    }

    pub fn desde_ora(s: &str) -> Mezcla {
        Self::TODAS.into_iter().find(|m| m.ora() == s).unwrap_or_default()
    }

    #[inline]
    fn canal(self, b: u32, s: u32) -> u32 {
        match self {
            Mezcla::Normal => s,
            Mezcla::Multiplicar => div255(b * s),
            Mezcla::Trama => b + s - div255(b * s),
            Mezcla::Superponer if b < 128 => div255(2 * b * s),
            Mezcla::Superponer => 255 - div255(2 * (255 - b) * (255 - s)),
            Mezcla::Oscurecer => b.min(s),
            Mezcla::Aclarar => b.max(s),
            Mezcla::Sumar => (b + s).min(255),
            Mezcla::Diferencia => b.abs_diff(s),
            Mezcla::Negacion => 255 - 255u32.abs_diff(b + s),
            Mezcla::Quemar if s == 0 => 0,
            Mezcla::Quemar => 255 - ((255 - b) * 255 / s).min(255),
            Mezcla::Sobreexponer if s == 255 => 255,
            Mezcla::Sobreexponer => (b * 255 / (255 - s)).min(255),
            Mezcla::Reflejo if s == 255 => 255,
            Mezcla::Reflejo => (b * b / (255 - s)).min(255),
            Mezcla::Brillo if b == 255 => 255,
            Mezcla::Brillo => (s * s / (255 - b)).min(255),
            Mezcla::Xor => b ^ s,
        }
    }
}

#[inline]
pub fn div255(v: u32) -> u32 {
    (v + 127) / 255
}

/// Coloca `frente` encima de `fondo`.
#[inline]
pub fn sobre(fondo: Px, frente: Px, modo: Mezcla) -> Px {
    let (sa, ba) = (frente[3] as u32, fondo[3] as u32);
    if sa == 0 {
        return fondo;
    }
    if ba == 0 || (sa == 255 && modo == Mezcla::Normal) {
        return frente;
    }
    let ws = sa * 255;
    let wb = ba * (255 - sa);
    let total = ws + wb;
    let mut r = NADA;
    for i in 0..3 {
        let (cs, cb) = (frente[i] as u32, fondo[i] as u32);
        let cs = if modo == Mezcla::Normal { cs } else { div255((255 - ba) * cs + ba * modo.canal(cb, cs)) };
        r[i] = ((cs * ws + cb * wb + total / 2) / total) as u8;
    }
    r[3] = div255(total) as u8;
    r
}

/// Interpola de `a` a `b` teniendo en cuenta el alfa (los pixeles transparentes no manchan).
#[inline]
pub fn interpolar(a: Px, b: Px, t: u8) -> Px {
    if t == 0 || a == b {
        return a;
    }
    if t == 255 {
        return b;
    }
    let wa = a[3] as u32 * (255 - t as u32);
    let wb = b[3] as u32 * t as u32;
    let total = wa + wb;
    if total == 0 {
        return NADA;
    }
    let mut r = NADA;
    for i in 0..3 {
        r[i] = ((a[i] as u32 * wa + b[i] as u32 * wb + total / 2) / total) as u8;
    }
    r[3] = div255(total) as u8;
    r
}

#[inline]
pub fn con_alfa(c: Px, factor: u8) -> Px {
    match div255(c[3] as u32 * factor as u32) as u8 {
        0 => NADA,
        a => [c[0], c[1], c[2], a],
    }
}

#[inline]
pub fn premultiplicar(p: Px) -> [f32; 4] {
    let a = p[3] as f32 / 255.0;
    [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
}

#[inline]
pub fn despremultiplicar(p: [f32; 4]) -> Px {
    if p[3] < 0.5 {
        return NADA;
    }
    let k = 255.0 / p[3];
    let c = |v: f32| (v * k + 0.5).clamp(0.0, 255.0) as u8;
    [c(p[0]), c(p[1]), c(p[2]), (p[3] + 0.5).min(255.0) as u8]
}
