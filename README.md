# cosmo-gui-example

A cross-platform GUI program as **one APE binary**: the same file runs on
Linux, Windows, macOS and the BSDs.

- Window, input and present: [cosmo-rs](https://github.com/jlucaso1/cosmo-rs)
  — X11/Wayland wire protocols, Win32, AppKit. No SDL, no Qt, no host
  libraries on Linux.
- Rendering: [risco](https://github.com/jlucaso1/risco) CPU rasterizer
  drawing into an external framebuffer (`SurfaceMut`,
  `PixelFormat::Bgra8Premultiplied`), zero dependencies. Risco knows
  nothing about windows or OSes; cosmo knows nothing about drawing.
  This crate is the only place wiring them: risco writes BGRA
  premultiplied bytes into the same memory cosmo presents as
  `0xAARRGGBB` pixels, with no copy and no conversion.
- Scene: animated gradient, rotating triangle fan, bouncing squares,
  pointer orb, click particle bursts, seven-segment FPS counter.

Controls: mouse moves the orb, click bursts particles, Space pauses,
Esc or Q closes. Resize works.

## Run the APE

Download `cosmo-gui-example.com` from the
[releases](https://github.com/jlucaso1/cosmo-gui-example/releases), then:

```sh
sh cosmo-gui-example.com   # Linux / macOS / BSD
cosmo-gui-example.com      # Windows
```

## Build it yourself

```sh
cargo binstall --git https://github.com/jlucaso1/cosmo-rs cargo-cosmo
git clone https://github.com/jlucaso1/cosmo-gui-example
cd cosmo-gui-example
cargo cosmo build
sh target/cosmo/cosmo-gui-example.com
```

Native build (host OS only): `cargo run --release`.

`COSMO_GUI_SMOKE=<frames>` renders that many frames and exits; CI uses it
on Linux (Xvfb), Windows and macOS runners. CI also runs the same APE
under Xvfb and on Windows.
Set `COSMO_GUI_PACED=1` alongside `COSMO_GUI_SMOKE` to measure the same
240 FPS limit used by the interactive loop.

## License

MIT OR Apache-2.0.
