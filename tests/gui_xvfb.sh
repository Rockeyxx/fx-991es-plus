#!/usr/bin/env bash
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/lib.sh"

for tool in xvfb-run xdotool magick; do
    command -v "$tool" >/dev/null || { echo "SKIPPED: $tool not installed"; exit 0; }
done
[ -f "${FX991_DATA_DIR:-}/rom.bin" ] || { echo "FAIL: FX991_DATA_DIR must hold extracted rom.bin"; exit 1; }

BIN=${FX991_BIN:-$ROOT/target/release/fx991es}
T=$(mktemp -d)
echo "== gui (Xvfb, off-screen)"

env -u WAYLAND_DISPLAY xvfb-run -a -s '-screen 0 800x900x24' bash -c '
    "$1" > "$2/app.log" 2>&1 & pid=$!
    for _ in $(seq 50); do xdotool search --name "fx-991ES" >/dev/null 2>&1 && break; sleep 0.2; done
    sleep 1
    import -window root "$2/before.png"
    w=$(xdotool search --name "fx-991ES" | head -1)
    eval "$(xdotool getwindowgeometry --shell "$w")"
    printf "%sx%s\n" "$WIDTH" "$HEIGHT" > "$2/geom"
    xdotool windowfocus --sync "$w"
    for k in 1 plus 2 Return; do xdotool key --window "$w" $k; sleep 0.4; done
    sleep 1
    import -window root "$2/keyboard.png"
    for xy in "72 685" "330 740"; do xdotool mousemove $xy click 1; sleep 0.4; done
    sleep 1
    import -window root "$2/tapped.png"
    kill -0 $pid && echo alive > "$2/alive"
    kill $pid; wait $pid 2>/dev/null
' _ "$BIN" "$T"

ink() { magick "$1" -crop 40x30+315+215 -colorspace gray -threshold 30% -negate -format '%[fx:mean*w*h]' info:; }
result_blank() { [ "$(ink "$T/before.png")" = 0 ]; }
result_drawn() { [ "$(ink "$T/keyboard.png")" != 0 ]; }
input_line() { magick "$1" -crop 120x40+50+135 png:-; }
taps_changed_input() { ! cmp -s <(input_line "$T/keyboard.png") <(input_line "$T/tapped.png"); }

assert "window stays alive" test -f "$T/alive"
assert "window opens at fixed 405x816 face size" grep -qx "405x816" "$T/geom"
assert "result area blank at boot" result_blank
assert "keyboard 1 + 2 Enter draws a result" result_drawn
assert "mouse taps on 1 and = after keyboard input register" taps_changed_input
refute "no CPU error logged" grep -q "CPU stopped" "$T/app.log"
finish
