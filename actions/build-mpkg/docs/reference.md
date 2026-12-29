# Inputs, outputs and runner requirements

## Inputs and outputs

| Input | Meaning |
| --- | --- |
| `manifest` | Required, completed UTF-8 MPKG manifest, `format = 1`. |
| `payload` | Required, directory with the exact prebuilt payload. |
| `output` | New MPKG path, default `dist/package.mpkg`. |
| `mpack` | Optional trusted executable path; otherwise build the bundled mpack. |

The output directory must be fresh: an existing package or `SHA256SUMS` is never
overwritten. Use a separate output directory for each package. Symlink and
hard-linked payload files are rejected by mpack. Payload contents follow the ordinary MPKG layout: `bundle/` for application
files and `root/` for filesystem-root payloads. Manifest file bindings, resource
paths and capabilities are preserved exactly; this Action does not derive or
repair missing bindings. It performs packaging and container checks, not signer,
installation-policy or runtime validation.

Outputs are `package` (absolute MPKG path), `sha256` (whole-file SHA-256), and
`checksum-file` (absolute `SHA256SUMS` path). A checksum is not a code signature.
Artifact upload, signing, release approval and publication belong to the caller's
workflow. Official mochiOS apps use the same Action as third-party developers.

## Runner requirements

The initial supported runner is `ubuntu-24.04` (Python 3.12+, Bash). Either provide
`mpack`, or have Cargo/Rust and network access to fetch locked crates. The bundled
tool is built as a standalone host project from this Action's own source and
Cargo.lock; the OS/AppCore workspace is not required. Native mochiOS programs are
never executed on the host by this Action.

Local invocation, useful for debugging the same operation:

```sh
MPKG_MANIFEST=build/package/manifest.toml \
MPKG_PAYLOAD=build/package/payload \
MPKG_OUTPUT=dist/Example.mpkg \
MPKG_TOOL=/path/to/mpack \
python3 /path/to/devkit/actions/build-mpkg/package.py
```
