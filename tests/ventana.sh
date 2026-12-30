#!/usr/bin/env bash
# La ventana en una pantalla invisible, con el iPhone de mentira. Nada toca el escritorio ni un iPhone de verdad.
#   tests/ventana.sh SALIDA CASO "SEGUNDOS…"   con SALIDA/guion («segundo javascript»)
#   PUNTERO=PROGRAMA CLICS="m 100 200 c s 500 …"   además, clics de verdad (KoroUITalgias/tools/dev/input.c)
set -u
here=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
if [ -z "${DENTRO:-}" ]; then
  mkdir -p "$1"; t=$(readlink -f "$1"); mkdir -p "$t"/{bin,run,home,conf,cache,data/dbus-1/services,data/applications,data/icons/hicolor/scalable/apps}; chmod 700 "$t/run"; rm -f "$t"/run/* "$t/mux" "$t/pedido" "$t/guion.ya" "$t"/*.png "$t"/home/Documentos/korophoneperito/* 2>/dev/null
  cp "$here/target/release/korophoneperito-ventana" "$t/bin/"; cp "$here/packaging/korophoneperito.desktop" "$t/data/applications/"; cp "$here/packaging/korophoneperito.svg" "$t/data/icons/hicolor/scalable/apps/"
  for s in org.freedesktop.portal.Desktop org.freedesktop.impl.portal.desktop.kde org.kde.drkonqi; do printf '[D-BUS Service]\nName=%s\nExec=/bin/false\n' $s > "$t/data/dbus-1/services/$s.service"; done
  # Estos saldrían de la ventana: aquí solo apuntan que se los pidieron
  for p in xdg-open busctl; do printf '#!/bin/sh\necho "%s $*" >> %s/pedido\n' $p "$t" > "$t/bin/$p"; done
  printf '#!/bin/sh\necho %s/home/Documentos\n' "$t" > "$t/bin/xdg-user-dir"; chmod +x "$t"/bin/*; [ -f "$t/guion" ] || : > "$t/guion"; ulimit -c 0
  exec env -i PATH="$t/bin:/usr/bin" T="$t" HERE="$here" DENTRO=1 CASO="$2" FOTOS="${3:-8}" PUNTERO="${PUNTERO:-}" CLICS="${CLICS:-}" ANCHO="${ANCHO:-1120}" ALTO="${ALTO:-780}" LANG=es_CO.UTF-8 KDE_DEBUG=1 HOME="$t/home" XDG_DATA_HOME="$t/data" XDG_RUNTIME_DIR="$t/run" XDG_CONFIG_HOME="$t/conf" XDG_CACHE_HOME="$t/cache" \
    KOROPERITO_GUION="$t/guion.ya" KOROPERITO_SIN_RED=1 USBMUXD_SOCKET_ADDRESS="UNIX:$t/mux" KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$t/none" PULSE_SERVER="unix:$t/none" PIPEWIRE_REMOTE=none XDG_CURRENT_DESKTOP=KDE timeout 55 dbus-run-session -- bash "$here/tests/ventana.sh" 2> "$t/sesion.log"
fi
cd "$T"
kwin_wayland --virtual --width "$ANCHO" --height "$ALTO" --no-lockscreen --socket wayland-koro 2>kwin.log & k=$!
for _ in $(seq 50); do [ -S "$T/run/wayland-koro" ] && break; sleep .1; done
export WAYLAND_DISPLAY=wayland-koro QT_QPA_PLATFORM=wayland; dbus-update-activation-environment --all 2>/dev/null
[ "$CASO" = nadie ] || { python3 -I "$HERE/tests/iphone_falso.py" "$T/mux" "$CASO" > /dev/null & f=$!; }
bin/korophoneperito-ventana > app.log 2>&1 & a=$!
# Lista cuando ya leyó el iPhone; en los casos en que no lo lee, un rato fijo
for _ in $(seq 100); do ls home/Documentos/korophoneperito/*.json >/dev/null 2>&1 && break; case "$CASO" in nadie|otro) [ "$_" -lt 60 ] || break;; esac; sleep .2; done; sleep 2.5
cp guion guion.ya; begin=$(date +%s); [ -z "$PUNTERO" ] || "$PUNTERO" $CLICS &
for s in $FOTOS; do while [ $(( $(date +%s) - begin )) -lt "$s" ]; do sleep .1; done; timeout 8 spectacle -b -n -f -o "$T/$s.png" >/dev/null 2>&1; done
kill $a ${f:-}; sleep .4; kill $k; wait $k 2>/dev/null
grep -aiE 'script:|interface:|korophone|panic|error' app.log | head -30; echo "--- pedido:"; cat pedido 2>/dev/null; exit 0
