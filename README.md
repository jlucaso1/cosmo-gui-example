# cosmo-gui-example

This example draws the same animated scene through two renderers. Each
build produces one x86-64 portable executable. The default CPU build
uses no Vulkan code. The optional GPU build requires a working Vulkan
loader, driver and presentation surface.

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
cargo install --git https://github.com/jlucaso1/cosmo-rs cargo-cosmo
cargo cosmo build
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
wl_display_dispatch_timeout. Windows uses the Win32 surface. A Metal
surface path exists for macOS but has no verified APE run yet.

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

CI runs the CPU APE on Linux and Windows, and the Vulkan APE on Linux and
Wine with lavapipe. The native CPU example runs on Linux, Windows and macOS.

## License

MIT OR Apache-2.0.
