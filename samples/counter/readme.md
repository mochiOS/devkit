# Your first AppCore window

Start in a populated mochiOS source tree on a Linux desktop. Use the same
environment as `mmake ui` (mmake on PATH, Rust, host development libraries,
and a graphical session). This example uses the workspace versions of
AppCore and ViewKit. No package signing identity is required for a preview.

## Run the example

From the **mochiOS root**, make a working copy once. The preview launcher
discovers apps under `applications/`. The command refuses an existing
directory, including a symbolic link.

```sh
mkdir applications/counter && cp -R tools/devkit/samples/counter/. applications/counter/
```

If the folder already exists, check its contents before proceeding. To
keep a different project there, use a fresh directory name in both the
copy command and the APP setting. Keep the Cargo binary name unique
among preview applications.

```sh
APP=counter mmake preview-app
```

Click **Add one** twice. The text changes from **Count: 0** to **Count: 2**.
Closing the window ends the preview. Starting it again resets the count.

## Change the behavior

Edit [src/main.rs](src/main.rs) in your working copy. Change
`saturating_add(1)` to `saturating_add(2)` and the label to `Add two`.
Save and run the preview command again. Two clicks should now show **Count: 4**.
Restore `saturating_add(1)` and `Add one` before building the native package.

- `App::new` creates the state once. Creating it in `body` would reset it
  when ViewKit rebuilds the view.
- `WindowOptions::compact` uses the current theme's compact window size.
- `VStack` arranges the label and button. The closure holds a clone of the
  state handle, so the next render reads the updated value.
- `manifest.toml` identifies the application. Changing APP selects a source
  directory and does not change the package ID.

This exercise runs on Linux. It does not install the app, add it to the OS
image, or test guest permissions. Use your own package ID before distribution.
See [the SDK workflow](../../docs/workflow.md) for the next steps.
From a copied project, find the workflow and signing instructions under
`tools/devkit/docs/workflow.md` and `tools/devkit/docs/identity.md` in the OS tree.

## Build a native MPKG

Use the original example from a checkout with `mmake bootstrap` and
`mmake image` completed. Keep the sample in its own working copy as above.
Run the following commands in the mochiOS root. The SDK descriptor stays
on the build machine. Do not commit or distribute it.

```sh
app=applications/counter
sdk="$PWD"/out/cache/mdp/developer-context.json
mdp lock --project "$app" --context "$sdk"
mdp build --project "$app" --context "$sdk"
```

The first command records the SDK identity in the project's `mdp.lock`.
Review that file before adopting a new SDK. On subsequent builds, repeat
only the build command. If MDP reports a changed SDK input, inspect the
reported file or repository and rebuild the workspace before locking again.

The MDP recipe compiles the Rust binary for x86-64 mochiOS and records its
size and digest in the staged manifest. The unsigned installer is
`applications/counter/out/mdp/application/application.mpkg`. The archive at
`applications/counter/out/mdp/app-counter.tar.mdp` is a build artifact intended for MDP consumers.

## Sign a development build

Choose one of the following two options. Keep the same terminal open
through the VM launch. Use a new output name for each signing attempt
and stop if any command fails.

```sh
app=applications/counter
signed="$app/out/counter-$(date +%s).mpkg"
```

### With an existing signing identity

Use an [identity](../../docs/identity.md) authorized for the package ID and
the capabilities declared in the manifest. A signing key belongs in the
local identity store, never in the application folder. For a real app,
replace the example ID and vendor before building.

```sh
out/build/os/host-tools/release/msign package sign-auto "$app/out/mdp/application/application.mpkg" --output "$signed"
```

Signing does not grant installation permission. The guest verifies the package
and asks an administrator for consent.

### Local exercise without a developer account

Use this option only with a disposable development image built with the
repository's public test issuer. Anyone with the source tree can sign as
this issuer. Never trust it in production or distribute the resulting MPKG.
The temporary identity below is restricted to the unmodified Counter ID and
its three capabilities. The subshell keeps your normal signing store intact.

Run from the mochiOS root on Linux after the native build.

```sh
(
  set -eu
  umask 077
  sign=out/build/os/host-tools/release/msign
  fixture=tools/devkit/fixtures/development
  d=$(mktemp -d /dev/shm/counter-sign.XXXXXX)
  trap 'find "$d" -depth -delete' EXIT
  export MOCHIOS_SIGNING_HOME="$d/identity"
  now=$(date +%s)
  "$sign" key generate --private-key "$d/application.key" \
    --public-key "$d/application.pub"
  "$sign" certificate issue --issuer-key "$fixture/issuer.key" \
    --subject-public-key "$d/application.pub" \
    --developer-id 019f9e5ac6687902b0e72fe53abfbef1 --serial "$now" \
    --not-before "$((now-3600))" --not-after "$((now+86400))" \
    --scope exact:org.example.counter --capability ipc.client \
    --capability ipc.server --capability window.create \
    --output "$d/developer.cert"
  "$sign" identity import demo --certificate "$d/developer.cert" \
    --key "$d/application.key" --default
  "$sign" package sign-auto "$app/out/mdp/application/application.mpkg" \
    --output "$signed"
  "$sign" package verify "$signed" \
    --root-public-key "$fixture/issuer.pub" --unix-time "$now"
)
```

Check for `verified_package_id: org.example.counter`. The exercise
certificate expires 24 hours after issuance. For a new test after expiry,
choose a fresh output name and repeat the local signing block. This host check
does not update guest trust or revocation data. If the development image
is stale, rebuild it with `mmake image` before testing.

## Run in mochiOS

Use a development image that trusts your development issuer. From the
mochiOS root on Linux, start the built image with the signed package:

```sh
MDEV_PACKAGE="${signed:?Sign the package first}" mmake run-existing
```

The launcher copies the file to a fresh guest disk as `/tmp/install.mpkg`.
This requires sfdisk, dd and debugfs on the host. A persistent VM cannot
be used for this step. The next fresh boot resets the guest disk.

If the setup assistant appears, create a local administrator account.
In the guest, sign in as an administrator. Open Terminal and run:

```sh
sudo /system/bin/mpk install /tmp/install.mpkg
```

Authenticate the command, then check the separate installation prompt for
`org.example.counter` version `0.1.0` before approving. Wait for
`Installation complete.` before searching for the app. The GUI uses
`ipc.client` and `ipc.server` for communication and `window.create` for
its window. An installed launcher entry alone does not prove the app runs.

Press Alt+Space, search for Counter and press Enter. With the original
example, click **Add one** twice, then focus the button with Tab and press
Space. Check that the label reads **Count: 3**. Keep the button's
`ButtonInteractionState` in the app so rebuilding the label does not
replace the interaction state.
