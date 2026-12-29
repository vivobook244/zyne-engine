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
    scene_texture: Option<GpuTexture>,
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

    #[allow(
        clippy::too_many_lines,
        reason = "The showcase keeps its distinct animated particle layers together for visual tuning."
    )]
    fn particles(&self) -> Result<Vec<TexturedParticleRenderInstance>, String> {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let horizontal = [self.orbit_yaw.sin(), 0.0, self.orbit_yaw.cos()];
        let right = [self.orbit_yaw.cos(), 0.0, -self.orbit_yaw.sin()];
        let mut particles = Vec::with_capacity(100);

        // Two depth markers make the cube's opaque occlusion easy to inspect.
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

        // A broad, slowly breathing halo establishes a soft luminous backdrop.
        let halo_pulse = 0.88 + 0.12 * (elapsed * 1.7).sin();
        for index in 0_usize..12_usize {
            let index_f = f32::from(u8::try_from(index).map_err(|error| error.to_string())?);
            let angle = index_f * std::f32::consts::TAU / 12.0 + elapsed * 0.12;
            let radius = 2.55 * halo_pulse;
            let center = [
                right[0] * angle.cos() * radius - horizontal[0] * 0.85,
                angle.sin() * radius * 0.72,
                right[2] * angle.cos() * radius - horizontal[2] * 0.85,
            ];
            particles.push(textured_particle(
                center,
                0.9 + 0.16 * (elapsed * 1.3 + angle).sin(),
                [0.22, 0.48, 1.0, 1.0],
                0.22,
                sprite_region(0)?,
                2 + u64::try_from(index).map_err(|error| error.to_string())?,
            )?);
        }

        // Expanding radial burst: bright sparks travel outward, then fade and recycle.
        for index in 0_usize..24_usize {
            let index_f = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            );
            let phase = (elapsed * 0.72 + index_f / 24.0).fract();
            let angle = index_f * 2.399_963_1;
            let spread = 0.75 + phase * 2.15;
            let vertical = angle.sin() * spread * 0.68;
            let center = [
                right[0] * angle.cos() * spread + horizontal[0] * (phase * 0.45),
                vertical,
                right[2] * angle.cos() * spread + horizontal[2] * (phase * 0.45),
            ];
            let fade = (1.0 - phase).powf(1.35);
            let warm = index % 3 != 0;
            let tint = if warm {
                [1.0, 0.42 + phase * 0.28, 0.12, 1.0]
            } else {
                [0.24, 0.66, 1.0, 1.0]
            };
            particles.push(textured_particle(
                center,
                0.18 + fade * 0.3,
                tint,
                0.28 + fade * 0.72,
                sprite_region(if index % 4 == 0 { 7 } else { 2 })?,
                14 + u64::try_from(index).map_err(|error| error.to_string())?,
            )?);
        }

        // Curved spark trails spiral around the center at staggered heights.
        for index in 0_usize..18_usize {
            let index_f = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            );
            let phase = elapsed * 0.9 + index_f * 0.47;
            let angle = phase + index_f * 0.22;
            let radius = 1.45 + 0.38 * (phase * 0.8).sin();
            let center = [
                right[0] * angle.cos() * radius + horizontal[0] * 0.25,
                (phase * 1.4).sin() * 1.35,
                right[2] * angle.cos() * radius + horizontal[2] * 0.25,
            ];
            let tint = if index % 2 == 0 {
                [1.0, 0.58, 0.22, 1.0]
            } else {
                [0.34, 0.72, 1.0, 1.0]
            };
            particles.push(textured_particle(
                center,
                0.16 + 0.08 * (phase * 2.0).sin().abs(),
                tint,
                0.72,
                sprite_region(if index % 3 == 0 { 5 } else { 2 })?,
                38 + u64::try_from(index).map_err(|error| error.to_string())?,
            )?);
        }

        // Rising smoke puffs drift sideways and dissolve as they climb.
        for index in 0_usize..12_usize {
            let index_f = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            );
            let phase = (elapsed * 0.32 + index_f / 12.0).fract();
            let angle = index_f * 2.1 + elapsed * 0.18;
            let center = [
                right[0] * angle.cos() * (0.72 + phase * 0.35) - horizontal[0] * 0.35,
                -1.1 + phase * 3.2,
                right[2] * angle.cos() * (0.72 + phase * 0.35) - horizontal[2] * 0.35,
            ];
            particles.push(textured_particle(
                center,
                0.38 + phase * 0.5,
                [0.42, 0.52, 0.68, 1.0],
                (1.0 - phase) * 0.34,
                sprite_region(4)?,
                56 + u64::try_from(index).map_err(|error| error.to_string())?,
            )?);
        }

        // Small petals and stars add a slower, readable layer between the bursts.
        for index in 0_usize..12_usize {
            let index_f = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            );
            let angle = index_f * 2.399_963_1 - elapsed * 0.24;
            let bob = (elapsed * 1.1 + index_f).sin();
            let radius = 2.0 + 0.22 * bob;
            let center = [
                right[0] * angle.cos() * radius + horizontal[0] * 0.45,
                bob * 1.8,
                right[2] * angle.cos() * radius + horizontal[2] * 0.45,
            ];
            particles.push(textured_particle(
                center,
                0.22 + 0.06 * bob.abs(),
                [0.82, 0.56, 1.0, 1.0],
                0.58,
                sprite_region(if index % 2 == 0 { 3 } else { 5 })?,
                68 + u64::try_from(index).map_err(|error| error.to_string())?,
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
        let scene_texture = self
            .scene_texture
            .as_ref()
            .ok_or_else(|| "showcase scene texture was not initialized".to_owned())?;
        let batch = [MeshRenderBatch::with_texture(cube, &transform, scene_texture)];
        let mut lighting = LightingData::with_ambient([0.22, 0.24, 0.32]);
        lighting.directional_lights.push(zyne_graphics::DirectionalLightData {
            direction: [-0.45, -0.7, -0.35],
            color: [0.48, 0.68, 1.0],
            intensity: 1.35,
        });
        lighting.directional_lights.push(zyne_graphics::DirectionalLightData {
            direction: [0.65, 0.25, 0.55],
            color: [1.0, 0.34, 0.12],
            intensity: 0.7,
        });
        graphics
            .render_frame_with_mesh_batches_and_textured_particles(
                Some(&camera),
                &batch,
                &lighting,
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

        let core_data = energy_core_mesh()?;
        let cube = graphics
            .create_mesh(&core_data)
            .map_err(|error| error.to_string())?;
        let scene_texture = graphics
            .create_texture(1, 1, TextureColorSpace::Linear, &[255, 255, 255, 255])
            .map_err(|error| error.to_string())?;
        let sprite_atlas = create_particle_sprite_atlas(&graphics)?;

        self.window = Some(window.clone());
        self.graphics = Some(graphics);
        self.cube = Some(cube);
        self.scene_texture = Some(scene_texture);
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

fn energy_core_mesh() -> Result<MeshData, String> {
    let mut vertices = Vec::with_capacity(900);
    let mut indices = Vec::with_capacity(5_000);

    // Smooth metallic/ceramic core sphere.
    const LATITUDES: usize = 16;
    const LONGITUDES: usize = 32;
    for latitude in 0_usize..=LATITUDES {
        let v = latitude as f32 / LATITUDES as f32;
        let phi = v * std::f32::consts::PI;
        for longitude in 0_usize..=LONGITUDES {
            let u = longitude as f32 / LONGITUDES as f32;
            let theta = u * std::f32::consts::TAU;
            let normal = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
            let position = [normal[0] * 0.66, normal[1] * 0.66, normal[2] * 0.66];
            let color = [0.22 + 0.16 * normal[1].max(0.0), 0.34 + 0.22 * normal[1].max(0.0), 0.58 + 0.3 * normal[1].max(0.0)];
            vertices.push(MeshVertex::new(position, color, [u, v], normal));
        }
    }
    for latitude in 0_usize..LATITUDES {
        for longitude in 0_usize..LONGITUDES {
            let a = u32::try_from(latitude * (LONGITUDES + 1) + longitude).map_err(|error| error.to_string())?;
            let b = a + u32::try_from(LONGITUDES + 1).map_err(|error| error.to_string())?;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }

    // Three luminous-looking metal orbit rings, tilted in different directions.
    for ring in 0_usize..3 {
        const SEGMENTS: usize = 96;
        const SIDES: usize = 8;
        let tilt = match ring { 0 => (0.18_f32, 0.0_f32), 1 => (0.92, 0.48), _ => (-0.72, -0.62) };
        let base = u32::try_from(vertices.len()).map_err(|error| error.to_string())?;
        for segment in 0_usize..=SEGMENTS {
            let u = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            for side in 0_usize..=SIDES {
                let v = side as f32 / SIDES as f32 * std::f32::consts::TAU;
                let radial = 1.12 + 0.025 * v.cos();
                let local = [radial * u.cos(), 0.025 * v.sin(), radial * u.sin()];
                let normal_local = [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()];
                let rotate = |p: [f32; 3]| {
                    let x1 = p[0] * tilt.1.cos() - p[2] * tilt.1.sin();
                    let z1 = p[0] * tilt.1.sin() + p[2] * tilt.1.cos();
                    [x1, p[1] * tilt.0.cos() - z1 * tilt.0.sin(), p[1] * tilt.0.sin() + z1 * tilt.0.cos()]
                };
                let position = rotate(local);
                let normal = rotate(normal_local);
                let color = match ring { 0 => [0.22, 0.68, 1.0], 1 => [1.0, 0.42, 0.16], _ => [0.62, 0.42, 1.0] };
                vertices.push(MeshVertex::new(position, color, [segment as f32 / SEGMENTS as f32, side as f32 / SIDES as f32], normal));
            }
        }
        for segment in 0_usize..SEGMENTS {
            for side in 0_usize..SIDES {
                let a = base + u32::try_from(segment * (SIDES + 1) + side).map_err(|error| error.to_string())?;
                let b = a + u32::try_from(SIDES + 1).map_err(|error| error.to_string())?;
                indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    MeshData::new(vertices, indices).map_err(|error| error.to_string())
}

/*
fn obsolete_cube_mesh() -> Result<MeshData, String> {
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
*/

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
