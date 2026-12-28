# hello sample

A minimal C application for the native SDK. It prints a greeting and echoes an
optional first argument.

## Requirements

Install the `org.mochios.development-tools` MPKG with `pkg install` (see
`docs/services/posix-native-development-tools.md`). The package places the SDK
and the clang driver under `/libraries/mochios-sdk`; they are not part of the
System image.

## Build and run in Terminal (msh)

Use a writable folder that does not already contain a file called
`hello`. Set the search path in the current shell so Clang can also find
the SDK linker. Run these commands one at a time.

```sh
export SDK=/libraries/mochios-sdk
export PATH="$SDK/bin:$PATH"
clang --version
clang -O2 -o hello "$SDK/samples/hello/hello.c"
```

Only after compilation succeeds, run `./hello mochiOS`. Expected output
is `hello from mochiOS, mochiOS`. If Clang is missing, check
`ls /libraries/mochios-sdk/bin` and make sure the SDK package is installed.
The system `gcc` command requires a connected mBoot compiler.

For your own program, save a UTF-8 text file as `hello.c` in Edit. In
the folder containing that file, run `clang -o hello hello.c`. If Clang
reports a line number, fix that line in Edit, save, and compile again
before running the program.

The optional `build.sh` helper requires Bash and Unix utilities. The
default msh session does not interpret Bash scripts.

## Signing test packages

The development-tools package contains no certificate, key or token. The
public development signing identity in `tools/devkit/fixtures/development` is
test material only and is injected by the test harness, never shipped in the
package. Never trust it in a production image.

## Not included

The guest image does not contain a Rust compiler, and `mpack` is currently only
built as a host tool. Creating MPKG files in the guest therefore needs those
tools added to the target build first.
