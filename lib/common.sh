# Shared constants and helpers for install.sh, uninstall.sh, bin/fx991es and tests.
# Values come from static analysis of the pinned upstream installer (see docs/).

UPSTREAM_COMMIT=88292296b70f4dc5eaefbd6b686b5e7e2e9ed9cc
UPSTREAM_URL="https://github.com/kishyassin/casio-fx-991es-emulator/raw/$UPSTREAM_COMMIT/fx-991ES%20PLUS%20C%20Emulator%20Ver.4.00.exe"
INSTALLER_SHA256=78a5b28f586fe097571973b9adb73194f51af87d9d7f6bb51338688dcb1e3984
INSTALLER_SIZE=14172160

# The installer is a small stub; CASIO's real MSI is its resource MSI/DATA.
MSI_OFFSET=65932
MSI_LENGTH=14090752
MSI_SHA256=98c2078cad4e01e17099b353a6a3b204adc2beead904a37b81ca4d1667227fe6
PRODUCT_CODE='{5A63D248-9EAC-4C46-93CC-0D2E98AE61E0}'

FX991_PREFIX=${FX991_PREFIX:-${XDG_DATA_HOME:-$HOME/.local/share}/wineprefixes/casio-fx991esplusc}
CACHE_DIR=${XDG_CACHE_HOME:-$HOME/.cache}/fx991esplusc
BIN_DIR=${FX991_BIN_DIR:-$HOME/.local/bin}
DATA_DIR=${XDG_DATA_HOME:-$HOME/.local/share}
APP_EXE="Program Files (x86)/CASIO/fx-ES PLUS Emulator Ver. 4/fx-991ES PLUS C Emulator/fx-991ES PLUS C Emulator.exe"
APP_SHA256=0aea6f4ed88396a974374ebc0e0ab0cfa5b78f02c6a0961fda86c69ea15013b3

# The app's 256x256 32-bit icon (RT_ICON 9) is stored as a raw DIB.
ICON_OFFSET=1029060
ICON_LENGTH=270376

carve() { # carve <src> <offset> <length> [dst]  (stdout when dst is omitted)
    dd if="$1" bs=4M iflag=skip_bytes,count_bytes skip="$2" count="$3" status=none ${4:+"of=$4"}
}

sha256_ok() { # sha256_ok <file> <expected-hex>
    [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$2" ]
}

le32() { printf '\\x%02x\\x%02x\\x%02x\\x%02x' $(($1 & 255)) $(($1 >> 8 & 255)) $(($1 >> 16 & 255)) $(($1 >> 24 & 255)); }

make_ico() { # make_ico <src> <offset> <length> <dst>: wrap one 256px 32-bit DIB as a .ico
    printf "\\x00\\x00\\x01\\x00\\x01\\x00\\x00\\x00\\x00\\x00\\x01\\x00\\x20\\x00$(le32 "$3")$(le32 22)" > "$4"
    carve "$1" "$2" "$3" >> "$4"
}

fetch_installer() { # fetch_installer <dst>
    curl -fL --retry 3 -o "$1.part" "$UPSTREAM_URL" && mv "$1.part" "$1"
}
