# cosmo-gui-example

The same scene runs on a CPU framebuffer or a Vulkan swapchain. The
default x86-64 executable runs on Linux and Windows. Use `--fat` to
include ARM64 and the Apple silicon loader. For Darling on Linux,
[build the universal CPU executable](#darling-on-linux).

[cosmo-rs](https://github.com/jlucaso1/cosmo-rs) owns the window, events
and native surface. [Risco](https://github.com/jlucaso1/risco) draws the
geometry. On the CPU, Risco fills the gradient directly in the BGRA
framebuffer and blends the shapes over it. On Vulkan, the gradient and
shapes share one batch. The renderer omits depth storage for this flat scene and presents the
swapchain without reading pixels back to the CPU. On Wayland the CPU
renderer paints into the shared buffer after the compositor releases it.

Move the mouse to control the orb, click to emit particles, press Space
to pause, and press Esc or Q to quit. The interactive loop waits for events while paused or suspended.
The initial drawable is 960 by 600 pixels. On Wayland the compositor controls placement and decorations.

## Build both variants

Install the pinned Rust toolchain and cargo-cosmo. Run these commands
from the checkout. Each build writes the same output name, so save a copy
before changing features.

```sh
cargo install --git https://github.com/jlucaso1/cosmo-rs --rev 1815b181ca3bfbe7106946714bd87182c9d62201 --locked cargo-cosmo
cargo cosmo build --fat
cp target/cosmo/cosmo-gui-example.com target/cosmo/cosmo-gui-example-cpu.com
cargo cosmo build --features gpu
cp target/cosmo/cosmo-gui-example.com target/cosmo/cosmo-gui-example-gpu.com
```

Run either file with `sh ./path/to/file.com` on Linux or directly on
Windows. The native `cargo run --release` example uses the CPU. The
`gpu` feature targets `cargo cosmo build` and fails explicitly if Vulkan
initialization fails.

Linux uses the Wayland surface when WAYLAND_DISPLAY is set and XCB
otherwise. Wayland Vulkan requires libwayland-client with
wl_display_dispatch_timeout. Windows uses the Win32 surface.

## macOS on Apple silicon

Run the fat CPU build with `sh ./target/cosmo/cosmo-gui-example-cpu.com`.
The first launch builds the embedded loader with the Xcode command line
tools. If an older cargo-cosmo generated the ARM64 target, regenerate it
with `cargo cosmo init` after updating the tool.

## Darling on Linux

Darling reports Darwin x86-64. Cosmopolitan 4.0.2 cannot load AppKit
dynamically on that target. This optional build adds a compressed Intel
Mach-O copy of the same CPU example to the APE. The macOS shell entry
point extracts it into a private temporary directory and removes it on
exit. Linux, Windows and Apple silicon keep using the APE.

Use the pinned cargo-cosmo above, Python 3, Clang, LLD and Darling with
AppKit. Set `DARLING_ROOT` if its system root differs from
`/usr/libexec/darling`. Run from this checkout in a graphical session
with X11 or XWayland.

```fish
./tools/build-darling.py
set app ./target/cosmo/cosmo-gui-example-universal.com
sh $app
wine $app
./tools/run-darling.sh
```

Close each window before starting the next command. For a 60-frame test,
run `env COSMO_GUI_SMOKE=60 ./tools/run-darling.sh`. Check for
`running on MacOs` and `closed after 60 frames`. A zero exit status alone
does not prove the application started.

Darling sees the Linux filesystem under `/Volumes/SystemRoot`. An absolute
symlink such as an mbx-managed `target` can point outside Darling's root.
The launcher resolves the path on Linux first. To run the same file
manually, use these fish commands.

```fish
set app (realpath target/cosmo/cosmo-gui-example-universal.com)
darling shell /bin/sh "/Volumes/SystemRoot$app"
```

The embedded Darling build uses CPU rendering. For Vulkan on Linux or
Wine, use the separate GPU build above. Check the printed device name
to distinguish a physical GPU from the software driver.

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

CI runs the fat CPU APE on Linux, Windows and Apple silicon, and the Vulkan APE on Linux and
Wine with lavapipe. The native CPU example runs on Linux, Windows and macOS.

## License

MIT OR Apache-2.0.
