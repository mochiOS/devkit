# mochiOS developer kit

mochiOS applications are distributed as deterministic MPKG v1 archives. The
supported development path uses `mpack` for package construction and `msign`
for local identity management, signing, and verification. Kome remains an
unfinished language/tooling experiment and is not required by this workflow.

## Build your first application

- [Run a C program in mochiOS](samples/hello/readme.md) with the native SDK.
- [Build a GUI app on Linux](samples/counter/readme.md), preview it, then
  install the signed package in a development VM.

## Package an application on the host

Import a Developer Certificate and its matching Ed25519 private key once:

```sh
msign identity import local-dev \
  --certificate developer.cert \
  --key application.key \
  --default
```

Build an unsigned package from a canonical runtime manifest and payload tree,
then sign it using the automatically selected local identity:

```sh
mpack create \
  --manifest manifest.toml \
  --payload payload \
  --output dist/Example.mpkg
msign package sign-auto dist/Example.mpkg
```

Inside the mochiOS source tree the same flow is available through mmake:

```sh
mmake package-and-sign \
  PACKAGE_MANIFEST=/workspace/Example/manifest.toml \
  PACKAGE_PAYLOAD=/workspace/Example/payload \
  PACKAGE=/workspace/Example/dist/Example.mpkg
```

The build graph never contains a private-key path. `msign` selects an eligible
identity by Package ID scope, certificate validity, and requested Capability
allowance. Ambiguous selection fails rather than choosing unpredictably.

## Guides

- [Package signing](docs/package-signing.md)
- [Developer key management](docs/developer-key-management.md)
- [Certificate obtain](docs/certificate-obtain.md)
- [Package ID rules](docs/package-id.md)
- [MPKG v1](docs/mpkg-v1.md)
- [AppStore publishing](docs/appstore-publish.md)
- [Legacy package migration](docs/legacy-pkg-migration.md)

- [Tools, samples and application SDKs](docs/workflow.md)
- [Local identities, certificates and package signing](docs/identity.md)
