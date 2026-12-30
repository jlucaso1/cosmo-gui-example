//! Cross-platform GUI example: one APE binary for Linux, Windows, macOS
//! and the BSDs.
//!
//! The same scene feeds a CPU framebuffer, a Vulkan swapchain or a Metal layer.
//!
//! Controls: mouse moves the orb, click bursts particles, Space pauses,
//! Esc or Q closes. `COSMO_GUI_SMOKE=<frames>` renders that many frames
//! and exits (CI uses it on every runner and under Xvfb for the APE).

use std::time::Duration;

use risco::{Batch, DrawResult, Point, Rect};
#[cfg(any(test, not(feature = "gpu")))]
use risco::{PixelFormat, SurfaceMut};
#[cfg(all(feature = "gpu", any(cosmo, target_os = "macos")))]
mod gpu;
#[cfg(all(feature = "gpu", not(any(cosmo, target_os = "macos", test))))]
compile_error!("Use cargo cosmo build --features gpu outside macOS");

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

struct Wedge {
    start: (f32, f32),
    end: (f32, f32),
}

impl Wedge {
    fn new(i: usize) -> Self {
        let start = i as f32 * std::f32::consts::TAU / 20.0;
        // Keep both rounded endpoints. Computing the end as (i+1)*step
        // can move an edge across a pixel center.
        let end = start + std::f32::consts::TAU / 20.0;
        Self {
            start: start.sin_cos(),
            end: end.sin_cos(),
        }
    }
}

struct Scene {
    disc: [Wedge; 20],
    t: f32,
    pointer: Option<(f32, f32)>,
    particles: Vec<Particle>,
    paused: bool,
    seed: u32,
}

impl Scene {
    fn new() -> Self {
        Self {
            disc: std::array::from_fn(Wedge::new),
            t: 0.0,
            pointer: None,
            particles: Vec::new(),
            paused: false,
            seed: 0x9E37_79B9,
        }
    }

    fn burst(&mut self, x: f32, y: f32) {
        let mut rand = || {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            (self.seed >> 8) as f32 / 16_777_216.0
        };
        self.particles.extend((0..90).map(|_| {
            let angle = rand() * std::f32::consts::TAU;
            let speed = 40.0 + rand() * 260.0;
            let life = 0.6 + rand() * 0.9;
            Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 60.0,
                life,
            }
        }));
    }

    fn step(&mut self, dt: f32) {
        if self.paused {
            return;
        }
        self.t += dt;
        for p in &mut self.particles {
            p.life -= dt;
            p.vy += 420.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn sky(&self, height: u32) -> impl Iterator<Item = (i32, u32, [u8; 3])> {
        let h = height as f32;
        // Vertical gradient sky, animated hue drift.
        let bands = 48;
        let drift = (self.t * 0.15).sin() * 18.0;
        // The next band used to overpaint the bottom of this one. Reuse
        // its rounded boundary to cover each scanline exactly once.
        let mut end = 0;
        (0..bands).filter_map(move |i| {
            let start = end;
            end = ((i + 1) as f32 / bands as f32 * h) as u32;
            if start == end {
                return None;
            }
            let f = i as f32 / bands as f32;
            let r = (16.0 + f * 30.0 + drift).clamp(0.0, 255.0) as u8;
            let g = (24.0 + f * 70.0) as u8;
            let b = (64.0 + (1.0 - f) * 90.0) as u8;
            Some((start as i32, end - start, [r, g, b]))
        })
    }

    #[cfg(any(test, not(feature = "gpu")))]
    fn paint(&self, mut frame: cosmo::window::Framebuffer<'_>, batch: &Batch) {
        let (width, height, stride) = (frame.width, frame.height, frame.stride);
        let mut target = SurfaceMut::new_with_format(
            frame.as_bytes_mut(),
            width,
            height,
            stride as usize * 4,
            PixelFormat::Bgra8Premultiplied,
        )
        .expect("external framebuffer");
        #[cfg(not(feature = "gpu"))]
        for (y, rows, rgb) in self.sky(height) {
            target.fill_rgb_rect(0, y, width, rows, rgb);
        }
        target.draw_batch(batch);
    }

    fn render(&self, batch: &mut Batch, width: u32, height: u32, fps: u32) -> DrawResult {
        batch.clear();
        let (w, h) = (width as f32, height as f32);
        #[cfg(feature = "gpu")]
        for (y, rows, [r, g, b]) in self.sky(height) {
            batch.rect(0., y as f32, w, rows as f32, [r, g, b, 255])?;
        }

        {
            let mut canvas = batch.canvas();
            // Rotating triangle fan around the center.
            let (cx, cy) = (w / 2.0, h / 2.0);
            let radius = (w.min(h) * 0.32) * (1.0 + 0.08 * (self.t * 2.0).sin());
            for i in 0..24 {
                let a0 = self.t * 0.7 + i as f32 * std::f32::consts::TAU / 24.0;
                let a1 = a0 + std::f32::consts::TAU / 24.0;
                let c = hsv(i as f32 / 24.0 + self.t * 0.05);
                canvas.triangle(
                    [
                        Point { x: cx, y: cy },
                        Point {
                            x: cx + a0.cos() * radius,
                            y: cy + a0.sin() * radius,
                        },
                        Point {
                            x: cx + a1.cos() * radius,
                            y: cy + a1.sin() * radius,
                        },
                    ],
                    [c[0], c[1], c[2], 200],
                )?;
            }
            // Bouncing squares.
            for i in 0..6 {
                let phase = self.t * (0.9 + i as f32 * 0.23) + i as f32 * 1.7;
                let x = cx + phase.cos() * w * 0.38;
                let y = cy + (phase * 1.31).sin() * h * 0.34;
                let s = 14.0 + i as f32 * 4.0;
                let c = hsv(i as f32 / 6.0);
                canvas.rect(
                    Rect::new(x - s, y - s, s * 2.0, s * 2.0),
                    [c[0], c[1], c[2], 220],
                )?;
            }
        }

        // Pointer orb with a soft ring.
        let (px, py) = self.pointer.unwrap_or((w * 0.5, h * 0.5));
        let pulse = (self.t * 4.0).sin() * 2.0;
        for ring in (0..5).rev() {
            let r = 10.0 + ring as f32 * 7.0 + pulse;
            let alpha = 40 + (4 - ring) * 45;
            disc(&self.disc, batch, px, py, r, [255, 230, 150, alpha as u8])?;
        }
        // Particles.
        for p in &self.particles {
            let a = (p.life.clamp(0.0, 1.0) * 255.0) as u8;
            batch.rect(
                p.x.trunc() - 2.,
                p.y.trunc() - 2.,
                4.,
                4.,
                [255, a, 80, 255],
            )?;
        }
        // FPS counter, top-left, seven-segment digits.
        draw_number(batch, fps, 16, 16, [240, 248, 255])?;
        if self.paused {
            draw_number(batch, 0, 16, 56, [255, 120, 120])?;
        }
        Ok(())
    }
}

fn disc(
    wedges: &[Wedge],
    batch: &mut Batch,
    cx: f32,
    cy: f32,
    r: f32,
    rgba: [u8; 4],
) -> DrawResult {
    let mut canvas = batch.canvas();
    let point = |(sin, cos): (f32, f32)| Point {
        x: cx + cos * r,
        y: cy + sin * r,
    };
    for wedge in wedges {
        canvas.triangle(
            [Point { x: cx, y: cy }, point(wedge.start), point(wedge.end)],
            rgba,
        )?;
    }
    Ok(())
}

/// Seven-segment digit rendering: text without a font dependency.
fn draw_number(batch: &mut Batch, mut n: u32, x: i32, y: i32, rgb: [u8; 3]) -> DrawResult {
    // Bits follow the six outer segments clockwise from the top, then the middle.
    const SEGMENTS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    const RECTS: [(u8, u8, u8, u8); 7] = [
        (2, 0, 16, 4),
        (18, 2, 4, 14),
        (18, 20, 4, 14),
        (2, 34, 16, 4),
        (0, 20, 4, 14),
        (0, 2, 4, 14),
        (2, 17, 16, 4),
    ];
    let mut digits = [0u8; 10];
    let mut first = digits.len();
    loop {
        first -= 1;
        digits[first] = SEGMENTS[(n % 10) as usize];
        n /= 10;
        if n == 0 {
            break;
        }
    }
    for (i, mut mask) in digits[first..].iter().copied().enumerate() {
        let dx = x + i as i32 * 26;
        while mask != 0 {
            let (rx, ry, rw, rh) = RECTS[mask.trailing_zeros() as usize];
            mask &= mask - 1;
            batch.rect(
                (dx + i32::from(rx)) as f32,
                (y + i32::from(ry)) as f32,
                f32::from(rw),
                f32::from(rh),
                [rgb[0], rgb[1], rgb[2], 255],
            )?;
        }
    }
    Ok(())
}

fn hsv(h: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 240);

fn next_deadline(previous: Duration, now: Duration) -> Duration {
    let next = previous + FRAME_TIME;
    if now.saturating_sub(next) >= FRAME_TIME {
        now
    } else {
        next
    }
}

#[cfg(any(not(feature = "gpu"), cosmo, target_os = "macos"))]
fn main() {
    let os = cosmo::os::Os::current();
    println!("cosmo-gui-example running on {os:?}");
    let smoke_frames: Option<u64> = std::env::var("COSMO_GUI_SMOKE")
        .ok()
        .and_then(|v| v.parse().ok());

    let options = cosmo::window::WindowOptions {
        title: "cosmo-gui-example",
        width: 960,
        height: 600,
    };
    #[cfg(not(feature = "gpu"))]
    run_frames(
        &mut *cosmo::window::open(options).expect("open window"),
        smoke_frames,
    );
    #[cfg(feature = "gpu")]
    gpu::run(options, smoke_frames);
}

#[cfg(any(not(feature = "gpu"), cosmo, target_os = "macos"))]
fn run_frames(
    #[cfg(not(feature = "gpu"))] window: &mut dyn cosmo::window::Window,
    #[cfg(feature = "gpu")] window: &mut dyn cosmo::window::gpu::Events,
    smoke_frames: Option<u64>,
    #[cfg(feature = "gpu")] present: &mut gpu::Present<'_>,
) {
    use cosmo::window::{Event, FrameClock};

    const KEY_ESC: u32 = 1;
    const KEY_Q: u32 = 16;
    const KEY_SPACE: u32 = 57;

    let (mut w, mut h) = window.size();
    #[cfg(not(feature = "gpu"))]
    let mut scratch = Vec::new();
    let mut batch = Batch::default();
    let mut scene = Scene::new();

    let mut frames: u64 = 0;
    let mut fps = 0u32;
    let mut fps_frames = 0u32;
    let paced = smoke_frames.is_none() || std::env::var_os("COSMO_GUI_PACED").is_some();
    let clock = FrameClock::start();
    let mut fps_since = Duration::ZERO;
    let mut last = Duration::ZERO;
    let mut deadline = Duration::ZERO;
    let mut running = true;
    let mut waiting = false;

    while running {
        if waiting {
            window.wait().expect("wait for window events");
            last = clock.elapsed();
            deadline = last;
            fps_since = last;
            fps_frames = 0;
        }
        let now = clock.elapsed();
        let dt = now.saturating_sub(last).as_secs_f32().min(0.05);
        last = now;

        let mut resized = None;
        window
            .poll(&mut |event| match event {
                Event::Close => running = false,
                Event::Resize { width, height } => resized = Some((width, height)),
                Event::PointerMotion { x, y } => scene.pointer = Some((x as f32, y as f32)),
                Event::PointerButton {
                    pressed: true,
                    x,
                    y,
                    ..
                } => scene.burst(x as f32, y as f32),
                Event::Key {
                    code,
                    pressed: true,
                } => match code {
                    KEY_ESC | KEY_Q => running = false,
                    KEY_SPACE => scene.paused = !scene.paused,
                    _ => {}
                },
                _ => {}
            })
            .expect("poll events");
        if !running {
            break;
        }
        if let Some((nw, nh)) = resized.filter(|&(nw, nh)| nw > 0 && nh > 0 && (nw, nh) != (w, h)) {
            w = nw;
            h = nh;
        }

        let suspended = window.suspended();
        waiting = smoke_frames.is_none() && (scene.paused || suspended);
        if waiting && suspended {
            continue;
        }
        // A fixed simulation step gives both smoke variants the same poses.
        scene.step(if smoke_frames.is_some() {
            1.0 / 60.0
        } else {
            dt
        });
        scene.render(&mut batch, w, h, fps).expect("build frame");
        #[cfg(feature = "gpu")]
        match present(
            [w as i32, h as i32],
            window.scale_factor(),
            &risco::Composition::flat(&batch, [0, 0, 0, 255]),
        ) {
            Ok(()) => {}
            Err(risco::Error::DrawableUnavailable) if smoke_frames.is_none() => {
                waiting = false;
                std::thread::sleep(FRAME_TIME);
                continue;
            }
            Err(error) => panic!("present frame: {error:?}"),
        }
        #[cfg(not(feature = "gpu"))]
        window
            .draw(&mut scratch, &mut |frame| scene.paint(frame, &batch))
            .expect("present frame");

        frames += 1;
        fps_frames += 1;
        let finished = clock.elapsed();
        let interval = finished.saturating_sub(fps_since);
        if interval >= Duration::from_millis(500) {
            fps = (fps_frames as f64 / interval.as_secs_f64()).round() as u32;
            fps_frames = 0;
            fps_since = finished;
        }
        if smoke_frames.is_some_and(|limit| frames >= limit) {
            let tenths = (frames as f64 * 10.0 / finished.as_secs_f64()).round() as u64;
            println!(
                "smoke ok: {frames} frames at {w}x{h}, average fps {}.{}",
                tenths / 10,
                tenths % 10
            );
            break;
        }
        if paced && !waiting {
            deadline = next_deadline(deadline, finished);
            if let Some(delay) = deadline.checked_sub(finished) {
                std::thread::sleep(delay);
            }
        }
    }
    println!("closed after {frames} frames");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadlines_absorb_oversleep_and_reset_after_stalls() {
        let delay = Duration::from_micros(400);
        let next = next_deadline(FRAME_TIME, FRAME_TIME + delay);
        assert_eq!(next, 2 * FRAME_TIME);
        assert_eq!(next_deadline(next, 10 * FRAME_TIME), 10 * FRAME_TIME);
    }

    #[test]
    fn sky_covers_every_row_once() {
        let scene = Scene::new();
        for height in [0, 1, 17, 48, 49, 600, 1080, 2160] {
            let mut end = 0;
            for (y, rows, _) in scene.sky(height) {
                assert_eq!(y as u32, end);
                end += rows;
            }
            assert_eq!(end, height);
        }
    }

    #[test]
    fn scene_renders_nonempty_frame() {
        let mut scene = Scene::new();
        scene.burst(100.0, 100.0);
        scene.step(1.0 / 60.0);
        let mut batch = Batch::default();
        scene.render(&mut batch, 320, 200, 60).unwrap();
        let mut pixels = vec![0; 321 * 200];
        scene.paint(
            cosmo::window::Framebuffer {
                pixels: &mut pixels,
                width: 320,
                height: 200,
                stride: 321,
            },
            &batch,
        );
        assert_eq!(pixels[319], 0xff10189a, "sky must stay blue in ARGB");
        assert!(pixels.as_chunks::<321>().0.iter().all(|row| row[320] == 0));
        let row = &pixels[100 * 321..];
        assert_ne!(row[160], row[0], "missing color wheel");
        let lit = pixels.iter().filter(|&&p| p >> 24 != 0).count();
        assert!(lit > 320 * 200 / 2, "only {lit} lit pixels");
    }

    #[test]
    fn counter_keeps_zero_and_draws_ten_digits_in_order() {
        let mut batch = Batch::default();
        draw_number(&mut batch, 0, 0, 0, [255; 3]).unwrap();
        assert_eq!(batch.vertices().len(), 6 * 6);

        batch.clear();
        draw_number(&mut batch, 1_234_567_890, 0, 0, [255; 3]).unwrap();
        let mut segments = [0; 10];
        for rect in batch.vertices().as_chunks::<6>().0 {
            segments[rect[0].position[0] as usize / 26] += 1;
        }
        assert_eq!(segments, [2, 5, 5, 4, 5, 6, 3, 7, 6, 6]);
    }

    #[test]
    fn scene_reports_vertex_limit_errors() {
        let mut batch = Batch::default();
        batch.set_vertex_limit(Some(0)).unwrap();
        assert_eq!(
            Scene::new().render(&mut batch, 320, 200, 60),
            Err(risco::Error::CapacityOverflow)
        );
    }

    #[test]
    fn burst_particles_die_out() {
        let mut scene = Scene::new();
        scene.burst(0.0, 0.0);
        assert_eq!(scene.particles.len(), 90);
        for _ in 0..240 {
            scene.step(1.0 / 60.0);
        }
        assert!(scene.particles.is_empty());
    }
}
