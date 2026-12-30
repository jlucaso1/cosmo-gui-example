# cosmo-gui-example

One scene runs on the CPU or GPU. The GPU build selects Vulkan on
Linux and Windows, and Metal on macOS. [cosmo-rs](https://github.com/jlucaso1/cosmo-rs)
owns the window, events and native surface. [Risco](https://github.com/jlucaso1/risco)
draws the scene. Both GPU paths skip depth storage for the flat scene.
CPU builds omit both GPU renderers.

For Darling, [build the universal executables](#darling-on-linux).
The regular fat APE includes Apple silicon, Linux and Windows.

Move the mouse to control the orb, click to emit particles, press Space
to pause, and press Esc or Q to quit. The interactive loop waits for events while paused or suspended.
The window requests 960 by 600. Metal uses the backing resolution on Retina displays. On Wayland the compositor controls placement and decorations.

## Nightly download

Every commit on `main` replaces the single
[nightly prerelease](https://github.com/jlucaso1/cosmo-gui-example/releases/tag/nightly).
Its zip contains the fat APE binaries `cosmo-gui-example-cpu` and
`cosmo-gui-example-gpu`, both without a file extension.

## Build both variants

Install the pinned Rust toolchain and cargo-cosmo. Run these commands
from the checkout. Each build writes the same output name, so save a copy
before changing features.

```sh
cargo install --git https://github.com/jlucaso1/cosmo-rs --rev bc0467bc9678f4d176eff166d788032302feb70e --locked cargo-cosmo
cargo cosmo build --fat
cp target/cosmo/cosmo-gui-example.com target/cosmo/cosmo-gui-example-cpu.com
cargo cosmo build --fat --features gpu
cp target/cosmo/cosmo-gui-example.com target/cosmo/cosmo-gui-example-gpu.com
```

Run either file with `sh ./path/to/file.com` on Linux or directly on
Windows. Native `cargo run --release` uses the CPU. On a Mac,
`cargo run --release --features gpu` uses Metal. The GPU build reports
initialization failures and never silently switches to the CPU renderer.

Linux uses the Wayland surface when WAYLAND_DISPLAY is set and XCB
otherwise. Wayland Vulkan requires libwayland-client with
wl_display_dispatch_timeout. Windows uses the Win32 surface.

## macOS on Apple silicon

Run either fat APE with `sh`. The first launch builds the embedded
loader with the Xcode command line tools. If an older cargo-cosmo generated
the ARM64 target, regenerate it with `cargo cosmo init`.

## Darling on Linux

Darling runs the Intel macOS build. The commands below embed that Mach-O
executable in the fat APE because Cosmopolitan cannot load AppKit on
Intel macOS. Linux, Windows and Apple silicon still use the APE.

Install the pinned cargo-cosmo above, Python 3, Clang, LLD and a recent
[Darling nightly](https://docs.darlinghq.org/build-instructions.html).
The build checks `/opt/darling/libexec/darling`, then `/usr/libexec/darling`.
Set `DARLING_ROOT` to override the SDK path.

```fish
./tools/build-darling.py
./tools/build-darling.py --gpu
set cpu ./target/cosmo/cosmo-gui-example-universal.com
set gpu ./target/cosmo/cosmo-gui-example-universal-gpu.com

./tools/run-darling.sh $cpu
./tools/run-darling.sh $gpu
```

Close each window before starting the next command. The launcher resolves
Linux symlinks before entering Darling. The same files work with `sh $cpu`,
`sh $gpu`, `wine $cpu` and `wine $gpu`.

On Wayland, Darling uses its native AppKit backend. The executable leaves
display selection to Darling. A CPU window requests 960 × 600 display
pixels and draws at the backing resolution reported by AppKit. At 150%
scaling this can mean a 640 × 400 point window with a 1280 × 800 bitmap.
The compositor samples the bitmap to the visible size. To require a test
without an X display, use `env -u DISPLAY ./tools/run-darling.sh $cpu`.

The 2026-12-29 nightly uses LLVM 21 and a Vulkan driver for Metal.
The June 2026 stable build lacks required Metal methods and interprets
bitmap channels differently. For a short test, run
`env COSMO_GUI_SMOKE=60 ./tools/run-darling.sh $gpu`. Expect
`GPU backend metal` and `closed after 60 frames`. The backend name alone
does not establish hardware acceleration. Darling can use a software
Vulkan driver or copy frames back through the CPU for presentation.

## Compare frame loops

```sh
env COSMO_GUI_SMOKE=1200 sh target/cosmo/cosmo-gui-example-cpu.com
env COSMO_GUI_SMOKE=1200 sh target/cosmo/cosmo-gui-example-gpu.com
env COSMO_GUI_SMOKE=1200 wine target/cosmo/cosmo-gui-example-cpu.com
env COSMO_GUI_SMOKE=1200 wine target/cosmo/cosmo-gui-example-gpu.com
```

Smoke runs advance the simulation by one fixed step per frame. They print
the average frame loop rate after window and renderer creation. The
compositor may display fewer frames. Set COSMO_GUI_PACED=1 to include the
interactive 240 FPS cap. Check the printed Vulkan device name. Mesa
llvmpipe is a software implementation.

CI checks the CPU APE on Linux, Windows and Apple silicon. It runs
Vulkan under Linux and Wine with lavapipe and Metal on Apple silicon.
Darling is tested separately.

## License

MIT OR Apache-2.0.
