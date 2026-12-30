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
