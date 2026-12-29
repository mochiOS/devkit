# Local identities, certificates and package signing

## Local identity storage

The default store is `$XDG_CONFIG_HOME/mochios/signing`, or
`$HOME/.config/mochios/signing` when `XDG_CONFIG_HOME` is unset.
`MOCHIOS_SIGNING_HOME` may select an isolated store. Store directories are mode
`0700`; private keys and the default selector are mode `0600`.

Identity selector names are workstation-local labels. They do not replace the
certificate developer identity or require central Package ID registration.

## Package and security model

MPKG v1 contains a fixed 32-byte header and a deterministic uncompressed ustar
stream. The signed canonical manifest commits to every payload size and SHA-256
digest. Package signatures use Ed25519 and carry a Developer Certificate.

Signing establishes identity and integrity only. Capability authorization is
computed independently at install, spawn, and exec from requested Capability,
certificate allowance, system policy, user grant, and caller/delegation
ceiling. The kernel remains the final enforcement boundary.

Install provenance is assigned by a trusted verifier:

- BuiltIn records are generated while constructing the boot image.
- VerifiedPackage records come from an ordinary trusted signing issuer.
- Development records require a trusted issuer with the
  `development-package-signing` usage.

A package manifest or signer cannot self-assert trusted provenance.

## Certificate operations

Generate a standalone application key when provisioning a new identity:

```sh
msign key generate \
  --private-key application.key \
  --public-key application.pub
```

Obtain a certificate without uploading the private key, MPKG payload, source,
or build output:

```sh
msign certificate obtain \
  --developer 019f9e5ac6687902b0e72fe53abfbef1 \
  --public-key application.pub \
  --package dist/Example.mpkg \
  --output developer.cert
```

`msign certificate issue` is reserved for operators and reproducible fixtures.

## Security rules

- Private keys stay local and are never placed in MPKG files.
- Certificate scope and Capability allowance are checked before signing and
  again during installation.
- Runtime trust uses current signed trust and revocation snapshots and fails
  closed when they are unavailable or expired.
- Development fixture keys are public test material and are never production
  identities or production trust roots.
