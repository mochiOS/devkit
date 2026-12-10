#!/usr/bin/env bash
# Build and run the hello sample with the SDK staged in /system/developer.
set -euo pipefail

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
clang=${CC:-/system/developer/bin/clang}
# The System image is immutable, so build into a writable directory.
output=${OUTPUT:-${TMPDIR:-/tmp}/hello}

if [[ ! -x $clang ]]; then
    echo "hello: $clang is not executable; enable USER_INSTALL_DEVELOPER_TOOLS=y and rebuild the image" >&2
    exit 1
fi

rm -f "$output"
"$clang" -O2 -o "$output" "$here/hello.c"
[[ -x $output ]] || { echo "hello: compiler did not produce $output" >&2; exit 1; }
"$output"
