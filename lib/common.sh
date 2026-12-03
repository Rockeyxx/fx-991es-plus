# Shared constants and helpers for install.sh, uninstall.sh, and tests.
# Values come from static analysis of the pinned upstream installer (see docs/).

UPSTREAM_COMMIT=88292296b70f4dc5eaefbd6b686b5e7e2e9ed9cc
UPSTREAM_URL="https://github.com/kishyassin/casio-fx-991es-emulator/raw/$UPSTREAM_COMMIT/fx-991ES%20PLUS%20C%20Emulator%20Ver.4.00.exe"
INSTALLER_SHA256=78a5b28f586fe097571973b9adb73194f51af87d9d7f6bb51338688dcb1e3984
INSTALLER_SIZE=14172160

MSI_OFFSET=65932
MSI_LENGTH=14090752
MSI_SHA256=98c2078cad4e01e17099b353a6a3b204adc2beead904a37b81ca4d1667227fe6

FXESPLUS_P16_SHA256=337334de19ab05c374eb73983d72b6cd6f5e54806577b7d8590d5487c2ed41cf
ROM_SHA256=db2914945be2fac68bf20535edd1ce7b4e24ad1bed1117dc76a182f6f879cffb

CACHE_DIR=${XDG_CACHE_HOME:-$HOME/.cache}/fx991esplusc
BIN_DIR=${FX991_BIN_DIR:-$HOME/.local/bin}
DATA_DIR=${XDG_DATA_HOME:-$HOME/.local/share}
FX991_DATA_DIR=${FX991_DATA_DIR:-$DATA_DIR/fx991es}
LEGACY_WINE_PREFIX=${FX991_PREFIX:-$DATA_DIR/wineprefixes/casio-fx991esplusc}
LEGACY_APP_EXE="Program Files (x86)/CASIO/fx-ES PLUS Emulator Ver. 4/fx-991ES PLUS C Emulator/fx-991ES PLUS C Emulator.exe"

carve() {
    dd if="$1" bs=4M iflag=skip_bytes,count_bytes skip="$2" count="$3" status=none ${4:+"of=$4"}
}

sha256_ok() {
    [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$2" ]
}

fetch_installer() {
    curl -fL --retry 3 -o "$1.part" "$UPSTREAM_URL" && mv "$1.part" "$1"
}

rtf_excerpt() {
    if command -v python3 >/dev/null 2>&1; then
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
' "$1" 2>/dev/null || true
    else
        tr -d '\r' < "$1" | sed -e 's/{\\\*[^}]*}//g' -e 's/\\[a-zA-Z]*-\?[0-9]* *//g' -e 's/[{}]//g' | grep -v '^[[:space:]]*$' | head -n 40 || true
    fi
}
