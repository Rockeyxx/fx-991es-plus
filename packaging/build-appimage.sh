#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/lib/common.sh"

APPIMAGETOOL_VERSION=1.9.1
APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-x86_64.AppImage"
APPIMAGETOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0

skip_build=0
out_path="$ROOT/dist/fx991es-x86_64.AppImage"
for arg in "$@"; do
    case "$arg" in
        --skip-build) skip_build=1 ;;
        -h|--help)
            echo "Usage: ./packaging/build-appimage.sh [--skip-build] [output.AppImage]"
            exit 0
            ;;
        *) out_path=$arg ;;
    esac
done

if [ "$skip_build" -eq 0 ]; then
    cargo build --workspace --release --manifest-path "$ROOT/Cargo.toml"
fi

[ -x "$ROOT/target/release/fx991es" ] || { echo "error: missing release binary fx991es" >&2; exit 1; }
[ -x "$ROOT/target/release/fx991es-extract" ] || { echo "error: missing release binary fx991es-extract" >&2; exit 1; }

tool=${FX991_APPIMAGETOOL:-}
if [ -z "$tool" ]; then
    if command -v appimagetool >/dev/null 2>&1; then
        tool=$(command -v appimagetool)
    else
        mkdir -p "$CACHE_DIR"
        tool="$CACHE_DIR/appimagetool-$APPIMAGETOOL_VERSION-x86_64.AppImage"
        if [ ! -f "$tool" ]; then
            echo "Downloading appimagetool $APPIMAGETOOL_VERSION..."
            curl -fL --retry 3 -o "$tool.part" "$APPIMAGETOOL_URL" && mv "$tool.part" "$tool"
        fi
        sha256_ok "$tool" "$APPIMAGETOOL_SHA256" || {
            echo "error: appimagetool SHA-256 mismatch" >&2
            exit 1
        }
        chmod 755 "$tool"
    fi
fi

stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
appdir="$stage/fx991es.AppDir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/lib" "$appdir/usr/share/icons/hicolor/scalable/apps" "$(dirname "$out_path")"

install -m 755 "$ROOT/target/release/fx991es" "$appdir/usr/bin/fx991es"
install -m 755 "$ROOT/target/release/fx991es-extract" "$appdir/usr/bin/fx991es-extract"
install -m 644 "$ROOT/lib/common.sh" "$appdir/usr/lib/common.sh"
install -m 755 "$ROOT/packaging/AppRun" "$appdir/AppRun"
install -m 644 "$ROOT/packaging/fx991es.svg" "$appdir/fx991es.svg"
install -m 644 "$ROOT/packaging/fx991es.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/fx991es.svg"
ln -sf fx991es.svg "$appdir/.DirIcon"

cat > "$appdir/fx991es.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=fx-991ES PLUS C Emulator
GenericName=Calculator
Keywords=calc;casio;fx-991;scientific;math;
Comment=Native CASIO fx-991ES PLUS C emulator
Exec=fx991es
Icon=fx991es
Terminal=false
Categories=Education;Math;
StartupWMClass=fx991es
EOF

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$appdir/fx991es.desktop"
fi

ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 APPIMAGELAUNCHER_DISABLE=1 "$tool" --no-appstream "$appdir" "$out_path"
chmod 755 "$out_path"
sha256sum "$out_path" > "$out_path.sha256"
echo "Built AppImage: $out_path"
