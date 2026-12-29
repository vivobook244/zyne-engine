//! Surface-free GPU rendering for deterministic pixel-level acceptance tests.

use std::sync::mpsc;

use wgpu::util::DeviceExt;
use wgpu::{
    Adapter, AdapterInfo, Device, DeviceDescriptor, Instance, MapMode, PollType, PowerPreference,
    Queue, RequestAdapterOptions, TextureUsages,
};
use zyne_math::{Camera3d, Transform3d};

use crate::{
    GpuTexture, GraphicsError, LightingData, MeshData, MeshRenderBatch,
    context::{create_depth_texture, encode_scene_passes},
    mesh::GpuMesh,
    particles::{
        ParticlePipeline, ParticleRenderInstance, TexturedParticlePipeline,
        TexturedParticleRenderInstance,
    },
    pipeline::CubePipeline,
    texture::TextureColorSpace,
};

/// Owns a headless GPU device and an offscreen color target.
///
/// This is useful for render validation in CI and for applications that need
/// GPU output without creating a native window or presentation surface.
pub struct HeadlessGraphicsContext {
    _instance: Instance,
    adapter: Adapter,
    adapter_info: AdapterInfo,
    device: Device,
    queue: Queue,
    width: u32,
    height: u32,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    pipeline: CubePipeline,
    particle_pipeline: ParticlePipeline,
    textured_particle_pipeline: TexturedParticlePipeline,
}

impl HeadlessGraphicsContext {
    /// Requests a headless adapter and creates an offscreen RGBA8 target.
    ///
    /// # Errors
    ///
    /// Returns an error when dimensions are zero or the adapter/device cannot
    /// be initialized.
    pub fn new(width: u32, height: u32) -> Result<Self, GraphicsError> {
        if width == 0 || height == 0 {
            return Err(GraphicsError::ZeroSizedSurface);
        }

        pollster::block_on(async {
            let instance = Instance::default();
            let adapter = instance
                .request_adapter(&RequestAdapterOptions {
                    power_preference: PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                })
                .await
                .map_err(|error| GraphicsError::AdapterRequest(error.to_string()))?;
            let adapter_info = adapter.get_info();
            let (device, queue) = adapter
                .request_device(&DeviceDescriptor {
                    label: Some("ZYNE Headless Graphics Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    ..Default::default()
                })
                .await
                .map_err(|error| GraphicsError::DeviceRequest(error.to_string()))?;

            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ZYNE Headless Color Target"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let (depth_texture, depth_view) = create_depth_texture(&device, width, height);
            let pipeline = CubePipeline::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
            let particle_pipeline = ParticlePipeline::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let textured_particle_pipeline = TexturedParticlePipeline::new(
                &device,
                wgpu::TextureFormat::Rgba8Unorm,
                pipeline.texture_layout(),
            );

            Ok(Self {
                _instance: instance,
                adapter,
                adapter_info,
                device,
                queue,
                width,
                height,
                target,
                target_view,
                _depth_texture: depth_texture,
                depth_view,
                pipeline,
                particle_pipeline,
                textured_particle_pipeline,
            })
        })
    }

    /// Returns details about the selected headless adapter.
    #[must_use]
    pub const fn adapter_info(&self) -> &AdapterInfo {
        &self.adapter_info
    }

    /// Returns the adapter used by this context.
    #[must_use]
    pub const fn adapter(&self) -> &Adapter {
        &self.adapter
    }

    /// Uploads mesh data for use by this context.
    ///
    /// # Errors
    ///
    /// Returns an error when the mesh exceeds the device's buffer limits.
    pub fn create_mesh(&self, data: &MeshData) -> Result<GpuMesh, GraphicsError> {
        let vertex_count =
            u64::try_from(data.vertices().len()).map_err(|_| GraphicsError::MeshBufferTooLarge)?;
        let vertex_stride = u64::try_from(std::mem::size_of::<crate::MeshVertex>())
            .map_err(|_| GraphicsError::MeshBufferTooLarge)?;
        let vertex_size = vertex_count
            .checked_mul(vertex_stride)
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        let index_count =
            u32::try_from(data.indices().len()).map_err(|_| GraphicsError::MeshBufferTooLarge)?;
        let index_size = u64::try_from(data.indices().len())
            .map_err(|_| GraphicsError::MeshBufferTooLarge)?
            .checked_mul(std::mem::size_of::<u32>() as u64)
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        if vertex_size > self.device.limits().max_buffer_size
            || index_size > self.device.limits().max_buffer_size
        {
            return Err(GraphicsError::MeshBufferTooLarge);
        }

        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Headless Mesh Vertices"),
                contents: bytemuck::cast_slice(data.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Headless Mesh Indices"),
                contents: bytemuck::cast_slice(data.indices()),
                usage: wgpu::BufferUsages::INDEX,
            });
        Ok(GpuMesh::new(
            vertex_buffer,
            index_buffer,
            index_count,
            data.bounds(),
        ))
    }

    /// Uploads tightly packed RGBA8 pixels for sampling in headless render tests.
    ///
    /// The texture uses the same bind-group layout as production mesh materials,
    /// so uploaded handles can be passed directly to renderer-owned pipelines.
    ///
    /// # Errors
    ///
    /// Returns an error for unsupported dimensions or a pixel payload whose
    /// length does not exactly match the requested RGBA8 dimensions.
    pub fn create_texture(
        &self,
        width: u32,
        height: u32,
        color_space: TextureColorSpace,
        pixels: &[u8],
    ) -> Result<GpuTexture, GraphicsError> {
        crate::texture::create_gpu_texture(
            &self.device,
            &self.queue,
            self.pipeline.texture_layout(),
            width,
            height,
            color_space,
            pixels,
        )
    }

    /// Renders batches through the production shadow and scene passes and reads
    /// back tightly packed row-major RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns an error when scene encoding fails or GPU readback cannot complete.
    pub fn render_and_read_pixels(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_and_read_pixels_internal(camera, batches, lighting, None, None)
    }

    /// Renders opaque mesh batches followed by a transparent particle batch and
    /// reads back tightly packed row-major RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns an error when scene/particle encoding or GPU readback fails.
    pub fn render_and_read_pixels_with_particles(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_and_read_pixels_internal(camera, batches, lighting, Some(particles), None)
    }

    /// Renders a transparent particle batch over an otherwise empty headless scene.
    ///
    /// # Errors
    ///
    /// Returns an error when particle input is invalid, GPU encoding fails, or
    /// readback cannot complete.
    pub fn render_particles_and_read_pixels(
        &mut self,
        camera: Option<&Camera3d>,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_and_read_pixels_internal(
            camera,
            &[],
            &LightingData::default(),
            Some(particles),
            None,
        )
    }

    /// Encodes scene and optional particle passes, then reads the target back.
    ///
    /// # Errors
    ///
    /// Returns an error when render encoding, GPU submission, or pixel readback fails.
    #[allow(clippy::too_many_lines)]
    fn render_and_read_pixels_internal(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
        particles: Option<&mut [ParticleRenderInstance]>,
        depth_clear_override: Option<f32>,
    ) -> Result<Vec<u8>, GraphicsError> {
        let bytes_per_row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = self
            .width
            .checked_mul(4)
            .and_then(|row| row.checked_add(bytes_per_row - 1))
            .map(|row| row / bytes_per_row * bytes_per_row)
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        let readback_size = u64::from(padded_bytes_per_row)
            .checked_mul(u64::from(self.height))
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ZYNE Headless Pixel Readback"),
            size: readback_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Headless Render Encoder"),
            });
        encode_scene_passes(
            &self.device,
            &self.queue,
            &mut self.pipeline,
            &mut encoder,
            &self.target_view,
            &self.depth_view,
            self.width,
            self.height,
            camera,
            None,
            None,
            Some(batches),
            Some(lighting),
        )?;
        if let Some(depth_clear) = depth_clear_override {
            let _depth_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ZYNE Headless Particle Depth Occluder"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(depth_clear),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        if let Some(particles) = particles {
            self.particle_pipeline.encode(
                &self.device,
                &self.queue,
                &mut encoder,
                &self.target_view,
                &self.depth_view,
                self.width,
                self.height,
                camera,
                particles,
            )?;
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(PollType::Wait)
            .map_err(|error| GraphicsError::DeviceRequest(error.to_string()))?;
        receiver
            .recv()
            .map_err(|error| GraphicsError::DeviceRequest(error.to_string()))?
            .map_err(|error| GraphicsError::DeviceRequest(error.to_string()))?;

        let mapped = slice.get_mapped_range();
        let row_bytes = self.width as usize * 4;
        let padded_row_bytes = padded_bytes_per_row as usize;
        let mut pixels = Vec::with_capacity(row_bytes * self.height as usize);
        for row in mapped
            .chunks_exact(padded_row_bytes)
            .take(self.height as usize)
        {
            pixels.extend_from_slice(&row[..row_bytes]);
        }
        drop(mapped);
        readback.unmap();
        Ok(pixels)
    }

    #[cfg(test)]
    fn render_particles_behind_depth_occluder(
        &mut self,
        camera: Option<&Camera3d>,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_and_read_pixels_internal(
            camera,
            &[],
            &LightingData::default(),
            Some(particles),
            Some(0.0),
        )
    }

    /// Renders a single-texture billboard batch and reads back RGBA8 pixels.
    /// All particles sample the supplied texture and are sorted back-to-front.
    ///
    /// # Errors
    ///
    /// Returns an error when particle upload exceeds device limits or readback fails.
    pub fn render_textured_particles_and_read_pixels(
        &mut self,
        camera: Option<&Camera3d>,
        texture: &GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_textured_particles_internal(camera, texture, particles, None)
    }

    #[cfg(test)]
    fn render_textured_particles_behind_depth_occluder(
        &mut self,
        camera: Option<&Camera3d>,
        texture: &GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
    ) -> Result<Vec<u8>, GraphicsError> {
        self.render_textured_particles_internal(camera, texture, particles, Some(0.0))
    }

    #[allow(clippy::too_many_lines)]
    fn render_textured_particles_internal(
        &mut self,
        camera: Option<&Camera3d>,
        texture: &GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
        depth_clear_override: Option<f32>,
    ) -> Result<Vec<u8>, GraphicsError> {
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = self
            .width
            .checked_mul(4)
            .and_then(|v| v.checked_add(alignment - 1))
            .map(|v| v / alignment * alignment)
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        let size = u64::from(padded)
            .checked_mul(u64::from(self.height))
            .ok_or(GraphicsError::MeshBufferTooLarge)?;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ZYNE Textured Particle Readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Textured Particle Encoder"),
            });
        encode_scene_passes(
            &self.device,
            &self.queue,
            &mut self.pipeline,
            &mut encoder,
            &self.target_view,
            &self.depth_view,
            self.width,
            self.height,
            camera,
            None,
            None,
            Some(&[]),
            Some(&LightingData::default()),
        )?;
        if let Some(depth_clear) = depth_clear_override {
            let _depth_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ZYNE Headless Textured Particle Depth Occluder"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(depth_clear),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        self.textured_particle_pipeline.encode(
            &self.device,
            &self.queue,
            &mut encoder,
            &self.target_view,
            &self.depth_view,
            self.width,
            self.height,
            camera,
            texture,
            particles,
        )?;
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(PollType::Wait)
            .map_err(|e| GraphicsError::DeviceRequest(e.to_string()))?;
        receiver
            .recv()
            .map_err(|e| GraphicsError::DeviceRequest(e.to_string()))?
            .map_err(|e| GraphicsError::DeviceRequest(e.to_string()))?;
        let mapped = slice.get_mapped_range();
        let row_bytes = self.width as usize * 4;
        let padded_bytes = padded as usize;
        let mut pixels = Vec::with_capacity(row_bytes * self.height as usize);
        for row in mapped.chunks_exact(padded_bytes).take(self.height as usize) {
            pixels.extend_from_slice(&row[..row_bytes]);
        }
        drop(mapped);
        readback.unmap();
        Ok(pixels)
    }
    /// Renders a single non-instanced mesh using the supplied transform.
    ///
    /// # Errors
    ///
    /// Returns an error when rendering or GPU readback cannot complete.
    pub fn render_mesh_and_read_pixels(
        &mut self,
        camera: Option<&Camera3d>,
        mesh: &GpuMesh,
        transform: &Transform3d,
        lighting: &LightingData,
    ) -> Result<Vec<u8>, GraphicsError> {
        let transforms = [*transform];
        let batches = [MeshRenderBatch::new(mesh, &transforms)];
        self.render_and_read_pixels(camera, &batches, lighting)
    }
}

#[cfg(test)]
mod particle_pixel_tests {
    use super::HeadlessGraphicsContext;
    use crate::ParticleRenderInstance;
    use zyne_math::Camera3d;

    fn test_camera() -> Camera3d {
        Camera3d::new(
            [0.0, 0.0, -5.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            60.0_f32.to_radians(),
            1.0,
            0.1,
            100.0,
        )
        .expect("particle test camera should be valid")
    }

    fn test_particle() -> [ParticleRenderInstance; 1] {
        [
            ParticleRenderInstance::new([0.0, 0.0, 0.0], 1.5, [1.0, 0.0, 0.0, 0.5], 1)
                .expect("particle test input should be valid"),
        ]
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn particle_billboard_alpha_blends_into_the_scene_target() {
        let mut graphics = HeadlessGraphicsContext::new(64, 64)
            .expect("headless GPU should initialize for particle pixel regression");
        let camera = test_camera();
        let mut particles = test_particle();
        let pixels = graphics
            .render_particles_and_read_pixels(Some(&camera), &mut particles)
            .expect("particle frame should render and read back");
        let center = ((32 * 64 + 32) * 4) as usize;
        assert!(
            pixels[center] > 110,
            "red channel should show alpha-blended particle: {:?}",
            &pixels[center..center + 4]
        );
        assert!(
            pixels[center + 1] < 24,
            "green channel should remain near the scene clear color: {:?}",
            &pixels[center..center + 4]
        );
        assert!(
            pixels[center + 2] < 30,
            "blue channel should remain near the scene clear color: {:?}",
            &pixels[center..center + 4]
        );
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn opaque_depth_occluder_rejects_particle_fragments() {
        let mut graphics = HeadlessGraphicsContext::new(64, 64)
            .expect("headless GPU should initialize for particle depth regression");
        let camera = test_camera();
        let mut particles = test_particle();
        let pixels = graphics
            .render_particles_behind_depth_occluder(Some(&camera), &mut particles)
            .expect("occluded particle frame should render and read back");
        let center = ((32 * 64 + 32) * 4) as usize;
        assert!(
            pixels[center] < 40,
            "occluded particle must not alter scene clear color: {:?}",
            &pixels[center..center + 4]
        );
    }
}

#[cfg(test)]
mod textured_particle_pixel_tests {
    use super::HeadlessGraphicsContext;
    use crate::{ParticleSpriteRegion, TextureColorSpace, TexturedParticleRenderInstance};
    use zyne_math::Camera3d;

    fn camera() -> Camera3d {
        Camera3d::new(
            [0.0, 0.0, -5.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            60.0_f32.to_radians(),
            1.0,
            0.1,
            100.0,
        )
        .expect("test camera should be valid")
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn textured_particle_samples_texture_and_applies_tint_and_opacity() {
        let mut graphics =
            HeadlessGraphicsContext::new(64, 64).expect("headless GPU should initialize");
        let texture = graphics
            .create_texture(1, 1, TextureColorSpace::Linear, &[255, 0, 0, 255])
            .expect("one-pixel sprite texture should upload");
        let mut particles = [TexturedParticleRenderInstance::new(
            [0.0; 3],
            1.5,
            [0.5, 1.0, 1.0, 1.0],
            0.5,
            ParticleSpriteRegion::full_texture(),
            7,
        )
        .expect("particle should be valid")];
        let pixels = graphics
            .render_textured_particles_and_read_pixels(Some(&camera()), &texture, &mut particles)
            .expect("textured particle should render");
        let center = (32 * 64 + 32) * 4;
        assert!(
            pixels[center] > 70 && pixels[center] < 180,
            "red tint/opacity should be applied: {:?}",
            &pixels[center..center + 4]
        );
        assert!(
            pixels[center + 1] < 24,
            "green should remain near clear color: {:?}",
            &pixels[center..center + 4]
        );
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn textured_particle_samples_selected_sprite_region() {
        let mut graphics =
            HeadlessGraphicsContext::new(64, 64).expect("headless GPU should initialize");
        let texture = graphics
            .create_texture(
                2,
                1,
                TextureColorSpace::Linear,
                &[255, 0, 0, 255, 0, 255, 0, 255],
            )
            .expect("two-color sprite atlas should upload");
        let region = ParticleSpriteRegion::new([0.5, 0.0], [1.0, 1.0])
            .expect("right atlas region should be valid");
        let mut particles =
            [
                TexturedParticleRenderInstance::new([0.0; 3], 1.5, [1.0; 4], 1.0, region, 9)
                    .expect("particle should be valid"),
            ];
        let pixels = graphics
            .render_textured_particles_and_read_pixels(Some(&camera()), &texture, &mut particles)
            .expect("selected atlas region should render");
        let center = (32 * 64 + 32) * 4;
        assert!(
            pixels[center + 1] > 100,
            "selected right-hand atlas region should be green: {:?}",
            &pixels[center..center + 4]
        );
        assert!(
            pixels[center] < 30,
            "unselected red atlas region must not leak into the sample: {:?}",
            &pixels[center..center + 4]
        );
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn opaque_depth_occluder_rejects_textured_particle_fragments() {
        let mut graphics =
            HeadlessGraphicsContext::new(64, 64).expect("headless GPU should initialize");
        let texture = graphics
            .create_texture(1, 1, TextureColorSpace::Linear, &[255, 0, 0, 255])
            .expect("opaque sprite texture should upload");
        let mut particles = [TexturedParticleRenderInstance::new(
            [0.0; 3],
            1.5,
            [1.0; 4],
            1.0,
            ParticleSpriteRegion::full_texture(),
            10,
        )
        .expect("particle should be valid")];
        let pixels = graphics
            .render_textured_particles_behind_depth_occluder(
                Some(&camera()),
                &texture,
                &mut particles,
            )
            .expect("occluded textured particle frame should render");
        let center = (32 * 64 + 32) * 4;
        assert!(
            pixels[center] < 40,
            "opaque depth must reject textured particle fragments: {:?}",
            &pixels[center..center + 4]
        );
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    fn fully_transparent_textured_particle_does_not_change_scene_color() {
        let mut graphics =
            HeadlessGraphicsContext::new(64, 64).expect("headless GPU should initialize");
        let texture = graphics
            .create_texture(1, 1, TextureColorSpace::Linear, &[255, 255, 255, 0])
            .expect("transparent sprite texture should upload");
        let mut particles = [TexturedParticleRenderInstance::new(
            [0.0; 3],
            1.5,
            [1.0; 4],
            1.0,
            ParticleSpriteRegion::full_texture(),
            8,
        )
        .expect("particle should be valid")];
        let pixels = graphics
            .render_textured_particles_and_read_pixels(Some(&camera()), &texture, &mut particles)
            .expect("transparent textured particle should render");
        let center = (32 * 64 + 32) * 4;
        assert!(
            pixels[center] < 40,
            "transparent sprite must preserve scene clear color: {:?}",
            &pixels[center..center + 4]
        );
    }
}
