#!/usr/bin/env bash
# Fast tests: no network, no Wine.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/lib.sh"
. "$ROOT/lib/common.sh"

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

printf 'HEADERpayloadTRAILER' > "$tmp/src"
carve "$tmp/src" 6 7 "$tmp/out"
assert "carve extracts exact byte range" [ "$(cat "$tmp/out")" = payload ]

good=$(printf payload | sha256sum | cut -d' ' -f1)
assert "sha256_ok accepts matching hash" sha256_ok "$tmp/out" "$good"
refute "sha256_ok rejects wrong hash" sha256_ok "$tmp/out" "${good%?}0"

make_ico "$tmp/src" 6 7 "$tmp/icon.ico"
hdr=$(od -An -tx1 -N22 "$tmp/icon.ico" | tr -d ' \n')
assert "make_ico writes ICONDIR + one 32-bit 256px entry" [ "$hdr" = 00000100010000000000010020000700000016000000 ]
assert "make_ico appends the image bytes" [ "$(tail -c +23 "$tmp/icon.ico")" = payload ]

assert "constants: MSI fits inside installer" [ $((MSI_OFFSET + MSI_LENGTH)) -le "$INSTALLER_SIZE" ]
assert "constants: prefix is not ~/.wine" [ "$FX991_PREFIX" != "$HOME/.wine" ]

finish
