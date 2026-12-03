#!/usr/bin/env bash
# Fast tests: no network, no cached installer required.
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

assert "constants: MSI fits inside installer" [ $((MSI_OFFSET + MSI_LENGTH)) -le "$INSTALLER_SIZE" ]
assert "constants: FX991_DATA_DIR is distinct from DATA_DIR" [ "$FX991_DATA_DIR" != "$DATA_DIR" ]
assert "constants: ROM_SHA256 is 64 hex chars" [ "${#ROM_SHA256}" -eq 64 ]

for s in install.sh uninstall.sh packaging/AppRun packaging/build-appimage.sh tests/appimage.sh; do
    assert "shell syntax valid: $s" bash -n "$ROOT/$s"
done

assert "cargo test --workspace passes" cargo test --manifest-path "$ROOT/Cargo.toml" --workspace

finish
