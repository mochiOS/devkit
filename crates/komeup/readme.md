# komeup

komeup manages developer toolchains. Kome compiler commands remain under
`komeup install`, `update`, `default`, `status`, and `doctor`. C/C++ SDKs have an
independent `komeup sdk` namespace and do not require an installed Kome compiler.

## Install komeup

From the DevKit root, use the workspace lockfile so Cargo selects the tested
host dependencies, including when building inside a mochiOS checkout.

```sh
cargo +stable install --locked --path crates/komeup
```

- [SDK commands and build system integration](docs/sdk.md)
