# hello sample

A minimal C application for the native SDK. It prints a greeting and echoes an
optional first argument.

## Requirements

The image must be built with `USER_INSTALL_DEVELOPER_TOOLS=y`, which stages the
SDK and the clang driver under `/system/developer` (see
`docs/services/posix-native-development-tools.md`).

## Build and run in the guest

```sh
/system/developer/samples/hello/build.sh
```

`build.sh` invokes `/system/developer/bin/clang` and lets the driver find its
SDK next to itself; no SDK path or target flag is passed. The System image is
immutable, so the executable is written to `${TMPDIR:-/tmp}/hello` and then run.
Override the executable path when needed:

```sh
OUTPUT=$HOME/hello /system/developer/samples/hello/build.sh
```

The script exits non-zero when the compiler is missing or the build fails; it
never runs a stale executable or reports a failed build as success.

## Signing test packages

A public development signing identity is staged at
`/system/developer/test-identity` (certificate, key and Root public key). It is
test material only and must never be trusted by a production image. Import it
with `msign identity import`; the directory's `readme.md` shows the commands.

## Not included

The guest image does not contain a Rust compiler, and `mpack` is currently only
built as a host tool. Creating MPKG files in the guest therefore needs those
tools added to the target build first.
