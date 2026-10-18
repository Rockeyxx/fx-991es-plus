#!/usr/bin/env bash
# Install CASIO fx-991ES PLUS C Emulator Ver. 4.00 into its own Wine prefix.
# Usage: ./install.sh [--unattended] [path/to/installer.exe]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd)
. "$ROOT/lib/common.sh"

die() { echo "error: $*" >&2; exit 1; }

ui=() # default: CASIO's InstallShield wizard, so its licence is shown
installer=
for arg; do
    case $arg in
        --unattended) ui=(/qn) ;;
        -h | --help) sed -n 2,3p "$0"; exit 0 ;;
        *) installer=$arg ;;
    esac
done

command -v wine > /dev/null || die "wine is not installed (Arch: sudo pacman -S wine)"

mkdir -p "$CACHE_DIR"
if [ -z "$installer" ]; then
    installer="$CACHE_DIR/installer.exe"
    if [ ! -f "$installer" ]; then
        echo "Downloading installer (upstream commit ${UPSTREAM_COMMIT:0:7})..."
        fetch_installer "$installer"
    fi
fi
sha256_ok "$installer" "$INSTALLER_SHA256" || die "$installer does not match the pinned SHA-256"

# Install CASIO's MSI directly; the uploader's wrapper stub never runs.
msi="$CACHE_DIR/fx991esplusc.msi"
carve "$installer" "$MSI_OFFSET" "$MSI_LENGTH" "$msi"
sha256_ok "$msi" "$MSI_SHA256" || die "carved MSI does not match the pinned SHA-256"

# No Mono/Gecko prompts (the app uses neither) and no stray Wine menu entries.
export WINEPREFIX="$FX991_PREFIX" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=;winemenubuilder.exe=d"
echo "Preparing Wine prefix $WINEPREFIX..."
wineboot -u
echo "Installing CASIO fx-991ES PLUS C Emulator..."
wine msiexec /i "$(winepath -w "$msi")" "${ui[@]}"
wineserver -w
app="$WINEPREFIX/drive_c/$APP_EXE"
[ -f "$app" ] || die "MSI finished but $app is missing"

mkdir -p "$BIN_DIR" "$DATA_DIR/applications" "$DATA_DIR/icons"
sed -e "s|@PREFIX@|$FX991_PREFIX|" -e "s|@APP_EXE@|$APP_EXE|" "$ROOT/bin/fx991es" > "$BIN_DIR/fx991es"
chmod +x "$BIN_DIR/fx991es"

icon="$DATA_DIR/icons/fx991es.ico"
sha256_ok "$app" "$APP_SHA256" && make_ico "$app" "$ICON_OFFSET" "$ICON_LENGTH" "$icon"

cat > "$DATA_DIR/applications/fx991es.desktop" << EOF
[Desktop Entry]
Type=Application
Name=fx-991ES PLUS C Emulator
GenericName=Calculator
Keywords=calc;calculator;casio;fx-991;scientific;math;
Comment=CASIO scientific calculator emulator (runs in Wine)
Exec="$BIN_DIR/fx991es"
Icon=$icon
Terminal=false
Categories=Education;Math;
StartupWMClass=fx-991es plus c emulator.exe
EOF

case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "note: $BIN_DIR is not on your PATH" ;; esac
echo "Done. Run 'fx991es' or pick \"fx-991ES PLUS C Emulator\" in your app launcher."
