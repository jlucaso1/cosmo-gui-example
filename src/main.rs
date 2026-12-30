//! Cross-platform GUI example: one APE binary for Linux, Windows, macOS
//! and the BSDs.
//!
//! The same scene feeds a CPU framebuffer or a Vulkan swapchain.
//!
//! Controls: mouse moves the orb, click bursts particles, Space pauses,
//! Esc or Q closes. `COSMO_GUI_SMOKE=<frames>` renders that many frames
//! and exits (CI uses it on every runner and under Xvfb for the APE).

use std::time::Duration;

use cosmo::window::{Event, FrameClock, WindowOptions};
use risco::{Batch, Point, Rect};
#[cfg(any(test, not(feature = "gpu")))]
use risco::{PixelFormat, SurfaceMut};
#[cfg(all(feature = "gpu", not(cosmo)))]
compile_error!("The portable Vulkan backend requires cargo cosmo build --features gpu");

const KEY_ESC: u32 = 1;
const KEY_Q: u32 = 16;
const KEY_SPACE: u32 = 57;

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
    pointer: (f32, f32),
    particles: Vec<Particle>,
    paused: bool,
    seed: u32,
}

impl Scene {
    fn new() -> Self {
        Self {
            disc: std::array::from_fn(Wedge::new),
            t: 0.0,
            pointer: (480.0, 300.0),
            particles: Vec::new(),
            paused: false,
            seed: 0x9E37_79B9,
        }
    }

    fn rand(&mut self) -> f32 {
        // xorshift32: deterministic, no dependency for a demo burst.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    fn burst(&mut self, x: f32, y: f32) {
        for _ in 0..90 {
            let angle = self.rand() * std::f32::consts::TAU;
            let speed = 40.0 + self.rand() * 260.0;
            let life = 0.6 + self.rand() * 0.9;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 60.0,
                life,
            });
        }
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

    fn sky(&self, height: u32, mut band: impl FnMut(i32, u32, [u8; 3])) {
        let h = height as f32;
        // Vertical gradient sky, animated hue drift.
        let bands = 48;
        let drift = (self.t * 0.15).sin() * 18.0;
        for i in 0..bands {
            let f = i as f32 / bands as f32;
            let r = (16.0 + f * 30.0 + drift).clamp(0.0, 255.0) as u8;
            let g = (24.0 + f * 70.0) as u8;
            let b = (64.0 + (1.0 - f) * 90.0) as u8;
            band(
                (f * h) as i32,
                (h / bands as f32).ceil() as u32 + 1,
                [r, g, b],
            );
        }
    }

    fn render(&self, batch: &mut Batch, width: u32, height: u32, fps: u32) {
        batch.clear();
        let (w, h) = (width as f32, height as f32);
        #[cfg(feature = "gpu")]
        self.sky(height, |y, rows, [r, g, b]| {
            batch
                .rect(0., y as f32, w, rows as f32, [r, g, b, 255])
                .expect("sky");
        });

        {
            let mut canvas = batch.canvas();
            // Rotating triangle fan around the center.
            let (cx, cy) = (w / 2.0, h / 2.0);
            let radius = (w.min(h) * 0.32) * (1.0 + 0.08 * (self.t * 2.0).sin());
            for i in 0..24 {
                let a0 = self.t * 0.7 + i as f32 * std::f32::consts::TAU / 24.0;
                let a1 = a0 + std::f32::consts::TAU / 24.0;
                let c = hsv(i as f32 / 24.0 + self.t * 0.05);
                let _ = canvas.triangle(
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
                );
            }
            // Bouncing squares.
            for i in 0..6 {
                let phase = self.t * (0.9 + i as f32 * 0.23) + i as f32 * 1.7;
                let x = cx + phase.cos() * w * 0.38;
                let y = cy + (phase * 1.31).sin() * h * 0.34;
                let s = 14.0 + i as f32 * 4.0;
                let c = hsv(i as f32 / 6.0);
                let _ = canvas.rect(
                    Rect::new(x - s, y - s, s * 2.0, s * 2.0),
                    [c[0], c[1], c[2], 220],
                );
            }
        }

        // Pointer orb with a soft ring.
        let (px, py) = self.pointer;
        let pulse = (self.t * 4.0).sin() * 2.0;
        for ring in (0..5).rev() {
            let r = 10.0 + ring as f32 * 7.0 + pulse;
            let alpha = 40 + (4 - ring) * 45;
            disc(&self.disc, batch, px, py, r, [255, 230, 150, alpha as u8]);
        }
        // Particles.
        for p in &self.particles {
            let a = (p.life.clamp(0.0, 1.0) * 255.0) as u8;
            batch
                .rect(
                    p.x.trunc() - 2.,
                    p.y.trunc() - 2.,
                    4.,
                    4.,
                    [255, a, 80, 255],
                )
                .expect("particle");
        }
        // FPS counter, top-left, seven-segment digits.
        draw_number(batch, fps, 16, 16, [240, 248, 255]);
        if self.paused {
            draw_number(batch, 0, 16, 56, [255, 120, 120]);
        }
    }
}

fn disc(wedges: &[Wedge], batch: &mut Batch, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
    let mut canvas = batch.canvas();
    let point = |(sin, cos): (f32, f32)| Point {
        x: cx + cos * r,
        y: cy + sin * r,
    };
    for wedge in wedges {
        let _ = canvas.triangle(
            [Point { x: cx, y: cy }, point(wedge.start), point(wedge.end)],
            rgba,
        );
    }
}

/// Seven-segment digit rendering: text without a font dependency.
fn draw_number(batch: &mut Batch, mut n: u32, x: i32, y: i32, rgb: [u8; 3]) {
    const SEGMENTS: [[bool; 7]; 10] = [
        [true, true, true, true, true, true, false],
        [false, true, true, false, false, false, false],
        [true, true, false, true, true, false, true],
        [true, true, true, true, false, false, true],
        [false, true, true, false, false, true, true],
        [true, false, true, true, false, true, true],
        [true, false, true, true, true, true, true],
        [true, true, true, false, false, false, false],
        [true; 7],
        [true, true, true, true, false, true, true],
    ];
    let mut digits = [0usize; 10];
    let mut first = digits.len();
    loop {
        first -= 1;
        digits[first] = (n % 10) as usize;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    for (i, d) in digits[first..].iter().enumerate() {
        let dx = x + i as i32 * 26;
        let s = SEGMENTS[*d];
        let rects = [
            (2, 0, 16, 4),
            (18, 2, 4, 14),
            (18, 20, 4, 14),
            (2, 34, 16, 4),
            (0, 20, 4, 14),
            (0, 2, 4, 14),
            (2, 17, 16, 4),
        ];
        for (on, (rx, ry, rw, rh)) in s.iter().zip(rects) {
            if *on {
                batch
                    .rect(
                        (dx + rx) as f32,
                        (y + ry) as f32,
                        rw as f32,
                        rh as f32,
                        [rgb[0], rgb[1], rgb[2], 255],
                    )
                    .expect("digit");
            }
        }
    }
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

#[cfg(any(not(feature = "gpu"), cosmo))]
fn main() {
    let os = cosmo::os::Os::current();
    println!("cosmo-gui-example running on {os:?}");
    let smoke_frames: Option<u64> = std::env::var("COSMO_GUI_SMOKE")
        .ok()
        .and_then(|v| v.parse().ok());

    let options = WindowOptions {
        title: "cosmo-gui-example",
        width: 960,
        height: 600,
    };
    #[cfg(not(feature = "gpu"))]
    let mut window = cosmo::window::open(options).expect("open window");
    #[cfg(all(feature = "gpu", cosmo))]
    let mut window = cosmo::window::vulkan::open(options).expect("open Vulkan window");
    let (mut w, mut h) = window.size();
    #[cfg(not(feature = "gpu"))]
    let mut scratch = Vec::new();
    #[cfg(all(feature = "gpu", cosmo))]
    let mut target = unsafe {
        // The target borrows this window's instance, surface and entry points.
        // Reverse drop order releases the renderer before the window.
        risco::VulkanTarget::new(
            window.instance(),
            window.surface(),
            match os {
                #[cfg(target_arch = "x86_64")]
                cosmo::os::Os::Windows => risco::CallingConvention::Win64,
                _ => risco::CallingConvention::C,
            },
            |name| window.resolve(name),
        )
        .expect("load Vulkan commands")
    };
    #[cfg(all(feature = "gpu", cosmo))]
    let mut renderer = risco::VulkanRenderer::<1>::open_flat(&mut target, [w as i32, h as i32])
        .expect("create Vulkan renderer");
    #[cfg(all(feature = "gpu", cosmo))]
    println!("Vulkan device {}", renderer.name().to_string_lossy());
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
                Event::PointerMotion { x, y } => scene.pointer = (x as f32, y as f32),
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
        scene.render(&mut batch, w, h, fps);
        #[cfg(all(feature = "gpu", cosmo))]
        renderer
            .present(
                [w as i32, h as i32],
                &risco::Composition {
                    camera: Default::default(),
                    clear: [0, 0, 0, 255],
                    layers: [risco::Layer::Flat(&batch)],
                },
            )
            .expect("present Vulkan frame");
        #[cfg(not(feature = "gpu"))]
        window
            .draw(&mut scratch, &mut |frame| {
                // SAFETY: The exclusive pixel borrow lasts through this callback.
                // A byte slice has weaker alignment and spans the same allocation.
                let bytes = unsafe {
                    std::slice::from_raw_parts_mut(
                        frame.pixels.as_mut_ptr().cast::<u8>(),
                        std::mem::size_of_val(frame.pixels),
                    )
                };
                let mut target = SurfaceMut::new_with_format(
                    bytes,
                    frame.width,
                    frame.height,
                    frame.stride as usize * 4,
                    PixelFormat::Bgra8Premultiplied,
                )
                .expect("external framebuffer");
                scene.sky(target.height(), |y, rows, rgb| {
                    target.fill_rgb_rect(0, y, target.width(), rows, rgb)
                });
                target.draw_batch(&batch);
            })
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
    fn scene_renders_nonempty_frame() {
        let mut scene = Scene::new();
        scene.burst(100.0, 100.0);
        scene.step(1.0 / 60.0);
        let mut pixels = vec![0u32; 320 * 200];
        {
            let bytes = unsafe {
                std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), pixels.len() * 4)
            };
            let mut target = SurfaceMut::new_with_format(
                bytes,
                320,
                200,
                320 * 4,
                PixelFormat::Bgra8Premultiplied,
            )
            .unwrap();
            let mut batch = Batch::default();
            scene.render(&mut batch, 320, 200, 60);
            #[cfg(not(feature = "gpu"))]
            scene.sky(target.height(), |y, rows, rgb| {
                target.fill_rgb_rect(0, y, target.width(), rows, rgb)
            });
            target.draw_batch(&batch);
        }
        let lit = pixels.iter().filter(|p| *p >> 24 > 0).count();
        assert!(lit > 320 * 200 / 2, "only {lit} lit pixels");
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
