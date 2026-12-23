#!/bin/sh
# Instala el programa para tu usuario, con su icono y su entrada en el menu de aplicaciones.
# Uso: recursos/instalar.sh [--quitar]
set -eu
id=pintwea
base=$(cd "$(dirname "$0")" && pwd)
datos=${XDG_DATA_HOME:-$HOME/.local/share}
bin=$HOME/.local/bin
if [ "${1:-}" = --quitar ]; then
    rm -f "$bin/$id" "$datos/applications/$id.desktop" "$datos/icons/hicolor/scalable/apps/$id.svg"
    echo "Quitado. Los ajustes siguen en ~/.config/$id"
    exit
fi
# En la descarga ya compilada el programa esta al lado; en el codigo, en target/.
prog=$base/../$id
[ -f "$prog" ] || { (cd "$base/.." && cargo build --release); prog=$base/../target/release/$id; }
install -Dm755 "$prog" "$bin/$id"
install -Dm644 "$base/icono.svg" "$datos/icons/hicolor/scalable/apps/$id.svg"
mkdir -p "$datos/applications"
sed "s|^Exec=$id|Exec=$bin/$id|" "$base/$id.desktop" > "$datos/applications/$id.desktop"
update-desktop-database "$datos/applications" 2>/dev/null || true
echo "Instalado en $bin/$id"
