#!/usr/bin/env bash
# End-to-end checks against a throwaway prefix. Needs wine; "launch" needs a graphical session.
# Usage: tests/integration.sh [install] [launch] [uninstall]   (default: all three, in order)
# FX991_INSTALLER=path skips the download; FX991_TEST_ROOT=dir keeps state between runs.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/lib.sh"

T=${FX991_TEST_ROOT:-$(mktemp -d)}
export FX991_PREFIX="$T/prefix" FX991_BIN_DIR="$T/bin" XDG_DATA_HOME="$T/data"
. "$ROOT/lib/common.sh"
export WINEPREFIX="$FX991_PREFIX" WINEDEBUG=-all
echo "test root: $T"

run_install() {
    "$ROOT/install.sh" --unattended ${FX991_INSTALLER:+"$FX991_INSTALLER"} > "$T/install.log" 2>&1 ||
        { tail -20 "$T/install.log"; return 1; }
}
has_font() { [ -n "$(find "$FX991_PREFIX/drive_c/windows/Fonts" -iname "$1" 2>/dev/null)" ]; }
reg_version() { # guard: wine would otherwise silently create a fresh prefix
    [ -d "$FX991_PREFIX/drive_c" ] && wine reg query 'HKLM\SOFTWARE\CASIO\ESPLUSemulator4\fx-991ES PLUS C\Version' /v Version /reg:32 2>/dev/null | grep -q 0x9c40; } # MSI "#40000" = DWORD 40000
is_ico() { file -b "$1" 2>/dev/null | grep -q 'MS Windows icon'; }

phase_install() {
    echo "== install"
    assert "install.sh --unattended succeeds" run_install
    assert "emulator exe installed" [ -f "$FX991_PREFIX/drive_c/$APP_EXE" ]
    assert "installed exe is CASIO's original" sha256_ok "$FX991_PREFIX/drive_c/$APP_EXE" "$APP_SHA256"
    assert "registry Version = 40000" reg_version
    assert "font es03.ttf installed" has_font es03.ttf
    assert "font es04.ttf installed" has_font es04.ttf
    assert "launcher installed" [ -x "$FX991_BIN_DIR/fx991es" ]
    assert "desktop entry runs launcher" grep -qx "Exec=\"$FX991_BIN_DIR/fx991es\"" "$DATA_DIR/applications/fx991es.desktop"
    assert "icon is a valid .ico" is_ico "$DATA_DIR/icons/fx991es.ico"
    assert "launcher shows it as a Calculator" grep -qx "GenericName=Calculator" "$DATA_DIR/applications/fx991es.desktop"
    assert "launcher finds it by 'calc'" grep -qE "^Keywords=(.*;)?calc;" "$DATA_DIR/applications/fx991es.desktop"
}

had_default_wine=$([ -d "$HOME/.wine" ] && echo yes)
run_uninstall() { "$ROOT/uninstall.sh" > "$T/uninstall.log" 2>&1 || { tail -20 "$T/uninstall.log"; return 1; }; }

phase_uninstall() {
    echo "== uninstall"
    assert "uninstall.sh succeeds" run_uninstall
    assert "prefix removed" [ ! -e "$FX991_PREFIX" ]
    assert "launcher removed" [ ! -e "$FX991_BIN_DIR/fx991es" ]
    assert "desktop entry removed" [ ! -e "$DATA_DIR/applications/fx991es.desktop" ]
    assert "icon removed" [ ! -e "$DATA_DIR/icons/fx991es.ico" ]
    assert "~/.wine left alone" [ "$([ -d "$HOME/.wine" ] && echo yes)" = "$had_default_wine" ]
    refute "refuses to delete ~/.wine" env FX991_PREFIX="$HOME/.wine" "$ROOT/uninstall.sh"
}

WM_CLASS="fx-991es plus c emulator.exe"
window_titles() { # titles of the emulator's windows (Hyprland, else X11)
    if [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
        hyprctl clients -j | python3 -I -c 'import json,sys; [print(c["title"]) for c in json.load(sys.stdin) if c["class"].lower() == sys.argv[1]]' "$WM_CLASS"
    else
        xdotool search --class "$WM_CLASS" getwindowname %@ 2> /dev/null
    fi
}
wait_for_window() { for _ in $(seq 45); do [ -n "$(window_titles)" ] && return 0; sleep 1; done; return 1; }
app_running() { pgrep -f "fx-991ES PLUS C Emulator.exe" > /dev/null; }

phase_launch() {
    echo "== launch"
    "$FX991_BIN_DIR/fx991es" > "$T/launch.log" 2>&1 &
    assert "emulator window appears" wait_for_window
    window_titles | sed 's/^/       window: /'
    sleep 3
    assert "emulator still running after 3 s" app_running
    command -v grim > /dev/null && grim "$T/launch.png" && echo "       screenshot: $T/launch.png"
    wineserver -k
}

phases=("$@")
[ $# -gt 0 ] || phases=(install launch uninstall)
for phase in "${phases[@]}"; do
    if declare -F "phase_$phase" > /dev/null; then "phase_$phase"; else fail "unknown phase: $phase"; fi
done
finish
