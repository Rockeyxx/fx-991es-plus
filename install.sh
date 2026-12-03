#!/usr/bin/env bash
# Build and install the native CASIO fx-991ES PLUS C Emulator on Linux.
# Usage: ./install.sh [--unattended] [path/to/installer.exe]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd)
. "$ROOT/lib/common.sh"

die() { echo "error: $*" >&2; exit 1; }

unattended=0
installer=
for arg; do
    case $arg in
        --unattended) unattended=1 ;;
        -h | --help) sed -n 2,3p "$0"; exit 0 ;;
        *) installer=$arg ;;
    esac
done

command -v cargo > /dev/null || die "cargo is not installed (install Rust via rustup or distro packages)"
command -v curl > /dev/null || die "curl is not installed"

mkdir -p "$CACHE_DIR"
if [ -z "$installer" ]; then
    installer="$CACHE_DIR/installer.exe"
    if [ ! -f "$installer" ]; then
        echo "Downloading installer (upstream commit ${UPSTREAM_COMMIT:0:7})..."
        fetch_installer "$installer"
    fi
fi
[ -f "$installer" ] || die "installer not found: $installer"
sha256_ok "$installer" "$INSTALLER_SHA256" || die "$installer does not match the pinned SHA-256"

echo "Building native fx-991ES PLUS C emulator (release)..."
cargo build --workspace --release --manifest-path "$ROOT/Cargo.toml"

icon="$DATA_DIR/icons/fx991es.ico"
mkdir -p "$BIN_DIR" "$DATA_DIR/applications" "$DATA_DIR/icons" "$FX991_DATA_DIR"

echo "Extracting ROM, skin, and icon into $FX991_DATA_DIR..."
"$ROOT/target/release/fx991es-extract" \
    --input "$installer" \
    --out-dir "$FX991_DATA_DIR" \
    --icon-out "$icon"

[ -f "$FX991_DATA_DIR/rom.bin" ] || die "extractor finished without rom.bin"
sha256_ok "$FX991_DATA_DIR/rom.bin" "$ROM_SHA256" || die "extracted rom.bin does not match expected SHA-256"
[ -f "$FX991_DATA_DIR/assets.json" ] || die "extractor finished without assets.json"
[ -f "$icon" ] || die "extractor finished without $icon"

if [ "$unattended" -eq 0 ] && [ -t 0 ] && [ -f "$FX991_DATA_DIR/License.rtf" ]; then
    echo ""
    echo "=== CASIO Software License (extracted from installer) ==="
    python3 -c '
import re, sys
raw = open(sys.argv[1], "rb").read().decode("latin1", errors="replace")
txt = re.sub(r"\\par\b|\\line\b", "\n", raw)
txt = re.sub(r"\\tab\b", "\t", txt)
txt = re.sub(r"\{\\\*[^}]*\}", "", txt)
txt = re.sub(r"\\[a-zA-Z]+-?\d*\s?", "", txt)
txt = txt.replace("{", "").replace("}", "")
lines = [l.strip() for l in txt.splitlines() if l.strip()]
print("\n".join(lines[:40]))
' "$FX991_DATA_DIR/License.rtf" 2>/dev/null || true
    printf "\nAccept CASIO software license terms? [y/N] "
    read -r reply
    case $reply in
        [yY] | [yY][eE][sS]) ;;
        *)
            rm -rf -- "$FX991_DATA_DIR" "$icon"
            die "license declined; installation aborted"
            ;;
    esac
fi

install -m 755 "$ROOT/target/release/fx991es" "$BIN_DIR/fx991es"

cat > "$DATA_DIR/applications/fx991es.desktop" << EOF
[Desktop Entry]
Type=Application
Name=fx-991ES PLUS C Emulator
GenericName=Calculator
Keywords=calc;calculator;casio;fx-991;scientific;math;
Comment=Native CASIO fx-991ES PLUS C emulator
Exec="$BIN_DIR/fx991es"
Icon=$icon
Terminal=false
Categories=Education;Math;
StartupWMClass=fx991es
EOF

case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "note: $BIN_DIR is not on your PATH" ;; esac
echo "Done. Run 'fx991es' or pick \"fx-991ES PLUS C Emulator\" in your app launcher."
