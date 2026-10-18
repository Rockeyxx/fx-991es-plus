#!/usr/bin/env bash
# Remove the emulator's Wine prefix, launcher and menu entry.
# Usage: ./uninstall.sh [--purge]   (--purge also deletes the cached installer)
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd)
. "$ROOT/lib/common.sh"

die() { echo "error: $*" >&2; exit 1; }

export WINEPREFIX="$FX991_PREFIX" WINEDEBUG=-all
if [ -d "$WINEPREFIX" ]; then
    # The prefix is deleted wholesale, so make sure it is really ours.
    [ "$(realpath "$WINEPREFIX")" != "$(realpath -m "$HOME/.wine")" ] || die "refusing to delete ~/.wine"
    [ -f "$WINEPREFIX/drive_c/$APP_EXE" ] || die "$WINEPREFIX has no CASIO emulator in it; not deleting"
    wineserver -k 2> /dev/null || true
    echo "Removing $WINEPREFIX"
    rm -rf -- "$WINEPREFIX"
fi
rm -f -- "$BIN_DIR/fx991es" "$DATA_DIR/applications/fx991es.desktop" "$DATA_DIR/icons/fx991es.ico"
[ "${1:-}" != --purge ] || rm -rf -- "$CACHE_DIR"
echo "Uninstalled."
