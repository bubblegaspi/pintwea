# Pintwea

Editor de imágenes sencillo para Linux, en Rust y egui. La referencia es Paint.NET: su aspecto, sus opciones y su
facilidad de uso. Mejor pocas cosas bien hechas que muchas a medias. No tomar Pinta como modelo.

Habla en español. El README explica cómo está hecho por dentro: léelo antes de cambiar algo grande.

## Forma de trabajar

- **Un commit por cada cambio**, en `main`, con un mensaje corto en español que diga qué cambia, como los de `git log`.
- Antes de cada commit: `cargo fmt`, clippy sin avisos y todas las pruebas en verde (ver «Comprobar»).
- `git push` va a `origin` (GitHub, público). Nada de datos personales, rutas de la carpeta personal ni claves en el
  código, los commits o las capturas.
- Publicar una versión solo cuando el usuario lo pida: subir `version` en `Cargo.toml`, commit, y empujar una etiqueta
  `vX.Y.Z`. GitHub pasa las pruebas, compila y crea la descarga. Comprobar después que lo descargado se instala y abre.
- Di las cosas como son: qué se probó de verdad, qué no y qué quedó fuera.
- Si algo falla, busca la causa. No se quitan ni se aflojan pruebas para que pasen.

## Comprobar

    cargo fmt --check
    cargo clippy --release --all-targets -- -D warnings
    cargo test --release --no-fail-fast
    cargo run --release -p nucleo --example velocidad    # tiempos en 4K, si se toca algo que dibuja o calcula

- Todo se compila con `--release`: es el único perfil preparado, y sin él las pruebas y la app van lentísimas.
- **Mira cómo queda.** Con `CAPTURAS=<carpeta que exista>`, las pruebas guardan imágenes de la interfaz. Ábrelas y
  corrige hasta que nada salga cortado ni desalineado. No se suben al repositorio.
- Cada función nueva y cada fallo corregido llevan su prueba. Las de la interfaz van en `app/src/pruebas/<tema>.rs` y
  las del núcleo en `nucleo/tests/<tema>.rs`.
- Lo que depende del sistema (portapapeles, arrastrar archivos, selector de archivos) no lo cubren las pruebas: hay que
  verlo en una ventana de verdad. Hazlo en un Hyprland anidado con su propio `XDG_RUNTIME_DIR`, `HOME` y D-Bus, sin
  tocar la sesión del usuario, y cierra solo los procesos que hayas abierto. No corras las pruebas de la interfaz con
  ese entorno puesto: se cuelgan.

## Código

- `nucleo/` no sabe nada de la interfaz. `app/` es la ventana.
- Nombres y comentarios en español. Los comentarios, sin acentos, cortos y solo donde expliquen un porqué.
- Los textos de la interfaz, en español correcto y con acentos.
- Código compacto, en el estilo del que hay alrededor. Sin abstracciones «por si acaso».
- Lo nuevo, en archivos nuevos cuando se pueda. `app.rs` ya es grande: ahí, solo lo justo para conectarlo.
- egui 0.38 cambió muchos nombres: mira su código en `~/.cargo/registry` en vez de adivinar.
- Una dependencia nueva tiene que ser compatible con MIT (nada de GPL ni AGPL) y valer lo que pesa.

## Interfaz

- Gris neutro oscuro, acento `ACENTO`, fuente Inter, sin sombras en los menús ni en los diálogos. Filas alineadas.
- Nada de etiquetas crípticas como «X» o «B/N»: palabras claras, o iconos con una ayuda al pasar el mouse.
- Los errores dicen qué pasó y qué se puede hacer.
- Preguntar antes de perder algo: capas que se juntan, archivos que se reemplazan, cambios sin guardar.
- Todo control lleva un nombre accesible; las pruebas lo exigen.

## Que no se rompa

- **Nada de tirones.** Lo que tarde más de unos milisegundos va a rayon o a otro hilo, nunca al de la interfaz. Al
  arrastrar se redibuja como mucho una vez por cuadro.
- Una acción del usuario es un paso del historial, con su nombre en español y su icono en `iconos::de_paso`.
- Todo tiene que respetar la selección, la transparencia, la opacidad de la capa y deshacer. El alfa va sin
  premultiplicar; para promediar colores se premultiplica.
- Copiar un documento es barato (bloques de 64×64 en `Arc`): el historial guarda documentos enteros.
- Los archivos que se abren no son de fiar: uno dañado da un mensaje, no un cierre ni un consumo de memoria sin límite.

## Subagentes

El usuario permite usar subagentes (Sonnet 5.6) para escribir código, investigar y tareas parecidas. **El agente
principal es el jefe**: reparte, revisa, combina y responde del resultado. Para un cambio pequeño no hacen falta.

El jefe:

- Reparte partes que no se pisen, y a cada uno le dice qué hacer, qué archivos son suyos y cómo comprobarlo.
- Da a cada uno su rama y su `git worktree` fuera de esta carpeta. Si van varios a la vez, con `CARGO_BUILD_JOBS=3`
  cada uno para no ahogar el equipo.
- No se fía del informe: lee el código, mira las capturas y vuelve a pasar las pruebas.
- Es el único que combina ramas en `main` y hace push. En los conflictos conserva lo de los dos lados, y después añade
  pruebas que crucen las funciones nuevas (`app/src/pruebas/juntas.rs`).
- Al terminar borra los worktrees y las ramas que creó, cuando ya estén combinados.

Cada subagente:

- Trabaja solo en su worktree y su rama. No hace push, merge, rebase ni stash, y no toca los de los demás.
- Cambia lo mínimo en los archivos compartidos (`app.rs`, `pestana.rs`, `herramientas.rs`, `iconos.rs`), sin
  reordenar, renombrar ni reformatear lo que no es suyo.
- Pone sus pruebas en su propio archivo, y hace un commit por cambio.
- No lanza otros subagentes ni instala paquetes.
- Entrega un informe breve: qué hizo, qué decidió, resultado de las pruebas, qué cambió en archivos compartidos y qué
  dejó fuera o no tiene claro.
