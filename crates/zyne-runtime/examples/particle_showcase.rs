use std::time::{Duration, Instant};

use zyne_graphics::{GraphicsContext, ParticleRenderInstance};
use zyne_math::Camera3d;
use zyne_platform::{
    PlatformEvent, PlatformWindow, WindowConfig, WindowControl, WindowEvent,
    WindowEventHandler, WindowRunner,
};

struct ParticleShowcase {
    window: Option<PlatformWindow>,
    graphics: Option<GraphicsContext>,
    camera: Option<Camera3d>,
    particles: Vec<ParticleRenderInstance>,
}

impl ParticleShowcase {
    fn new() -> Self {
        Self {
            window: None,
            graphics: None,
            camera: None,
            particles: Vec::new(),
        }
    }

    fn build_particles() -> Result<Vec<ParticleRenderInstance>, String> {
        let colors = [
            [1.0, 0.12, 0.08, 0.48],
            [0.08, 0.72, 1.0, 0.48],
            [0.20, 1.0, 0.36, 0.48],
            [1.0, 0.68, 0.08, 0.48],
            [0.72, 0.20, 1.0, 0.48],
        ];

        let mut particles = Vec::new();
        let mut key = 0_u64;

        for row in 0..5 {
            for column in 0..5 {
                let x = (column as f32 - 2.0) * 0.62;
                let y = (2.0 - row as f32) * 0.62;

                particles.push(
                    ParticleRenderInstance::new(
                        [x, y, 0.0],
                        0.92,
                        colors[(row + column) % colors.len()],
                        key,
                    )
                    .map_err(|error| error.to_string())?,
                );

                key += 1;
            }
        }

        Ok(particles)
    }
}

impl WindowEventHandler for ParticleShowcase {
    fn on_window_created(&mut self, window: &PlatformWindow) -> Result<(), String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let graphics =
            GraphicsContext::new(window).map_err(|error| error.to_string())?;

        let camera = Camera3d::new(
            [0.0, 0.0, -8.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            60.0_f32.to_radians(),
            width as f32 / height as f32,
            0.1,
            100.0,
        )
        .map_err(|error| error.to_string())?;

        self.particles = Self::build_particles()?;
        self.graphics = Some(graphics);
        self.camera = Some(camera);
        self.window = Some(window.clone());

        tracing::info!(
            particle_count = self.particles.len(),
            "particle showcase initialized"
        );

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
        _window: &PlatformWindow,
    ) -> Result<WindowControl, String> {
        match event {
            PlatformEvent::Window(WindowEvent::CloseRequested) => {
                Ok(WindowControl::Exit)
            }
            PlatformEvent::Window(WindowEvent::Resized { width, height }) => {
                if let Some(graphics) = &mut self.graphics {
                    graphics.resize(width, height);
                }

                if width > 0 && height > 0 {
                    if let Some(camera) = &mut self.camera {
                        camera
                            .set_aspect_ratio(width as f32 / height as f32)
                            .map_err(|error| error.to_string())?;
                    }
                }

                Ok(WindowControl::Continue)
            }
            PlatformEvent::Window(WindowEvent::RedrawRequested) => {
                if let (Some(graphics), Some(camera)) =
                    (&mut self.graphics, self.camera.as_ref())
                {
                    graphics
                        .render_frame_with_particles(
                            Some(camera),
                            &mut self.particles,
                        )
                        .map_err(|error| error.to_string())?;
                }

                Ok(WindowControl::Continue)
            }
            _ => Ok(WindowControl::Continue),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = WindowConfig {
        title: "ZYNE Engine - Phase 9.4.1 Particle Showcase".to_owned(),
        ..WindowConfig::default()
    };

    WindowRunner::run(config, ParticleShowcase::new())?;
    Ok(())
}
