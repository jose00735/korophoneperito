#!/usr/bin/env bash
# Builds the Arch package from this folder as it is.   make-arch-package.sh [--install]
#   --install   install it with pacman when it is ready (asks for your password)
# To remove it again: sudo pacman -R korophoneperito
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
case "${1:-}" in ""|--install) ;; *) sed -n '2,4s/^# //p' "$0"; exit 1 ;; esac
command -v makepkg >/dev/null || { echo "This needs Arch Linux (makepkg)" >&2; exit 1; }
# Not in this folder: a disk of Windows cannot keep the permissions of the files
export PKGDEST="$PWD/dist" BUILDDIR="${BUILDDIR:-${XDG_CACHE_HOME:-$HOME/.cache}/korophoneperito-package}"
mkdir -p "$PKGDEST" "$BUILDDIR"
# The engine of the window, shared with other programs: only built if this computer does not have it
packaging/koroservo.sh
(cd packaging && makepkg -fsC${KOROSERVO_LIB:+d})
f="$(cd packaging && makepkg --packagelist)"
[ -f "$f" ] || { echo "The package was not built" >&2; exit 1; }
echo "Package: $f"
if [ "${1:-}" = --install ]; then
  sudo pacman -U "$f"
else
  echo "Install it with: sudo pacman -U '$f'"
fi
