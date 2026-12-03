#!/usr/bin/env bash
# End-to-end checks against a throwaway data/bin root.
# Usage: tests/integration.sh [install] [smoke] [launch] [uninstall]   (default: all four)
# FX991_INSTALLER=path skips the download; FX991_TEST_ROOT=dir keeps state between runs.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/lib.sh"

if [ -n "${FX991_TEST_ROOT:-}" ]; then
    T=$FX991_TEST_ROOT
    mkdir -p "$T"
else
    T=$(mktemp -d)
    trap 'rm -rf "$T"' EXIT
fi

export FX991_BIN_DIR="$T/bin" XDG_DATA_HOME="$T/data" FX991_DATA_DIR="$T/data/fx991es"
. "$ROOT/lib/common.sh"
echo "test root: $T"

run_install() {
    "$ROOT/install.sh" --unattended ${FX991_INSTALLER:+"$FX991_INSTALLER"} > "$T/install.log" 2>&1 ||
        { tail -30 "$T/install.log"; return 1; }
}
is_ico() { file -b "$1" 2>/dev/null | grep -q 'MS Windows icon'; }

phase_install() {
    echo "== install"
    assert "install.sh --unattended succeeds" run_install
    assert "rom.bin extracted" [ -f "$FX991_DATA_DIR/rom.bin" ]
    assert "rom.bin matches ROM_SHA256" sha256_ok "$FX991_DATA_DIR/rom.bin" "$ROM_SHA256"
    assert "assets.json extracted" [ -f "$FX991_DATA_DIR/assets.json" ]
    assert "face.bmp extracted" test -f "$FX991_DATA_DIR/skin/small/face.bmp" -a -f "$FX991_DATA_DIR/skin/large/face.bmp"
    assert "binary installed" [ -x "$FX991_BIN_DIR/fx991es" ]
    assert "desktop entry runs binary" grep -qx "Exec=\"$FX991_BIN_DIR/fx991es\"" "$DATA_DIR/applications/fx991es.desktop"
    assert "desktop StartupWMClass matches app_id" grep -qx "StartupWMClass=fx991es" "$DATA_DIR/applications/fx991es.desktop"
    assert "icon is a valid .ico" is_ico "$DATA_DIR/icons/fx991es.ico"
    assert "launcher shows it as a Calculator" grep -qx "GenericName=Calculator" "$DATA_DIR/applications/fx991es.desktop"
    assert "launcher finds it by 'calc'" grep -qE "^Keywords=(.*;)?calc;" "$DATA_DIR/applications/fx991es.desktop"
}

phase_smoke() {
    echo "== smoke (real ROM headless)"
    assert "cargo test --workspace -- --include-ignored passes" \
        cargo test --manifest-path "$ROOT/Cargo.toml" --workspace -- --include-ignored
}

phase_launch() {
    echo "== launch (off-screen Xvfb)"
    assert "fx991es --help exits 0" "$FX991_BIN_DIR/fx991es" --help
    assert "gui_xvfb.sh passes off-screen" \
        env FX991_BIN="$FX991_BIN_DIR/fx991es" FX991_DATA_DIR="$FX991_DATA_DIR" bash "$ROOT/tests/gui_xvfb.sh"
}

run_uninstall() { "$ROOT/uninstall.sh" > "$T/uninstall.log" 2>&1 || { tail -20 "$T/uninstall.log"; return 1; }; }

phase_uninstall() {
    echo "== uninstall"
    mkdir -p "$(dirname "$LEGACY_WINE_PREFIX/drive_c/$LEGACY_APP_EXE")"
    touch "$LEGACY_WINE_PREFIX/drive_c/$LEGACY_APP_EXE"
    assert "uninstall.sh succeeds" run_uninstall
    assert "FX991_DATA_DIR removed" [ ! -e "$FX991_DATA_DIR" ]
    assert "legacy Wine prefix removed" [ ! -e "$LEGACY_WINE_PREFIX" ]
    assert "binary removed" [ ! -e "$FX991_BIN_DIR/fx991es" ]
    assert "desktop entry removed" [ ! -e "$DATA_DIR/applications/fx991es.desktop" ]
    assert "icon removed" [ ! -e "$DATA_DIR/icons/fx991es.ico" ]
    mkdir -p "$T/unrelated"
    printf 'keep\n' > "$T/unrelated/important.txt"
    refute "refuses to delete FX991_DATA_DIR without emulator assets" \
        env FX991_DATA_DIR="$T/unrelated" "$ROOT/uninstall.sh"
    assert "unrelated file survives refused uninstall" [ -f "$T/unrelated/important.txt" ]
    mkdir -p "$T/fakehome/.wine"
    refute "refuses to delete ~/.wine" env HOME="$T/fakehome" FX991_PREFIX="$T/fakehome/.wine" "$ROOT/uninstall.sh"
    assert "~/.wine survives refused uninstall" [ -d "$T/fakehome/.wine" ]
    mkdir -p "$T/other_prefix"
    printf 'keep\n' > "$T/other_prefix/keep.txt"
    refute "refuses to delete Wine prefix without CASIO exe" \
        env FX991_PREFIX="$T/other_prefix" "$ROOT/uninstall.sh"
    assert "other prefix file survives refused uninstall" [ -f "$T/other_prefix/keep.txt" ]
}

phases=("$@")
[ $# -gt 0 ] || phases=(install smoke launch uninstall)
for phase in "${phases[@]}"; do
    if declare -F "phase_$phase" > /dev/null; then "phase_$phase"; else fail "unknown phase: $phase"; fi
done
finish
