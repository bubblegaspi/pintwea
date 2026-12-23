//! Archivos hechos con otros programas (Paint.NET, avifenc, cjxl, heif-enc, ImageMagick).
use nucleo::{Documento, Mezcla, archivo};
use std::path::PathBuf;

fn muestra(n: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/muestras").join(n)
}

fn abrir(n: &str) -> Documento {
    archivo::abrir(&muestra(n)).unwrap_or_else(|e| panic!("{n}: {e}"))
}

/// Todas las muestras `a.*` son un degradado de rojo (arriba) a azul de 90 x 60.
fn es_degradado(d: &Documento, n: &str, alfa: u8, margen: u8) {
    assert_eq!((d.w, d.h), (90, 60), "{n}");
    for (y, espera) in [(0, [255, 0, 0]), (30, [126, 0, 129]), (59, [0, 0, 255])] {
        let p = d.color_en(45, y);
        for i in 0..3 {
            assert!(p[i].abs_diff(espera[i]) <= margen, "{n} fila {y}: {p:?}");
        }
        assert!(p[3].abs_diff(alfa) <= 1, "{n}: {p:?}");
    }
}

#[test]
fn formatos_de_otros_programas() {
    for (n, alfa, margen) in [("a.avif", 128, 8), ("a.jxl", 128, 1), ("a.qoi", 255, 1)] {
        es_degradado(&abrir(n), n, alfa, margen);
    }
}

#[test]
fn heic_con_libheif() {
    match archivo::abrir(&muestra("a.heic")) {
        Ok(d) => es_degradado(&d, "a.heic", 255, 12),
        Err(e) => assert!(e.contains("libheif"), "{e}"),
    }
}

#[test]
fn svg_se_dibuja() {
    let d = abrir("a.svg");
    assert_eq!((d.w, d.h), (90, 60));
    assert_eq!((d.color_en(10, 10), d.color_en(80, 55)), ([255, 0, 0, 255], nucleo::NADA));
    // Un SVG no puede traer archivos del disco.
    let png = muestra("viejo.png");
    let s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='50' height='50'><image href='{}' width='50' height='50'/></svg>",
        png.display()
    );
    assert_eq!(archivo::abrir_datos(s.as_bytes()).unwrap().color_en(25, 25), nucleo::NADA);
}

#[test]
fn psd_con_capas() {
    // 8 bits con RLE y 16 bits sin comprimir.
    for (n, capas) in [("b.psd", 2), ("a.psd", 1)] {
        let mut d = abrir(n);
        assert_eq!((d.w, d.h, d.capas.len()), (90, 60, capas), "{n}");
        if capas == 2 {
            assert_eq!(d.color_en(20, 10), [0, 255, 0, 255]);
            d.capas[1].visible = false;
        }
        es_degradado(&d, n, 255, 1);
    }
}

#[test]
fn pdn_nuevo_con_capas() {
    let d = abrir("a.pdn");
    assert_eq!((d.w, d.h, d.capas.len()), (800, 600, 2));
    let (a, b) = (&d.capas[0], &d.capas[1]);
    assert_eq!((a.nombre.as_str(), a.opacidad, a.mezcla), ("Background", 255, Mezcla::Normal));
    assert_eq!((b.nombre.as_str(), b.opacidad, b.mezcla), ("Layer 2", 161, Mezcla::Sumar));
    assert!(a.visible && b.visible);
}

#[test]
fn pdn_viejo_igual_que_en_paint_net() {
    let (d, e) = (abrir("viejo.pdn"), abrir("viejo.png"));
    assert_eq!((d.w, d.h), (e.w, e.h));
    let (a, b) = (d.componer().pixeles(), e.componer().pixeles());
    let peor = a.iter().zip(&b).flat_map(|(a, b)| (0..4).map(|i| a[i].abs_diff(b[i]))).max();
    assert!(peor <= Some(2), "{peor:?}");
}

/// Un archivo cortado o cambiado da un error, nunca un cierre ni una espera eterna.
#[test]
fn archivos_estropeados() {
    let dir = std::env::temp_dir().join(format!("formatos-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for n in ["a.pdn", "viejo.pdn", "a.avif", "a.jxl", "a.psd", "a.svg", "a.qoi"] {
        let bien = std::fs::read(muestra(n)).unwrap();
        let r = dir.join(n);
        for i in 1..12 {
            std::fs::write(&r, &bien[..bien.len() * i / 12]).unwrap();
            _ = archivo::abrir(&r);
            let mut mal = bien.clone();
            for k in 0..8 {
                let j = (i * 7919 + k * 104729) % mal.len();
                mal[j] ^= 0x5A;
            }
            std::fs::write(&r, &mal).unwrap();
            _ = archivo::abrir(&r);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
