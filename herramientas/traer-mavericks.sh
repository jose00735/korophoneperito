#!/usr/bin/env bash
# Trae a este computador tres iconos de Mavericks e iTunes para la ventana.   traer-mavericks.sh [--quitar]
# Son dibujos de Apple, sin licencia para repartirlos: se quedan en tu carpeta de datos y no van en el proyecto ni en el paquete.
# Sin ellos la ventana usa los suyos. Vienen de https://github.com/MoonPadUSer/macOSMavericksTheme
set -euo pipefail
to="${XDG_DATA_HOME:-$HOME/.local/share}/korophoneperito/mavericks"
if [ "${1:-}" = --quitar ]; then rm -f "$to"/{documento,carpeta,engrane}.icns; echo "Quitados"; exit; fi
mkdir -p "$to"; from=https://raw.githubusercontent.com/MoonPadUSer/macOSMavericksTheme/HEAD
while read -r name path; do
  curl -sfL --proto =https -m 60 -o "$to/$name.parte" "$from/$path"
  [ "$(head -c 4 "$to/$name.parte")" = icns ] || { rm -f "$to/$name.parte"; echo "$path no es un icono" >&2; exit 1; }
  mv "$to/$name.parte" "$to/$name.icns"
done <<'L'
documento iTunes/iTunes-generic.icns
carpeta Folders/DocumentsFolderIcon.icns
engrane System%20Preferences/PrefApp.icns
L
echo "Listos en $to. Abre otra vez korophoneperito para verlos."
