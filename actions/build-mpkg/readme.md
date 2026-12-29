# Build an MPKG in GitHub Actions

This public composite Action creates an **unsigned MPKG v1** from an existing
manifest and prebuilt payload. It accepts packages from any publisher: native
applications, command-line tools, libraries, and resources supported by MPKG.
It requires no mochiOS organization membership, GitHub token, signing identity,
AppStore account, or particular repository layout.

Compilation remains a previous workflow step, using the language and SDK chosen
by the developer. The Action does not invoke the mochiOS image build, generate
publisher identities, alter capabilities, sign packages, or publish releases.

```yaml
permissions:
  contents: read

jobs:
  package:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262
        with:
          persist-credentials: false
      # Build your software and prepare manifest.toml and payload/ here.
      - name: Create the unsigned package
        id: mpkg
        uses: mochiOS/devkit/actions/build-mpkg@staging
        with:
          manifest: build/package/manifest.toml
          payload: build/package/payload
          output: dist/Example.mpkg
      - uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: unsigned-mpkg
          path: |
            ${{ steps.mpkg.outputs.package }}
            ${{ steps.mpkg.outputs.checksum-file }}
          if-no-files-found: error
```

`staging` above is the development example. For production, pin the Action to a
reviewed full commit SHA. No stable Action version is published by this change.

- [Inputs, outputs and runner requirements](docs/reference.md)
