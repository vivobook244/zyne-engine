//! Standalone physical-GPU showcase for textured Phase 9.4 GPU particles.
//!
//! Run from the repository root:
//! `cargo run --locked -p zyne-runtime --example particle_gpu_showcase`
//!
//! The showcase intentionally uses the platform and graphics crates directly;
//! it does not add a custom render hook to the public runtime API.
//!
//! Right-drag rotates the showcase view like dragging a cube; the mouse wheel
//! zooms, making the camera-facing billboard behavior inspectable from arbitrary angles.
//! The opaque center cube provides a depth-occlusion reference, while paired
//! particles along the camera axis demonstrate particles in front of and behind
//! opaque geometry. An eight-cell procedural sprite atlas exercises textured sampling, UV selection, tint, opacity, and blending.

use std::time::{Duration, Instant};

use zyne_graphics::{
    GpuTexture, GraphicsContext, ParticleSpriteRegion, TextureColorSpace,
    TexturedParticleRenderInstance,
};
use zyne_math::Camera3d;
use zyne_platform::{
    ButtonState, InputEvent, MouseButton, PlatformEvent, PlatformWindow, ScrollDelta, WindowConfig,
    WindowControl, WindowEvent, WindowEventHandler, WindowRunner, WindowSize,
};

struct ParticleShowcase {
    window: Option<PlatformWindow>,
    graphics: Option<GraphicsContext>,
    sprite_atlas: Option<GpuTexture>,
    started_at: Instant,
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_distance: f32,
    orbit_dragging: bool,
    last_cursor_position: Option<(f64, f64)>,
}

impl ParticleShowcase {
    fn new() -> Self {
        Self {
            window: None,
            graphics: None,
            sprite_atlas: None,
            started_at: Instant::now(),
            orbit_yaw: 0.65,
            orbit_pitch: 0.28,
            orbit_distance: 7.0,
            orbit_dragging: false,
            last_cursor_position: None,
        }
    }

    fn camera(&self, width: u32, height: u32) -> Result<Camera3d, String> {
        let horizontal_radius = self.orbit_distance * self.orbit_pitch.cos();
        let position = [
            self.orbit_yaw.sin() * horizontal_radius,
            2.5 + self.orbit_distance * self.orbit_pitch.sin(),
            self.orbit_yaw.cos() * horizontal_radius,
        ];
        Camera3d::new(
            position,
            [0.0, 1.25, 0.0],
            [0.0, 1.0, 0.0],
            42.0_f32.to_radians(),
            f32::from(u16::try_from(width).map_err(|error| error.to_string())?)
                / f32::from(u16::try_from(height).map_err(|error| error.to_string())?),
            0.1,
            100.0,
        )
        .map_err(|error| error.to_string())
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cast_precision_loss,
        reason = "The five independent elemental columns are kept together for visual tuning."
    )]
    fn particles(&self) -> Result<Vec<TexturedParticleRenderInstance>, String> {
        let time = self.started_at.elapsed().as_secs_f32();
        let mut out = Vec::with_capacity(260);
        let zones = [-4.0_f32, -2.0, 0.0, 2.0, 4.0];

        // Sparks: thin, hot streaks rise rapidly from the left column.
        for i in 0_usize..48 {
            let n = i as f32;
            let phase = (time * 0.72 + n / 48.0).fract();
            let angle = n * 2.399_963_1 + time * 0.7;
            let radius = 0.12 + phase * 0.78;
            let p = [
                zones[0] + angle.cos() * radius,
                0.18 + phase * 2.5,
                angle.sin() * radius * 0.28,
            ];
            let hot = (1.0 - phase).clamp(0.0, 1.0);
            out.push(textured_particle(
                p,
                0.10 + hot * 0.09,
                [1.0, 0.18 + hot * 0.62, 0.025, 1.0],
                hot,
                sprite_region(if i % 4 == 0 { 6 } else { 0 })?,
                i as u64,
            )?);
        }

        // Fire: overlapping tongues and incandescent cores form a continuous plume.
        for i in 0_usize..48 {
            let n = i as f32;
            let phase = (time * 0.34 + n / 48.0).fract();
            let angle = n * 2.399_963_1 + time * 0.35;
            let spread = 0.12 + phase * 0.62;
            let p = [
                zones[1] + angle.cos() * spread,
                0.12 + phase * 2.25,
                angle.sin() * spread * 0.32,
            ];
            let flicker = 0.78 + 0.22 * (time * 11.0 + n).sin();
            let size = (0.34 - phase * 0.16) * flicker;
            out.push(textured_particle(
                p,
                size,
                [1.0, 0.12 + phase * 0.42, 0.015, 1.0],
                0.88 * (1.0 - phase * 0.3),
                sprite_region(if i % 3 == 0 { 1 } else { 2 })?,
                100 + i as u64,
            )?);
        }

        // Black smoke: large overlapping billows rise, spread, and dissolve.
        for i in 0_usize..56 {
            let n = i as f32;
            let phase = (time * 0.19 + n / 56.0).fract();
            let angle = n * 2.399_963_1 + time * 0.16;
            let spread = 0.10 + phase * 0.82;
            let p = [
                zones[2] + angle.cos() * spread,
                0.18 + phase * 2.65,
                angle.sin() * spread * 0.38,
            ];
            let shade = 0.012 + 0.018 * (n * 1.37).sin().abs();
            out.push(textured_particle(
                p,
                0.48 + phase * 0.48,
                [shade, shade * 1.08, shade * 1.2, 1.0],
                0.82 * (1.0 - phase * 0.48),
                sprite_region(3)?,
                200 + i as u64,
            )?);
        }

        // Water: cool droplets follow ballistic arcs and split into fine spray.
        for i in 0_usize..48 {
            let n = i as f32;
            let phase = (time * 0.46 + n / 48.0).fract();
            let angle = n * 2.399_963_1;
            let radius = 0.16 + phase * 0.88;
            let p = [
                zones[3] + angle.cos() * radius,
                0.30 + 2.15 * phase - 2.45 * phase * phase,
                angle.sin() * radius * 0.35,
            ];
            let scale = if i % 4 == 0 { 0.16 } else { 0.095 };
            out.push(textured_particle(
                p,
                scale,
                [0.08, 0.48 + 0.25 * (1.0 - phase), 1.0, 1.0],
                0.92 * (1.0 - phase * 0.2),
                sprite_region(4)?,
                300 + i as u64,
            )?);
        }

        // Stone: chunky fragments eject, tumble visually, then fall under gravity.
        for i in 0_usize..48 {
            let n = i as f32;
            let phase = (time * 0.28 + n / 48.0).fract();
            let angle = n * 2.399_963_1 + time * 0.24;
            let radius = 0.12 + phase * 0.92;
            let p = [
                zones[4] + angle.cos() * radius,
                1.75 + phase * 1.05 - 2.75 * phase * phase,
                angle.sin() * radius * 0.42,
            ];
            let size = 0.13 + 0.12 * ((n * 1.91).sin().abs());
            let shade = 0.24 + 0.22 * (n * 0.73).sin().abs();
            out.push(textured_particle(
                p,
                size,
                [shade, shade * 0.91, shade * 0.78, 1.0],
                1.0,
                sprite_region(if i % 2 == 0 { 5 } else { 7 })?,
                400 + i as u64,
            )?);
        }

        Ok(out)
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Native pointer and wheel deltas are input units; camera controls use f32 world math."
    )]
    fn handle_input(&mut self, event: InputEvent) {
        match event {
            InputEvent::MouseButton {
                button: MouseButton::Right,
                state: ButtonState::Pressed,
            } => {
                self.orbit_dragging = true;
                self.last_cursor_position = None;
            }
            InputEvent::MouseButton {
                button: MouseButton::Right,
                state: ButtonState::Released,
            } => {
                self.orbit_dragging = false;
                self.last_cursor_position = None;
            }
            InputEvent::CursorMoved { x, y } => {
                if self.orbit_dragging {
                    if let Some((last_x, last_y)) = self.last_cursor_position {
                        let delta_x = (x - last_x) as f32;
                        let delta_y = (y - last_y) as f32;
                        self.orbit_yaw -= delta_x * 0.008;
                        self.orbit_pitch = (self.orbit_pitch + delta_y * 0.008).clamp(-1.35, 1.35);
                    }
                }
                self.last_cursor_position = Some((x, y));
            }
            InputEvent::MouseWheel(delta) => {
                let scroll_y = match delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Pixels { y, .. } => y / 120.0,
                } as f32;
                self.orbit_distance =
                    (self.orbit_distance * (-scroll_y * 0.12).exp()).clamp(3.0, 18.0);
            }
            InputEvent::Key { .. } | InputEvent::MouseButton { .. } => {}
        }
    }

    fn draw(&mut self) -> Result<(), String> {
        let Some(graphics) = self.graphics.as_ref() else {
            return Ok(());
        };
        let (width, height) = graphics.surface_size();
        if width == 0 || height == 0 || graphics.is_surface_suspended() {
            return Ok(());
        }

        let camera = self.camera(width, height)?;
        let mut particles = self.particles()?;
        let sprite_atlas = self
            .sprite_atlas
            .as_ref()
            .ok_or_else(|| "showcase particle sprite atlas was not initialized".to_owned())?;
        let graphics = self
            .graphics
            .as_mut()
            .ok_or_else(|| "showcase graphics context was not initialized".to_owned())?;
        graphics
            .render_frame_with_textured_particles(Some(&camera), sprite_atlas, &mut particles)
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

impl WindowEventHandler for ParticleShowcase {
    fn on_window_created(&mut self, window: &PlatformWindow) -> Result<(), String> {
        let graphics = GraphicsContext::new(window).map_err(|error| error.to_string())?;
        tracing::info!(
            adapter = %graphics.adapter_info().name,
            backend = ?graphics.adapter_info().backend,
            device_type = ?graphics.adapter_info().device_type,
            driver = %graphics.adapter_info().driver,
            "particle GPU showcase initialized"
        );

        let sprite_atlas = create_particle_sprite_atlas(&graphics)?;

        self.window = Some(window.clone());
        self.graphics = Some(graphics);
        self.sprite_atlas = Some(sprite_atlas);
        window.request_redraw();
        Ok(())
    }

    fn on_about_to_wait(&mut self) -> Result<Option<Instant>, String> {
        if let Some(window) = &self.window {
            window.request_redraw();
            Ok(Some(Instant::now() + Duration::from_millis(16)))
        } else {
            Ok(None)
        }
    }

    fn on_platform_event(
        &mut self,
        event: PlatformEvent,
        window: &PlatformWindow,
    ) -> Result<WindowControl, String> {
        match event {
            PlatformEvent::Resumed => {
                if let Some(graphics) = &mut self.graphics {
                    let size = window.inner_size();
                    graphics.resize(size.width, size.height);
                }
                window.request_redraw();
                Ok(WindowControl::Continue)
            }
            PlatformEvent::Suspended => {
                if let Some(graphics) = &mut self.graphics {
                    graphics.suspend();
                }
                Ok(WindowControl::Continue)
            }
            PlatformEvent::Window(WindowEvent::CloseRequested) => Ok(WindowControl::Exit),
            PlatformEvent::Window(WindowEvent::Resized { width, height }) => {
                if let Some(graphics) = &mut self.graphics {
                    graphics.resize(width, height);
                }
                window.request_redraw();
                Ok(WindowControl::Continue)
            }
            PlatformEvent::Window(WindowEvent::RedrawRequested) => {
                self.draw()?;
                Ok(WindowControl::Continue)
            }
            PlatformEvent::Window(WindowEvent::Focused(false)) => {
                self.orbit_dragging = false;
                self.last_cursor_position = None;
                Ok(WindowControl::Continue)
            }
            PlatformEvent::Window(_) => Ok(WindowControl::Continue),
            PlatformEvent::Input(input) => {
                self.handle_input(input);
                window.request_redraw();
                Ok(WindowControl::Continue)
            }
        }
    }
}

fn textured_particle(
    center: [f32; 3],
    size: f32,
    tint: [f32; 4],
    opacity: f32,
    region: ParticleSpriteRegion,
    sort_key: u64,
) -> Result<TexturedParticleRenderInstance, String> {
    TexturedParticleRenderInstance::new(center, size, tint, opacity, region, sort_key)
        .map_err(|error| error.to_string())
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Atlas cell coordinates are small exact integer values represented as f32 UVs."
)]
fn sprite_region(index: usize) -> Result<ParticleSpriteRegion, String> {
    const CELL: f32 = 32.0;
    const ATLAS_WIDTH: f32 = 128.0;
    const ATLAS_HEIGHT: f32 = 64.0;
    let column = (index % 4) as f32;
    let row = (index / 4) as f32;
    // Inset by one texel to prevent linear filtering from sampling a neighbor cell.
    ParticleSpriteRegion::new(
        [
            (column * CELL + 1.0) / ATLAS_WIDTH,
            (row * CELL + 1.0) / ATLAS_HEIGHT,
        ],
        [
            ((column + 1.0) * CELL - 1.0) / ATLAS_WIDTH,
            ((row + 1.0) * CELL - 1.0) / ATLAS_HEIGHT,
        ],
    )
    .map_err(|error| error.to_string())
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "Procedural 32x32 sprite generation maps bounded normalized alpha and pixel coordinates to GPU bytes."
)]
fn create_particle_sprite_atlas(graphics: &GraphicsContext) -> Result<GpuTexture, String> {
    const CELL: usize = 32;
    const COLUMNS: usize = 4;
    const ROWS: usize = 2;
    let mut pixels = vec![0_u8; CELL * COLUMNS * CELL * ROWS * 4];

    for sprite in 0_usize..8 {
        for y in 0_usize..CELL {
            for x in 0_usize..CELL {
                let u = (x as f32 + 0.5) / CELL as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / CELL as f32 * 2.0 - 1.0;
                let radius = (u * u + v * v).sqrt();
                let alpha = match sprite {
                    // Narrow, pointed spark streak.
                    0 => {
                        let width = 0.13 + 0.16 * (1.0 - v.abs());
                        ((width - u.abs()) / 0.12).clamp(0.0, 1.0) * (1.0 - v.abs()).clamp(0.0, 1.0)
                    }
                    // Soft fireball core.
                    1 => (1.0 - radius).clamp(0.0, 1.0).powf(1.7),
                    // Flame tongue: rounded base tapering to a pointed tip.
                    2 => {
                        let width = (0.68 * (1.0 - (v + 0.25).max(0.0) * 0.7)).clamp(0.08, 0.68);
                        ((width - u.abs()) / 0.13).clamp(0.0, 1.0)
                            * (1.0 - (v - 0.12).abs() / 1.05).clamp(0.0, 1.0)
                    }
                    // Overlapping billows for dense smoke.
                    3 => {
                        let clouds = [
                            (-0.38_f32, 0.12_f32, 0.52_f32),
                            (0.0, -0.16, 0.62),
                            (0.38, 0.16, 0.5),
                            (0.0, 0.42, 0.42),
                        ];
                        clouds
                            .iter()
                            .map(|(cx, cy, spread)| {
                                (1.0 - (((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / spread))
                                    .clamp(0.0, 1.0)
                            })
                            .fold(0.0_f32, f32::max)
                            .powf(0.65)
                    }
                    // Water droplet silhouette.
                    4 => {
                        let shifted = v + 0.22;
                        let drop_radius = (u * u + shifted * shifted).sqrt();
                        let tip = u.abs() / 0.48 + (v - 0.48).max(0.0) / 0.62;
                        (1.0 - drop_radius / 0.68)
                            .clamp(0.0, 1.0)
                            .min((1.0 - tip * 0.32).clamp(0.0, 1.0))
                    }
                    // Irregular rock fragment.
                    5 => {
                        let angle = v.atan2(u);
                        let boundary =
                            0.62 + 0.13 * (angle * 3.0).cos() + 0.09 * (angle * 5.0).sin();
                        ((boundary - radius) / 0.11).clamp(0.0, 1.0)
                    }
                    // Tiny glowing ember shard.
                    6 => {
                        let boundary = 0.72 - v.abs() * 0.42;
                        ((boundary - u.abs()) / 0.1).clamp(0.0, 1.0)
                    }
                    // Angular stone chip.
                    _ => {
                        let boundary = 0.58 + 0.12 * (v.atan2(u) * 4.0).cos();
                        ((boundary - radius) / 0.12).clamp(0.0, 1.0)
                    }
                };
                let atlas_x = (sprite % COLUMNS) * CELL + x;
                let atlas_y = (sprite / COLUMNS) * CELL + y;
                let offset = (atlas_y * CELL * COLUMNS + atlas_x) * 4;
                pixels[offset..offset + 3].copy_from_slice(&[255, 255, 255]);
                pixels[offset + 3] = (alpha * 255.0).round() as u8;
            }
        }
    }

    graphics
        .create_texture(
            u32::try_from(CELL * COLUMNS).map_err(|error| error.to_string())?,
            u32::try_from(CELL * ROWS).map_err(|error| error.to_string())?,
            TextureColorSpace::Linear,
            &pixels,
        )
        .map_err(|error| error.to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    zyne_runtime::diagnostics::init_logging()?;
    WindowRunner::run(
        WindowConfig {
            title: "ZYNE — Cinematic GPU Particle Showcase".to_owned(),
            size: WindowSize::new(1280, 800),
            min_size: Some(WindowSize::new(720, 480)),
            resizable: true,
            ..WindowConfig::default()
        },
        ParticleShowcase::new(),
    )?;
    Ok(())
}
