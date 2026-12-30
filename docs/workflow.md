# Tools, samples and application SDKs

## Tools

- `mpack create`: deterministic unsigned MPKG v1 construction
- `msign identity`: local signing identity import and inspection
- `msign package sign-auto`: automatic local identity selection and signing
- `msign package verify`: low-level package verification
- `development-pki`: reproducible development trust fixtures

## Samples

- [samples/counter](../samples/counter/readme.md): build an interactive Rust GUI
  with AppCore and ViewKit using the standard Linux preview.

- [samples/hello](../samples/hello): minimal C application for the native SDK.
  `build.sh` compiles it with `clang` from the installed developer-tools package
  (`/libraries/mochios-sdk/bin`) and runs the result.

## Application SDK

`AppCore` (`mochios-appcore`) is the supported Rust entry point for GUI
applications. It re-exports ViewKit and provides capability-checked clipboard,
document-opening, and default-application APIs. Its fixed-width C ABI and
umbrella header are intended for Clang applications and future Kome bindings.
See [the AppCore guide](../crates/appcore/readme.md).

`mpack pack` and the Kome commands are not part of the supported application
development path while Kome is unfinished.
