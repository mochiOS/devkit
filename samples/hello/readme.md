# hello sample

A minimal C application for the native SDK. It prints a greeting and echoes an
optional first argument.

## Requirements

Install the `org.mochios.development-tools` MPKG with `pkg install` (see
`docs/services/posix-native-development-tools.md`). The package places the SDK
and the clang driver under `/libraries/mochios-sdk`; they are not part of the
System image.

## Build and run in the guest

```sh
/libraries/mochios-sdk/samples/hello/build.sh
```

`build.sh` invokes `/libraries/mochios-sdk/bin/clang` (override with `CC`),
puts `/libraries/mochios-sdk/bin` on `PATH` so clang can find the mochiOS `ld`,
and lets the driver find its SDK next to itself; no SDK path or target flag is
passed. The same `PATH` entry lets you run `clang`, `ld` and `msign` without the
full path. The System image is immutable, so the
executable is written to `${TMPDIR:-/tmp}/hello` and then run. Override the
executable path when needed:

```sh
OUTPUT=$HOME/hello /libraries/mochios-sdk/samples/hello/build.sh
```

The script exits non-zero when the compiler is missing or the build fails; it
never runs a stale executable or reports a failed build as success.

## Signing test packages

The development-tools package contains no certificate, key or token. The
public development signing identity in `tools/devkit/fixtures/development` is
test material only and is injected by the test harness, never shipped in the
package. Never trust it in a production image.

## Not included

The guest image does not contain a Rust compiler, and `mpack` is currently only
built as a host tool. Creating MPKG files in the guest therefore needs those
tools added to the target build first.
