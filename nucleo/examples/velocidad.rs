//! Tiempos con una imagen 4K de 5 capas: `cargo run --release -p nucleo --example velocidad`
use nucleo::filtros::{Ajuste, Borde, Direccion};
use nucleo::flotante::Flotante;
use nucleo::trazo::{Punta, Tinta, Trazo};
use nucleo::*;
use std::time::Instant;

fn medir(nombre: &str, veces: u32, mut f: impl FnMut()) {
    let mut peor = 0f64;
    let t = Instant::now();
    for _ in 0..veces {
        let u = Instant::now();
        f();
        peor = peor.max(u.elapsed().as_secs_f64() * 1e3);
    }
    println!("{nombre:<42} media {:>7.2} ms   peor {peor:>7.2} ms", t.elapsed().as_secs_f64() * 1e3 / veces as f64);
}

fn main() {
    let (w, h) = (3840, 2160);
    let pix: Vec<Px> = (0..w * h).map(|i| [(i % 255) as u8, (i / w % 255) as u8, 90, 255]).collect();
    let mut d = Documento::de_capas(w, h, vec![Capa::desde_pixeles("a", w, h, &pix)]);
    for _ in 0..4 {
        d.duplicar_capa();
        d.capa_mut().opacidad = 120;
    }
    for diametro in [20.0, 200.0, 500.0, 2000.0, 65535.0] {
        let punta = Punta { diametro, dureza: 0.5, opacidad: 200, suavizado: true };
        let mut t = Trazo::nuevo(d.capa(), Tinta::Color([255, 0, 0, 255]), punta);
        let mut x = 0.0;
        let mut visto = d.clone();
        medir(&format!("pincel {diametro} px: tramo + refresco"), 100, || {
            x += 30.0;
            t.hasta(d.capa_mut(), None, [x, 300.0 + (x / 90.0).sin() * 200.0]);
            use rayon::prelude::*;
            let n: usize = (0..d.capas[0].bloques.len())
                .into_par_iter()
                .filter(|&i| !d.mismo_bloque(&visto, i))
                .map(|i| d.componer_bloque(i).0[0][3] as usize)
                .sum();
            std::hint::black_box(n);
            visto = d.clone();
        });
    }
    let punta = Punta { diametro: 100.0, dureza: 0.2, opacidad: 255, suavizado: true };
    let mut t = Trazo::nuevo(d.capa(), Tinta::Difuminar { sigma: 8.0 }, punta);
    let mut x = 0.0;
    medir("pincel difuminar 100 px", 100, || {
        x += 30.0;
        t.hasta(d.capa_mut(), None, [x, 1200.0]);
    });
    let punta = Punta { diametro: 2000.0, ..punta };
    let mut t = Trazo::nuevo(d.capa(), Tinta::Difuminar { sigma: 8.0 }, punta);
    let mut x = 0.0;
    medir("pincel difuminar 2000 px", 50, || {
        x += 30.0;
        t.hasta(d.capa_mut(), None, [x, 1200.0]);
    });
    medir("componer las 5 capas completas", 5, || {
        std::hint::black_box(d.componer());
    });
    let base = d.capa().clone();
    for radio in [5.0, 100.0] {
        medir(&format!("desenfoque de radio {radio}, imagen entera"), 5, || {
            Ajuste::Desenfoque { radio, borde: Borde::Extender }.aplicar(d.capa_mut(), &base, None)
        });
    }
    let c = [0.0, 0.0];
    for a in [
        Ajuste::Movimiento { angulo: 25.0, distancia: 100.0, centrado: true, calidad: 5, borde: Borde::Extender },
        Ajuste::Radial { angulo: 10.0, centro: c, centrado: true, calidad: 5, borde: Borde::Extender },
        Ajuste::Zoom { cantidad: 30.0, centro: c, direccion: Direccion::Fuera, calidad: 5, borde: Borde::Extender },
        Ajuste::Lente { radio: 30.0, brillo: 30.0, lados: 0, giro: 0.0, calidad: 10, borde: Borde::Extender },
        Ajuste::Superficie { radio: 10.0, umbral: 30.0 },
        Ajuste::Fragmentos { cantidad: 8.0, distancia: 20.0, giro: 0.0 },
        Ajuste::Mediana { radio: 10.0, percentil: 50.0 },
        Ajuste::Ruido { intensidad: 30.0, saturacion: 50.0, cobertura: 100.0, semilla: 1 },
        Ajuste::ReducirRuido { radio: 10.0, fuerza: 50.0 },
    ] {
        medir(a.nombre(), 1, || a.aplicar(d.capa_mut(), &base, None));
    }
    medir("brillo y contraste", 5, || {
        Ajuste::BrilloContraste { brillo: 9.0, contraste: 9.0 }.aplicar(d.capa_mut(), &base, None)
    });
    medir("tono y saturacion", 5, || {
        Ajuste::TonoSaturacion { tono: 9.0, saturacion: 9.0, luz: 0.0 }.aplicar(d.capa_mut(), &base, None)
    });
    medir("varita (peor caso, todo)", 3, || {
        let p = d.capa().pixeles();
        std::hint::black_box(Mascara::similar(&p, w, h, 5, 5, 255, true));
    });
    let mut f = Flotante::levantar(&d).unwrap();
    medir("mover una capa 4K entera", 10, || {
        f.centro[0] += 3.0;
        f.dibujar(&mut d);
    });
    medir("girar una capa 4K entera", 5, || {
        f.angulo += 0.1;
        f.dibujar(&mut d);
    });
    let mut chico = Documento::nuevo(1280, 720, Some([255; 4]));
    let mut f = Flotante::pegar(&chico, 790, 493, pix[..790 * 493].to_vec(), 100, 100);
    f.escala = [0.9, 0.9];
    medir("escalar 790x493: pixeles", 50, || {
        f.escala[0] -= 0.005;
        f.dibujar_pixeles(&mut chico);
    });
    medir("escalar 790x493: pixeles y seleccion", 50, || {
        f.escala[0] += 0.005;
        f.dibujar(&mut chico);
    });
    f.escala = [0.2, 0.2];
    medir("reducir 790x493 a la quinta parte", 50, || {
        f.escala[0] += 0.001;
        f.dibujar(&mut chico);
    });
    let mut hist = Historial::nuevo("a", &d);
    medir("anotar en el historial", 50, || hist.registrar("b", &d));
}
