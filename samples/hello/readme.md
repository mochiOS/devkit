# hello sample

A minimal C application for the native SDK. It prints a greeting and echoes an
optional first argument.

## Requirements

Check for `/libraries/mochios-sdk/bin/clang` in Terminal. If it exists,
skip to the next section. The SDK is installed separately from the System
image as `org.mochios.development-tools`.

If you started a fresh development VM with that signed MPKG supplied via
`MDEV_PACKAGE`, run the following in the guest as a local administrator:

```sh
sudo /system/bin/mpk install /tmp/install.mpkg
```

Confirm the command first. In the separate installation prompt, check the
package ID and publisher, then enter your administrator account name and
password. Wait for `Installation complete.` before continuing. For image
sizing, signing and transfer, see `docs/services/posix-native-development-tools.md`
in the mochiOS source tree.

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

Only after compilation succeeds, run `./hello Kinako`. Expected output
is `hello from mochiOS, Kinako`. If Clang is missing, check
`ls /libraries/mochios-sdk/bin` and make sure the SDK package is installed.
The system `gcc` command requires a connected mBoot compiler.

For your own program, save a UTF-8 text file as `hello.c` in Edit. In
the folder containing that file, run `clang -o hello hello.c`. If Clang
reports a line number, fix that line in Edit, save, and compile again
before running the program. A failed compilation can leave an older executable
in place.

The optional `build.sh` helper requires Bash and Unix utilities. The
default msh session does not interpret Bash scripts.

## Signing test packages

The signed MPKG includes the public developer certificate in
`signatures/developer.cert`. The SDK does not install private signing keys,
tokens or a test identity. Use the public development issuer only on
disposable development images.

## Not included

Use the host SDK for Rust applications and for creating MPKG files with
`mpack`. The guest SDK ships neither a Rust compiler nor `mpack`.
