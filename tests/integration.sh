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
}

for phase in "${@:-install}"; do "phase_$phase"; done
finish
