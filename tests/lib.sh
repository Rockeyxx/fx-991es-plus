# Tiny assertion helpers shared by tests/*.sh
FAILS=0

pass() { printf '  ok   %s\n' "$1"; }
fail() { printf '  FAIL %s\n' "$1"; FAILS=$((FAILS + 1)); }

assert() { # assert <description> <command...>
    local desc=$1; shift
    if "$@"; then pass "$desc"; else fail "$desc"; fi
}

refute() { # refute <description> <command...>
    local desc=$1; shift
    if "$@"; then fail "$desc"; else pass "$desc"; fi
}

finish() {
    if [ "$FAILS" -eq 0 ]; then echo "all passed"; else echo "$FAILS failed"; exit 1; fi
}
