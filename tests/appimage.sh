#!/usr/bin/env bash
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/lib.sh"
. "$ROOT/lib/common.sh"

APPIMAGE=${FX991_APPIMAGE:-$ROOT/dist/fx991es-x86_64.AppImage}
INSTALLER=${FX991_INSTALLER:-$HOME/.cache/fx991esplusc/installer.exe}

[ -x "$APPIMAGE" ] || fail "AppImage not built or not executable: $APPIMAGE"
[ -f "$INSTALLER" ] || { echo "SKIPPED: $INSTALLER not found"; exit 0; }
for tool in xvfb-run xdotool magick; do
    command -v "$tool" >/dev/null || { echo "SKIPPED: $tool not installed"; exit 0; }
done

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export HOME="$T/home"
export XDG_DATA_HOME="$T/data"
export XDG_CACHE_HOME="$T/cache"
export FX991_DATA_DIR="$T/fxdata"
export APPIMAGE_EXTRACT_AND_RUN=1
export APPIMAGELAUNCHER_DISABLE=1
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"

echo "== appimage (--help without extracting)"
assert "AppImage --help exits 0" "$APPIMAGE" --help
assert "AppImage --help does not create rom.bin" [ ! -e "$FX991_DATA_DIR/rom.bin" ]

echo "== appimage (first-run bootstrap + off-screen GUI)"
env -u WAYLAND_DISPLAY FX991_UNATTENDED=1 FX991_INSTALLER="$INSTALLER" \
    xvfb-run -a -s '-screen 0 800x900x24' bash -c '
    "$1" > "$2/app.log" 2>&1 & pid=$!
    for _ in $(seq 60); do xdotool search --name "fx-991ES" >/dev/null 2>&1 && break; sleep 0.25; done
    sleep 1
    w=$(xdotool search --name "fx-991ES" | head -1)
    eval "$(xdotool getwindowgeometry --shell "$w")"
    printf "%sx%s\n" "$WIDTH" "$HEIGHT" > "$2/geom"
    xdotool windowfocus --sync "$w"
    for k in 1 plus 2 Return; do xdotool key --window "$w" $k; sleep 0.4; done
    sleep 1
    import -window root "$2/after.png"
    kill -0 $pid && echo alive > "$2/alive"
    kill $pid; wait $pid 2>/dev/null
' _ "$APPIMAGE" "$T"

ink() { magick "$1" -crop 36x24+200+140 -colorspace gray -threshold 40% -negate -format '%[fx:mean*w*h]' info:; }
assert "AppImage bootstrapped rom.bin" sha256_ok "$FX991_DATA_DIR/rom.bin" "$ROM_SHA256"
assert "AppImage bootstrapped assets.json" [ -f "$FX991_DATA_DIR/assets.json" ]
assert "AppImage window stays alive" test -f "$T/alive"
assert "AppImage opens at 289x582" grep -qx "289x582" "$T/geom"
assert "AppImage draws 1+2=3 result" [ "$(ink "$T/after.png")" != 0 ]
refute "AppImage logged no CPU error" grep -q "CPU stopped" "$T/app.log"

echo "== appimage (offline second run without FX991_INSTALLER)"
env -u WAYLAND_DISPLAY -u FX991_INSTALLER \
    xvfb-run -a -s '-screen 0 800x900x24' bash -c '
    "$1" > "$2/app2.log" 2>&1 & pid=$!
    for _ in $(seq 40); do xdotool search --name "fx-991ES" >/dev/null 2>&1 && break; sleep 0.2; done
    kill -0 $pid && echo alive2 > "$2/alive2"
    kill $pid; wait $pid 2>/dev/null
' _ "$APPIMAGE" "$T"
assert "AppImage second run stays alive offline" test -f "$T/alive2"
finish
