//! Iman: pega giros, posiciones y tamanos a angulos y lineas notables. Se calcula siempre
//! desde la posicion del mouse, asi que al seguir arrastrando se suelta solo.
use crate::flotante::{Flotante, cuarto};

/// Linea del lienzo a la que se pego cada eje: la vertical (x) y la horizontal (y).
pub type Guias = [Option<f32>; 2];

/// Borde, centro y borde de un lienzo de `n` pixeles.
pub fn lineas(n: usize) -> [f32; 3] {
    [0.0, n as f32 / 2.0, n as f32]
}

/// La menor correccion que lleva un punto de `puntos` a una linea, y esa linea.
pub fn cercano(puntos: &[f32], lineas: &[f32], margen: f32) -> Option<(f32, f32)> {
    puntos
        .iter()
        .flat_map(|&p| lineas.iter().map(move |&l| (l - p, l)))
        .filter(|c| c.0.abs() <= margen)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// Multiplos de 90 grados a menos de 4, y los demas multiplos de 45 a menos de 2.
pub fn angulo(a: f32) -> f32 {
    for (paso, margen) in [(90f32, 4f32), (45.0, 2.0)] {
        let paso = paso.to_radians();
        let cerca = (a / paso).round() * paso;
        if (a - cerca).abs() <= margen.to_radians() {
            return cerca;
        }
    }
    a
}

/// Pega los bordes o el centro de la imagen a los del lienzo, cada eje por separado.
pub fn mover(f: &mut Flotante, tam: [usize; 2], margen: f32, ejes: [bool; 2]) -> Guias {
    let caja = f.limites();
    let mut guias = [None; 2];
    for i in 0..2 {
        let [a, b] = caja[i];
        if !ejes[i] {
            continue;
        }
        if let Some((d, l)) = cercano(&[a, (a + b) / 2.0, b], &lineas(tam[i]), margen) {
            // Sin escalar ni torcer se mueve a pixel entero, para que no se emborrone.
            f.centro[i] += if f.nitido() { (d + 0.25).round() } else { d };
            guias[i] = Some(l);
        }
    }
    guias
}

/// Como `Flotante::estirar`, pegando el borde arrastrado. Solo en giros multiplos de 90.
pub fn estirar(
    f: &mut Flotante,
    (u, v): (f32, f32),
    mut p: [f32; 2],
    proporcional: bool,
    tam: [usize; 2],
    margen: f32,
) -> Guias {
    let mut guias = [None; 2];
    let Some(k) = cuarto(f.angulo) else {
        f.estirar(u, v, p, proporcional);
        return guias;
    };
    let ancla = f.punto(-u, -v);
    // Las lineas que pasan por el lado quieto aplastarian la imagen.
    let buscar = |i: usize, x: f32| {
        let libres: Vec<f32> = lineas(tam[i]).into_iter().filter(|l| (l - ancla[i]).abs() >= 1.0).collect();
        cercano(&[x], &libres, margen)
    };
    if proporcional && u != 0.0 && v != 0.0 {
        f.estirar(u, v, p, true);
        let h = f.punto(u, v);
        // Manda el eje mas cercano a una linea y el otro lo sigue.
        let mejor =
            (0..2).filter_map(|i| buscar(i, h[i]).map(|(d, l)| (d.abs(), l, i))).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, l, i)) = mejor {
            let k = (l - ancla[i]) / (h[i] - ancla[i]);
            if k > 0.0 && k.is_finite() {
                f.escala = f.escala.map(|e| e * k);
                f.centro = [0, 1].map(|j| ancla[j] + (f.centro[j] - ancla[j]) * k);
                guias[i] = Some(l);
            }
        }
    } else {
        // Girada un cuarto, el eje u de la imagen va en vertical.
        let mut mueve = [u != 0.0, v != 0.0];
        if k % 2 != 0 {
            mueve.swap(0, 1);
        }
        for i in 0..2 {
            if let Some((_, l)) = buscar(i, p[i]).filter(|_| mueve[i]) {
                p[i] = l;
                guias[i] = Some(l);
            }
        }
        f.estirar(u, v, p, proporcional);
    }
    guias
}
