#! /usr/bin/env bash
# AppRun Lightdio : vérifie que le binaire peut réellement démarrer avant de
# lancer l'interface. Une erreur de bibliothèque est signalée dans une boîte
# de dialogue quand l'environnement de bureau en fournit une.

set -e

this_dir="$(readlink -f "$(dirname "$0")")"

source "$this_dir"/apprun-hooks/linuxdeploy-plugin-gtk.sh

# Reproduit le chemin de bibliothèques utilisé par AppRun.wrapped.
export LD_LIBRARY_PATH="$this_dir/usr/lib:$this_dir/usr/lib/x86_64-linux-gnu:$this_dir/lib:$this_dir/lib/x86_64-linux-gnu:${LD_LIBRARY_PATH:-}"

show_error() {
  local message="$1"

  if command -v zenity >/dev/null 2>&1; then
    zenity --error --title="Lightdio" --width=560 --text="$message" >/dev/null 2>&1 && return 0
  fi
  if command -v kdialog >/dev/null 2>&1; then
    kdialog --title "Lightdio" --error "$message" >/dev/null 2>&1 && return 0
  fi
  if command -v xmessage >/dev/null 2>&1; then
    xmessage -center -title "Lightdio" "$message" >/dev/null 2>&1 && return 0
  fi

  printf '%s\n' "$message" >&2
}

check_libraries() {
  command -v ldd >/dev/null 2>&1 || return 0
  [ -x "$this_dir/usr/bin/lightdio" ] || return 0

  local output
  output="$(ldd "$this_dir/usr/bin/lightdio" 2>&1 || true)"

  if printf '%s' "$output" | grep -Eq 'not found|GLIBC_[0-9]'; then
    show_error "Lightdio ne peut pas démarrer sur ce système.

$(printf '%s\n' "$output" | head -n 12)

Le paquet a probablement été compilé pour une version plus récente de votre distribution. Utilisez le .deb correspondant ou une version compilée pour votre système."
    exit 1
  fi
}

check_libraries
exec "$this_dir"/AppRun.wrapped "$@"
