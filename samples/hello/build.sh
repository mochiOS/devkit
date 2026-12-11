#!/usr/bin/env bash
# Build and run the hello sample with the development-tools MPKG installed.
set -euo pipefail

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
prefix=/libraries/mochios-sdk
clang=${CC:-$prefix/bin/clang}
# clang invokes the mochiOS ld by name; keep the SDK tools on PATH.
export PATH=$prefix/bin:$PATH
# The System image is immutable, so build into a writable directory.
output=${OUTPUT:-${TMPDIR:-/tmp}/hello}

if [[ ! -x $clang ]]; then
    echo "hello: $clang is not executable; install the org.mochios.development-tools package or set CC" >&2
    exit 1
fi

rm -f "$output"
"$clang" -O2 -o "$output" "$here/hello.c"
[[ -x $output ]] || { echo "hello: compiler did not produce $output" >&2; exit 1; }
"$output"
