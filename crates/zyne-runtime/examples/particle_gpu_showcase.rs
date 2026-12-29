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
    GpuTexture, GraphicsContext, LightingData, MeshData, MeshRenderBatch, MeshVertex,
    ParticleSpriteRegion, TextureColorSpace, TexturedParticleRenderInstance,
};
use zyne_math::{Camera3d, Transform3d};
use zyne_platform::{
    ButtonState, InputEvent, MouseButton, PlatformEvent, PlatformWindow, ScrollDelta, WindowConfig,
    WindowControl, WindowEvent, WindowEventHandler, WindowRunner, WindowSize,
};

struct ParticleShowcase {
    window: Option<PlatformWindow>,
    graphics: Option<GraphicsContext>,
    cube: Option<zyne_graphics::GpuMesh>,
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
            cube: None,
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
            self.orbit_distance * self.orbit_pitch.sin(),
            self.orbit_yaw.cos() * horizontal_radius,
        ];
        Camera3d::new(
            position,
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            55.0_f32.to_radians(),
            f32::from(u16::try_from(width).map_err(|error| error.to_string())?)
                / f32::from(u16::try_from(height).map_err(|error| error.to_string())?),
            0.1,
            100.0,
        )
        .map_err(|error| error.to_string())
    }

    fn particles(&self) -> Result<Vec<TexturedParticleRenderInstance>, String> {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let horizontal = [self.orbit_yaw.sin(), 0.0, self.orbit_yaw.cos()];
        let right = [self.orbit_yaw.cos(), 0.0, -self.orbit_yaw.sin()];
        let mut particles = Vec::with_capacity(28);

        // A textured warm spark in front of the cube and a cool star behind it.
        particles.push(textured_particle(
            [horizontal[0] * 1.25, 0.0, horizontal[2] * 1.25],
            0.92,
            [1.0, 0.48, 0.16, 1.0],
            0.88,
            sprite_region(2)?,
            0,
        )?);
        particles.push(textured_particle(
            [-horizontal[0] * 1.25, 0.0, -horizontal[2] * 1.25],
            0.92,
            [0.22, 0.72, 1.0, 1.0],
            0.9,
            sprite_region(5)?,
            1,
        )?);

        // A loose field of distinct atlas sprites, sizes, tints, and opacities.
        let palette = [
            [1.0, 0.34, 0.2, 1.0],
            [1.0, 0.72, 0.24, 1.0],
            [0.28, 0.9, 0.62, 1.0],
            [0.24, 0.68, 1.0, 1.0],
            [0.76, 0.46, 1.0, 1.0],
            [1.0, 0.42, 0.72, 1.0],
        ];
        for index in 0_usize..24_usize {
            let index_f = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            );
            let phase = index_f * 2.399_963_1 + elapsed * 0.12;
            let radius =
                1.9 + f32::from(u8::try_from(index % 4).map_err(|error| error.to_string())?) * 0.42;
            let depth = (f32::from(u8::try_from(index % 5).map_err(|error| error.to_string())?)
                - 2.0)
                * 0.42;
            let radial_offset = phase.cos() * radius;
            let vertical = phase.sin() * 1.65
                + (f32::from(u8::try_from(index % 3).map_err(|error| error.to_string())?) - 1.0)
                    * 0.25;
            let center = [
                right[0] * radial_offset + horizontal[0] * depth,
                vertical,
                right[2] * radial_offset + horizontal[2] * depth,
            ];
            let tint = palette[index % palette.len()];
            let opacity = [0.42, 0.56, 0.68, 0.8, 0.92][index % 5];
            let particle_size = [0.34, 0.46, 0.58, 0.72][index % 4];
            let sprite_index = index % 8;
            particles.push(textured_particle(
                center,
                particle_size,
                tint,
                opacity,
                sprite_region(sprite_index)?,
                u64::try_from(index)
                    .map_err(|error| error.to_string())?
                    .saturating_add(2),
            )?);
        }

        Ok(particles)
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
        let graphics = self
            .graphics
            .as_mut()
            .ok_or_else(|| "showcase graphics context was not initialized".to_owned())?;
        let cube = self
            .cube
            .as_ref()
            .ok_or_else(|| "showcase cube was not initialized".to_owned())?;
        let sprite_atlas = self
            .sprite_atlas
            .as_ref()
            .ok_or_else(|| "showcase particle sprite atlas was not initialized".to_owned())?;
        let transform = [Transform3d::identity()];
        let batch = [MeshRenderBatch::new(cube, &transform)];
        graphics
            .render_frame_with_mesh_batches_and_textured_particles(
                Some(&camera),
                &batch,
                &LightingData::default(),
                sprite_atlas,
                &mut particles,
            )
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

        let cube_data = cube_mesh()?;
        let cube = graphics
            .create_mesh(&cube_data)
            .map_err(|error| error.to_string())?;
        let sprite_atlas = create_particle_sprite_atlas(&graphics)?;

        self.window = Some(window.clone());
        self.graphics = Some(graphics);
        self.cube = Some(cube);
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

fn particle(
    center: [f32; 3],
    size: f32,
    color: [f32; 4],
    sort_key: u64,
) -> Result<ParticleRenderInstance, String> {
    ParticleRenderInstance::new(center, size, color, sort_key).map_err(|error| error.to_string())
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
    reason = "Procedural 32x32 sprite generation intentionally maps pixel coordinates and normalized alpha to GPU bytes."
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
                    0 => (1.0 - radius).clamp(0.0, 1.0).powf(2.2),
                    1 => (1.0 - ((radius - 0.62).abs() / 0.22)).clamp(0.0, 1.0),
                    2 => {
                        let cross = (1.0 - (u.abs() / 0.16)).max(1.0 - (v.abs() / 0.16));
                        cross.clamp(0.0, 1.0) * (1.0 - radius * 0.45).clamp(0.0, 1.0)
                    }
                    3 => {
                        let rotated_x = u * 0.78 + v * 0.62;
                        let rotated_y = -u * 0.62 + v * 0.78;
                        (1.0 - ((rotated_x / 0.42).powi(2) + (rotated_y / 0.82).powi(2)))
                            .clamp(0.0, 1.0)
                            .powf(0.65)
                    }
                    4 => {
                        let clouds = [
                            (-0.32_f32, 0.08_f32, 0.46_f32),
                            (0.12, -0.18, 0.55),
                            (0.36, 0.22, 0.38),
                        ];
                        clouds
                            .iter()
                            .map(|(cx, cy, spread)| {
                                (1.0 - (((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / spread))
                                    .clamp(0.0, 1.0)
                            })
                            .fold(0.0_f32, f32::max)
                            .powf(0.8)
                    }
                    5 => {
                        let angle = v.atan2(u);
                        let boundary = 0.62 + 0.28 * (angle * 5.0).cos();
                        ((boundary - radius) / 0.09).clamp(0.0, 1.0)
                    }
                    6 => {
                        let width = (0.72 * (1.0 - (v + 0.2).max(0.0) * 0.72)).clamp(0.08, 0.72);
                        ((width - u.abs()) / 0.12).clamp(0.0, 1.0)
                            * ((1.0 - (v - 0.12).abs() / 1.05).clamp(0.0, 1.0))
                    }
                    _ => (1.0 - u.abs().max(v.abs()) / 0.68)
                        .clamp(0.0, 1.0)
                        .powf(0.7),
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

fn cube_mesh() -> Result<MeshData, String> {
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    let faces = [
        (
            [
                [-0.85, -0.85, 0.85],
                [0.85, -0.85, 0.85],
                [0.85, 0.85, 0.85],
                [-0.85, 0.85, 0.85],
            ],
            [0.0, 0.0, 1.0],
            [0.78, 0.82, 0.9],
        ),
        (
            [
                [0.85, -0.85, -0.85],
                [-0.85, -0.85, -0.85],
                [-0.85, 0.85, -0.85],
                [0.85, 0.85, -0.85],
            ],
            [0.0, 0.0, -1.0],
            [0.62, 0.68, 0.78],
        ),
        (
            [
                [0.85, -0.85, 0.85],
                [0.85, -0.85, -0.85],
                [0.85, 0.85, -0.85],
                [0.85, 0.85, 0.85],
            ],
            [1.0, 0.0, 0.0],
            [0.86, 0.72, 0.48],
        ),
        (
            [
                [-0.85, -0.85, -0.85],
                [-0.85, -0.85, 0.85],
                [-0.85, 0.85, 0.85],
                [-0.85, 0.85, -0.85],
            ],
            [-1.0, 0.0, 0.0],
            [0.55, 0.72, 0.86],
        ),
        (
            [
                [-0.85, 0.85, 0.85],
                [0.85, 0.85, 0.85],
                [0.85, 0.85, -0.85],
                [-0.85, 0.85, -0.85],
            ],
            [0.0, 1.0, 0.0],
            [0.72, 0.84, 0.68],
        ),
        (
            [
                [-0.85, -0.85, -0.85],
                [0.85, -0.85, -0.85],
                [0.85, -0.85, 0.85],
                [-0.85, -0.85, 0.85],
            ],
            [0.0, -1.0, 0.0],
            [0.72, 0.62, 0.82],
        ),
    ];

    for (corners, normal, color) in faces {
        let base = u32::try_from(vertices.len()).map_err(|error| error.to_string())?;
        for (index, position) in corners.into_iter().enumerate() {
            let uv = if index == 0 {
                [0.0, 0.0]
            } else if index == 1 {
                [1.0, 0.0]
            } else if index == 2 {
                [1.0, 1.0]
            } else {
                [0.0, 1.0]
            };
            vertices.push(MeshVertex::new(position, color, uv, normal));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    MeshData::new(vertices, indices).map_err(|error| error.to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    zyne_runtime::diagnostics::init_logging()?;
    WindowRunner::run(
        WindowConfig {
            title: "ZYNE — GPU Particle Billboard Showcase".to_owned(),
            size: WindowSize::new(1280, 800),
            min_size: Some(WindowSize::new(720, 480)),
            resizable: true,
            ..WindowConfig::default()
        },
        ParticleShowcase::new(),
    )?;
    Ok(())
}
