//! Standalone physical-GPU showcase for the Phase 9.4.1 particle renderer.
//!
//! Run from the repository root:
//! `cargo run --locked -p zyne-runtime --example particle_gpu_showcase`
//!
//! The showcase intentionally uses the platform and graphics crates directly;
//! it does not add a custom render hook to the public runtime API.
//!
//! Right-drag orbits the camera and the mouse wheel zooms, making the
//! camera-facing billboard behavior inspectable from arbitrary angles.
//! The opaque center cube provides a depth-occlusion reference, while paired
//! particles along the camera axis demonstrate particles in front of and behind
//! opaque geometry. Different sizes, colors, and alpha values exercise blending.

use std::time::{Duration, Instant};

use zyne_graphics::{
    GraphicsContext, LightingData, MeshData, MeshRenderBatch, MeshVertex, ParticleRenderInstance,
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

    fn particles(&self) -> Result<Vec<ParticleRenderInstance>, String> {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let angle = elapsed * 0.22;
        // Keep the depth-reference pair aligned with the camera's horizontal
        // viewing axis while allowing the user to orbit around the scene.
        let horizontal = [self.orbit_yaw.sin(), 0.0, self.orbit_yaw.cos()];
        let right = [self.orbit_yaw.cos(), 0.0, -self.orbit_yaw.sin()];
        let mut particles = Vec::with_capacity(28);

        // These two particles sit on opposite sides of the cube along the
        // camera's horizontal view axis. The cube should occlude the rear
        // particle while the front particle remains visible.
        particles.push(particle(
            [horizontal[0] * 1.25, 0.0, horizontal[2] * 1.25],
            0.78,
            [1.0, 0.42, 0.12, 0.78],
            0,
        )?);
        particles.push(particle(
            [-horizontal[0] * 1.25, 0.0, -horizontal[2] * 1.25],
            0.78,
            [0.18, 0.72, 1.0, 0.82],
            1,
        )?);

        // A loose camera-facing field with varied diameters and alpha values.
        for index in 0_usize..24_usize {
            let phase = f32::from(
                u8::try_from(index)
                    .map_err(|error: std::num::TryFromIntError| error.to_string())?,
            ) * 2.399_963_1
                + elapsed * 0.12;
            let radius =
                1.9 + f32::from(u8::try_from(index % 4).map_err(|error| error.to_string())?) * 0.42;
            let depth = (f32::from(u8::try_from(index % 5).map_err(|error| error.to_string())?)
                - 2.0)
                * 0.42;
            let radial_offset = phase.cos() * radius;
            let vertical = (phase.sin() * 1.65)
                + (f32::from(u8::try_from(index % 3).map_err(|error| error.to_string())?) - 1.0)
                    * 0.25;
            let center = [
                right[0] * radial_offset + horizontal[0] * depth,
                vertical,
                right[2] * radial_offset + horizontal[2] * depth,
            ];
            let palette = [
                [1.0, 0.24, 0.18],
                [1.0, 0.68, 0.16],
                [0.22, 0.86, 0.48],
                [0.20, 0.58, 1.0],
                [0.72, 0.36, 1.0],
                [1.0, 0.38, 0.72],
            ];
            let color = palette[index % palette.len()];
            let alpha = [0.28, 0.42, 0.58, 0.72, 0.88][index % 5];
            let particle_size = [0.16, 0.24, 0.34, 0.46][index % 4];
            particles.push(particle(
                center,
                particle_size,
                [color[0], color[1], color[2], alpha],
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
                        self.orbit_pitch =
                            (self.orbit_pitch - delta_y * 0.008).clamp(-1.35, 1.35);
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
            InputEvent::Key { .. } => {}
            InputEvent::MouseButton { .. } => {}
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
        let transform = [Transform3d::identity()];
        let batch = [MeshRenderBatch::new(cube, &transform)];
        graphics
            .render_frame_with_mesh_batches_and_particles(
                Some(&camera),
                &batch,
                &LightingData::default(),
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

        self.window = Some(window.clone());
        self.graphics = Some(graphics);
        self.cube = Some(cube);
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
