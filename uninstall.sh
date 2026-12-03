#!/usr/bin/env bash
# Remove the native emulator binary, extracted data, and menu entry.
# Usage: ./uninstall.sh [--purge]   (--purge also deletes the cached installer)
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd)
. "$ROOT/lib/common.sh"

die() { echo "error: $*" >&2; exit 1; }

case "${1:-}" in
    -h | --help) sed -n 2,3p "$0"; exit 0 ;;
esac

if [ -d "$FX991_DATA_DIR" ]; then
    resolved=$(realpath -m "$FX991_DATA_DIR")
    [ -n "$resolved" ] && [ "$resolved" != "/" ] && [ "$resolved" != "$(realpath -m "$HOME")" ] && [ "$resolved" != "$(realpath -m "$DATA_DIR")" ] ||
        die "refusing to delete unsafe FX991_DATA_DIR: $FX991_DATA_DIR"
    echo "Removing $FX991_DATA_DIR"
    rm -rf -- "$FX991_DATA_DIR"
fi

rm -f -- "$BIN_DIR/fx991es" "$DATA_DIR/applications/fx991es.desktop" "$DATA_DIR/icons/fx991es.ico"
[ "${1:-}" != --purge ] || rm -rf -- "$CACHE_DIR"
echo "Uninstalled."
