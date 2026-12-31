use std::sync::Arc;

use wgpu::util::DeviceExt;
use wgpu::{
    Adapter, AdapterInfo, Color, CompositeAlphaMode, Device, DeviceDescriptor, Features, Instance,
    Limits, LoadOp, PowerPreference, PresentMode, Queue, RenderPassColorAttachment,
    RenderPassDescriptor, RequestAdapterOptions, StoreOp, Surface, SurfaceCapabilities,
    SurfaceConfiguration, SurfaceError, TextureFormat, TextureUsages,
};
use zyne_math::{Camera3d, Transform3d};
use zyne_platform::PlatformWindow;

use crate::{
    BloomSettings, FrameOutcome, GpuMaterial, GpuTexture, GraphicsError, LightingData,
    MaterialData,
    bloom_pipeline::BloomPipeline,
    mesh::{GpuMesh, MeshBounds, MeshData, MeshRenderBatch},
    particles::{
        ParticlePipeline, ParticleRenderInstance, TexturedParticlePipeline,
        TexturedParticleRenderInstance,
    },
    pipeline::CubePipeline,
    presentation::{HDR_FORMAT, HdrRenderTarget, PresentationPipeline, is_valid_exposure_ev},
    texture::TextureColorSpace,
};

fn merge_transformed_bounds(
    target: &mut Option<MeshBounds>,
    local_bounds: MeshBounds,
    transforms: &[Transform3d],
) {
    for transform in transforms {
        let world_bounds = local_bounds.transformed(*transform);
        *target = Some((*target).map_or(world_bounds, |current| current.union(world_bounds)));
    }
}

const DEFAULT_CLEAR_COLOR: Color = Color {
    r: 0.055,
    g: 0.065,
    b: 0.085,
    a: 1.0,
};

fn select_texture_binding<'a, T>(texture: Option<&'a T>, fallback: &'a T) -> &'a T {
    texture.unwrap_or(fallback)
}

fn select_presentation_binding<'a, T>(bloom_enabled: bool, bloom: &'a T, scene: &'a T) -> &'a T {
    if bloom_enabled { bloom } else { scene }
}

#[derive(Default)]
struct FrameRenderOptions<'a> {
    camera: Option<&'a Camera3d>,
    transforms: Option<&'a [Transform3d]>,
    mesh: Option<&'a GpuMesh>,
    mesh_batches: Option<&'a [MeshRenderBatch<'a>]>,
    lighting: Option<&'a LightingData>,
    particles: Option<&'a mut [ParticleRenderInstance]>,
    textured_particles: Option<(&'a GpuTexture, &'a mut [TexturedParticleRenderInstance])>,
}

/// Owns the GPU connection, presentation surface, and frame lifecycle.
pub struct GraphicsContext {
    _instance: Instance,
    adapter: Adapter,
    adapter_info: AdapterInfo,
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    surface_config: SurfaceConfiguration,
    cube_pipeline: CubePipeline,
    particle_pipeline: ParticlePipeline,
    textured_particle_pipeline: TexturedParticlePipeline,
    hdr_target: HdrRenderTarget,
    bloom_pipeline: BloomPipeline,
    bloom_settings: BloomSettings,
    presentation_pipeline: PresentationPipeline,
    presentation_bind_group: wgpu::BindGroup,
    bloom_presentation_bind_group: wgpu::BindGroup,
    #[allow(dead_code)]
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    surface_suspended: bool,
}

impl GraphicsContext {
    /// Creates a compatible GPU device and configures the initial window surface.
    ///
    /// The surface owns a clone of the platform window handle, so its lifetime
    /// is independent of the temporary callback borrow.
    ///
    /// # Errors
    ///
    /// Returns a descriptive graphics error if surface, adapter, device, or
    /// surface configuration initialization fails.
    pub fn new(window: &PlatformWindow) -> Result<Self, GraphicsError> {
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Err(GraphicsError::ZeroSizedSurface);
        }

        let instance = Instance::default();
        let surface = instance
            .create_surface(Arc::new(window.clone()))
            .map_err(|error| GraphicsError::SurfaceCreation(error.to_string()))?;

        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .map_err(|error| GraphicsError::AdapterRequest(error.to_string()))?;

        let adapter_info = adapter.get_info();
        let hdr_format_features = adapter.get_texture_format_features(HDR_FORMAT);
        if !hdr_format_features
            .allowed_usages
            .contains(TextureUsages::RENDER_ATTACHMENT)
            || !hdr_format_features
                .allowed_usages
                .contains(TextureUsages::TEXTURE_BINDING)
        {
            return Err(GraphicsError::HdrFormatUnsupported);
        }

        let descriptor = DeviceDescriptor {
            label: Some("ZYNE GPU Device"),
            required_features: Features::empty(),
            required_limits: Limits::downlevel_defaults(),
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(|error| GraphicsError::DeviceRequest(error.to_string()))?;

        let capabilities = surface.get_capabilities(&adapter);
        let surface_config = build_surface_configuration(&capabilities, size.width, size.height)?;
        surface.configure(&device, &surface_config);
        let cube_pipeline = CubePipeline::new(&device, &queue, HDR_FORMAT);
        let particle_pipeline = ParticlePipeline::new(&device, HDR_FORMAT);
        let textured_particle_pipeline =
            TexturedParticlePipeline::new(&device, HDR_FORMAT, cube_pipeline.texture_layout());
        let hdr_target = HdrRenderTarget::new(&device, surface_config.width, surface_config.height);
        let bloom_pipeline =
            BloomPipeline::new(&device, surface_config.width, surface_config.height);
        let bloom_settings = BloomSettings::default();
        let presentation_pipeline = PresentationPipeline::new(&device, surface_config.format);
        let presentation_bind_group =
            presentation_pipeline.create_bind_group(&device, hdr_target.view());
        let bloom_presentation_bind_group =
            presentation_pipeline.create_bind_group(&device, bloom_pipeline.composite_view());
        let (depth_texture, depth_view) =
            create_depth_texture(&device, surface_config.width, surface_config.height);

        tracing::info!(
            adapter = %adapter_info.name,
            backend = ?adapter_info.backend,
            device_type = ?adapter_info.device_type,
            driver = %adapter_info.driver,
            width = surface_config.width,
            height = surface_config.height,
            format = ?surface_config.format,
            present_mode = ?surface_config.present_mode,
            "graphics context initialized"
        );

        Ok(Self {
            _instance: instance,
            adapter,
            adapter_info,
            device,
            queue,
            surface,
            surface_config,
            cube_pipeline,
            particle_pipeline,
            textured_particle_pipeline,
            hdr_target,
            bloom_pipeline,
            bloom_settings,
            presentation_pipeline,
            presentation_bind_group,
            bloom_presentation_bind_group,
            depth_texture,
            depth_view,
            surface_suspended: false,
        })
    }

    /// Uploads validated CPU mesh data into reusable GPU vertex and index buffers.
    ///
    /// # Errors
    ///
    /// Returns an error if a buffer exceeds device limits or the index count
    /// cannot be represented by the indexed draw API.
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
        let index_stride = u64::try_from(std::mem::size_of::<u32>())
            .map_err(|_| GraphicsError::MeshBufferTooLarge)?;
        let index_size = u64::try_from(data.indices().len())
            .map_err(|_| GraphicsError::MeshBufferTooLarge)?
            .checked_mul(index_stride)
            .ok_or(GraphicsError::MeshBufferTooLarge)?;

        if vertex_size > self.device.limits().max_buffer_size
            || index_size > self.device.limits().max_buffer_size
        {
            return Err(GraphicsError::MeshBufferTooLarge);
        }

        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Mesh Vertex Buffer"),
                contents: bytemuck::cast_slice(data.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Mesh Index Buffer"),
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

    /// Uploads tightly packed RGBA8 pixels into a reusable sampled GPU texture.
    ///
    /// Only linear and sRGB RGBA8 formats are accepted. The texture is owned by
    /// the returned handle and uses repeat addressing with linear filtering.
    ///
    /// # Errors
    ///
    /// Returns an error for unsupported formats, zero or oversized dimensions,
    /// or a pixel payload whose length does not exactly match RGBA8 dimensions.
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
            self.cube_pipeline.texture_layout(),
            width,
            height,
            color_space,
            pixels,
        )
    }

    /// Uploads renderer-facing material parameters for reuse across draws.
    #[must_use]
    pub fn create_material(&self, data: &MaterialData) -> GpuMaterial {
        let (buffer, bind_group) = self
            .cube_pipeline
            .create_material_bind_group(&self.device, data);
        GpuMaterial::new(buffer, bind_group)
    }

    /// Acquires a surface frame, clears it, submits GPU work, and presents it.
    ///
    /// Lost and outdated surfaces are reconfigured and retried once. A timeout
    /// skips the current frame; an out-of-memory condition is fatal.
    ///
    /// # Errors
    ///
    /// Returns an error when frame acquisition cannot recover or GPU memory is
    /// exhausted.
    pub fn render_frame(&mut self) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions::default())
    }

    /// Sets presentation exposure compensation in EV stops.
    ///
    /// Zero EV preserves the scene exposure. Positive values brighten the
    /// scene before tone mapping; negative values darken it. The supported
    /// range is -16 to +16 EV.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is non-finite or outside the supported range.
    pub fn set_exposure_ev(&mut self, exposure_ev: f32) -> Result<(), GraphicsError> {
        if !is_valid_exposure_ev(exposure_ev) {
            return Err(GraphicsError::InvalidExposure);
        }

        self.presentation_pipeline
            .set_exposure_ev(&self.queue, exposure_ev);
        Ok(())
    }

    /// Returns the current presentation exposure compensation in EV stops.
    #[must_use]
    pub const fn exposure_ev(&self) -> f32 {
        self.presentation_pipeline.exposure_ev()
    }

    /// Configures the optional HDR bloom stage. Bloom is disabled by default.
    pub fn set_bloom_settings(&mut self, settings: BloomSettings) {
        self.bloom_settings = settings;
    }

    /// Returns the current HDR bloom configuration.
    #[must_use]
    pub const fn bloom_settings(&self) -> BloomSettings {
        self.bloom_settings
    }

    /// Renders a frame using a caller-supplied camera.
    ///
    /// # Errors
    ///
    /// Returns an error when frame acquisition or GPU presentation fails.
    pub fn render_frame_with_camera(
        &mut self,
        camera: &Camera3d,
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera: Some(camera),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders all supplied transforms as instances of the built-in cube mesh.
    ///
    /// `None` camera uses the renderer's default camera. An empty transform
    /// slice clears the frame without drawing entities.
    ///
    /// # Errors
    ///
    /// Returns an error when the scene exceeds GPU instance-buffer limits or
    /// surface acquisition/presentation fails.
    pub fn render_frame_with_transforms(
        &mut self,
        camera: Option<&Camera3d>,
        transforms: &[Transform3d],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            transforms: Some(transforms),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders an uploaded mesh with one or more transforms using indexed drawing.
    ///
    /// The mesh must have been uploaded by this graphics context. All supplied
    /// transforms are submitted in a single instanced indexed draw call.
    ///
    /// # Errors
    ///
    /// Returns an error if the instance buffer exceeds device limits or frame
    /// acquisition/presentation fails.
    pub fn render_frame_with_mesh(
        &mut self,
        camera: Option<&Camera3d>,
        mesh: &GpuMesh,
        transforms: &[Transform3d],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            transforms: Some(transforms),
            mesh: Some(mesh),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders multiple uploaded meshes in one frame using instanced indexed draws.
    ///
    /// Each batch is drawn with its own contiguous range in the shared instance
    /// buffer. Empty batches are ignored; an empty batch list clears the frame.
    ///
    /// # Errors
    ///
    /// Returns an error if the combined instance buffer exceeds device limits
    /// or frame acquisition/presentation fails.
    pub fn render_frame_with_mesh_batches(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            mesh_batches: Some(batches),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders scene mesh batches using the supplied Blinn–Phong lighting snapshot.
    ///
    /// # Errors
    ///
    /// Returns an error if instance upload or frame acquisition/presentation fails.
    pub fn render_frame_with_mesh_batches_and_lighting(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            mesh_batches: Some(batches),
            lighting: Some(lighting),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders the built-in scene and a batch of camera-facing transparent particles.
    ///
    /// Particles are sorted back-to-front in view space. Equal-depth particles use
    /// their caller-supplied stable sort key as a deterministic tie-breaker.
    ///
    /// # Errors
    ///
    /// Returns an error when particle data is invalid, the instance buffer exceeds
    /// device limits, or frame acquisition/presentation fails.
    pub fn render_frame_with_particles(
        &mut self,
        camera: Option<&Camera3d>,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            particles: Some(particles),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders caller-supplied mesh batches and transparent particles in one frame.
    ///
    /// Opaque mesh batches render first; particles then render back-to-front into
    /// the same scene target while testing (but not writing) opaque depth.
    ///
    /// # Errors
    ///
    /// Returns an error when scene or particle buffers exceed device limits,
    /// particle data is invalid, or frame acquisition/presentation fails.
    pub fn render_frame_with_mesh_batches_and_particles(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            mesh_batches: Some(batches),
            lighting: Some(lighting),
            particles: Some(particles),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders one shared-texture batch of transparent camera-facing particles.
    /// The batch is sorted back-to-front and rendered after opaque scene geometry.
    ///
    /// # Errors
    ///
    /// Returns an error when particle upload exceeds device limits or frame presentation fails.
    pub fn render_frame_with_textured_particles(
        &mut self,
        camera: Option<&Camera3d>,
        texture: &GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            textured_particles: Some((texture, particles)),
            ..FrameRenderOptions::default()
        })
    }

    /// Renders opaque mesh batches followed by one shared-texture particle batch.
    ///
    /// Opaque geometry writes depth before textured particles test against it.
    ///
    /// # Errors
    ///
    /// Returns an error when scene or particle upload fails or frame presentation fails.
    pub fn render_frame_with_mesh_batches_and_textured_particles(
        &mut self,
        camera: Option<&Camera3d>,
        batches: &[MeshRenderBatch<'_>],
        lighting: &LightingData,
        texture: &GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
    ) -> Result<FrameOutcome, GraphicsError> {
        self.render_frame_internal(FrameRenderOptions {
            camera,
            mesh_batches: Some(batches),
            lighting: Some(lighting),
            textured_particles: Some((texture, particles)),
            ..FrameRenderOptions::default()
        })
    }
    // Keep frame acquisition, resource updates, command encoding, and presentation
    // together: splitting this lifecycle would obscure its ordering guarantees.
    #[allow(clippy::too_many_lines)]
    fn render_frame_internal(
        &mut self,
        options: FrameRenderOptions<'_>,
    ) -> Result<FrameOutcome, GraphicsError> {
        let FrameRenderOptions {
            camera,
            transforms,
            mesh,
            mesh_batches,
            lighting,
            particles,
            textured_particles,
        } = options;

        if self.surface_suspended {
            return Ok(FrameOutcome::Skipped);
        }

        let Some(frame) = self.acquire_frame()? else {
            return Ok(FrameOutcome::Skipped);
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Frame Command Encoder"),
            });

        encode_scene_passes(
            &self.device,
            &self.queue,
            &mut self.cube_pipeline,
            &mut encoder,
            self.hdr_target.view(),
            &self.depth_view,
            self.surface_config.width,
            self.surface_config.height,
            camera,
            transforms,
            mesh,
            mesh_batches,
            lighting,
        )?;

        if let Some(particles) = particles {
            self.particle_pipeline.encode(
                &self.device,
                &self.queue,
                &mut encoder,
                self.hdr_target.view(),
                &self.depth_view,
                self.surface_config.width,
                self.surface_config.height,
                camera,
                particles,
            )?;
        }

        if let Some((texture, particles)) = textured_particles {
            self.textured_particle_pipeline.encode(
                &self.device,
                &self.queue,
                &mut encoder,
                self.hdr_target.view(),
                &self.depth_view,
                self.surface_config.width,
                self.surface_config.height,
                camera,
                texture,
                particles,
            )?;
        }
        {
            self.bloom_pipeline.encode(
                &self.device,
                &self.queue,
                &mut encoder,
                self.hdr_target.view(),
                self.bloom_settings,
            );
            let color_attachments = [Some(RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: LoadOp::Clear(DEFAULT_CLEAR_COLOR),
                    store: StoreOp::Store,
                },
            })];
            let mut presentation_pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("ZYNE HDR Presentation Pass"),
                color_attachments: &color_attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            presentation_pass.set_pipeline(self.presentation_pipeline.pipeline());
            let presentation_bind_group = select_presentation_binding(
                self.bloom_settings.enabled(),
                &self.bloom_presentation_bind_group,
                &self.presentation_bind_group,
            );
            presentation_pass.set_bind_group(0, presentation_bind_group, &[]);
            presentation_pass.draw(0..3, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        frame.present();

        Ok(FrameOutcome::Presented)
    }

    fn acquire_frame(&mut self) -> Result<Option<wgpu::SurfaceTexture>, GraphicsError> {
        for attempt in 0..2 {
            match self.surface.get_current_texture() {
                Ok(frame) => return Ok(Some(frame)),
                Err(SurfaceError::Timeout) => {
                    tracing::debug!("surface acquisition timed out; skipping frame");
                    return Ok(None);
                }
                Err(SurfaceError::OutOfMemory) => {
                    return Err(GraphicsError::SurfaceOutOfMemory);
                }
                Err(error @ (SurfaceError::Lost | SurfaceError::Outdated)) => {
                    if attempt == 1 {
                        return Err(GraphicsError::SurfaceAcquisition(error.to_string()));
                    }

                    tracing::warn!(
                        %error,
                        "surface unavailable; reconfiguring before retry"
                    );
                    self.surface.configure(&self.device, &self.surface_config);
                }
                Err(error) => {
                    return Err(GraphicsError::SurfaceAcquisition(error.to_string()));
                }
            }
        }

        Err(GraphicsError::SurfaceAcquisition(
            "surface acquisition retry was exhausted".to_owned(),
        ))
    }

    /// Returns information about the selected physical GPU adapter.
    #[must_use]
    pub const fn adapter_info(&self) -> &AdapterInfo {
        &self.adapter_info
    }

    /// Returns the logical GPU device.
    #[must_use]
    pub const fn device(&self) -> &Device {
        &self.device
    }

    /// Returns the command submission queue for the logical GPU device.
    #[must_use]
    pub const fn queue(&self) -> &Queue {
        &self.queue
    }

    /// Returns the configured color format for the window surface.
    #[must_use]
    pub const fn surface_format(&self) -> TextureFormat {
        self.surface_config.format
    }

    /// Returns the configured physical surface dimensions.
    #[must_use]
    pub const fn surface_size(&self) -> (u32, u32) {
        (self.surface_config.width, self.surface_config.height)
    }

    /// Updates the configured surface dimensions after a native window resize.
    ///
    /// A zero-sized window (for example, while minimized) suspends surface
    /// configuration. The previous valid dimensions are retained and the
    /// surface is configured again when a non-zero size is received.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            if !self.surface_suspended {
                tracing::debug!(
                    width,
                    height,
                    "graphics surface suspended for zero-sized window"
                );
            }
            self.surface_suspended = true;
            return;
        }

        if !surface_resize_requires_configuration(
            self.surface_config.width,
            self.surface_config.height,
            self.surface_suspended,
            width,
            height,
        ) {
            return;
        }

        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);
        let (depth_texture, depth_view) = create_depth_texture(
            &self.device,
            self.surface_config.width,
            self.surface_config.height,
        );
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
        self.hdr_target = HdrRenderTarget::new(
            &self.device,
            self.surface_config.width,
            self.surface_config.height,
        );
        self.bloom_pipeline = BloomPipeline::new(&self.device, width, height);
        self.presentation_bind_group = self
            .presentation_pipeline
            .create_bind_group(&self.device, self.hdr_target.view());
        self.bloom_presentation_bind_group = self
            .presentation_pipeline
            .create_bind_group(&self.device, self.bloom_pipeline.composite_view());
        self.surface_suspended = false;

        tracing::info!(width, height, "graphics surface reconfigured");
    }

    /// Marks the surface unavailable while the native application is suspended.
    ///
    /// The next non-zero resize (including a resize with unchanged dimensions)
    /// reconfigures the surface before it is used again.
    pub fn suspend(&mut self) {
        self.surface_suspended = true;
    }

    /// Returns whether the surface is currently suspended.
    #[must_use]
    pub const fn is_surface_suspended(&self) -> bool {
        self.surface_suspended
    }

    /// Returns the selected adapter.
    #[must_use]
    pub const fn adapter(&self) -> &Adapter {
        &self.adapter
    }

    /// Returns the window presentation surface.
    #[must_use]
    pub const fn surface(&self) -> &Surface<'static> {
        &self.surface
    }
}

pub(crate) fn create_depth_texture(
    device: &Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ZYNE Main Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn surface_resize_requires_configuration(
    current_width: u32,
    current_height: u32,
    surface_suspended: bool,
    width: u32,
    height: u32,
) -> bool {
    width > 0
        && height > 0
        && (surface_suspended || current_width != width || current_height != height)
}

fn build_surface_configuration(
    capabilities: &SurfaceCapabilities,
    width: u32,
    height: u32,
) -> Result<SurfaceConfiguration, GraphicsError> {
    if width == 0 || height == 0 {
        return Err(GraphicsError::ZeroSizedSurface);
    }

    let format = capabilities
        .formats
        .iter()
        .copied()
        .find(TextureFormat::is_srgb)
        .or_else(|| capabilities.formats.first().copied())
        .ok_or(GraphicsError::NoSurfaceFormats)?;
    let present_mode = capabilities
        .present_modes
        .iter()
        .copied()
        .find(|mode| *mode == PresentMode::Fifo)
        .or_else(|| capabilities.present_modes.first().copied())
        .ok_or(GraphicsError::NoPresentModes)?;
    let alpha_mode = capabilities
        .alpha_modes
        .iter()
        .copied()
        .find(|mode| *mode == CompositeAlphaMode::Auto)
        .or_else(|| capabilities.alpha_modes.first().copied())
        .ok_or(GraphicsError::NoAlphaModes)?;

    Ok(SurfaceConfiguration {
        usage: TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        present_mode,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: Vec::new(),
    })
}

/// Encodes the shared shadow and HDR scene passes for windowed and headless rendering.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(crate) fn encode_scene_passes(
    device: &Device,
    queue: &Queue,
    cube_pipeline: &mut CubePipeline,
    encoder: &mut wgpu::CommandEncoder,
    hdr_view: &wgpu::TextureView,
    depth_view: &wgpu::TextureView,
    width: u32,
    height: u32,
    camera: Option<&Camera3d>,
    transforms: Option<&[Transform3d]>,
    mesh: Option<&GpuMesh>,
    mesh_batches: Option<&[MeshRenderBatch<'_>]>,
    lighting: Option<&LightingData>,
) -> Result<(), GraphicsError> {
    cube_pipeline.update_camera(queue, width, height, camera);
    cube_pipeline.update_lighting(queue, lighting);
    let joint_palette_offsets = cube_pipeline.update_joint_palettes(device, queue, mesh_batches)?;

    let batch_transforms = mesh_batches.map(|batches| {
        batches
            .iter()
            .flat_map(|batch| batch.transforms().iter().copied())
            .collect::<Vec<_>>()
    });
    let batch_matrices = mesh_batches
        .filter(|batches| batches.iter().any(|batch| batch.matrices().is_some()))
        .map(|batches| {
            batches
                .iter()
                .flat_map(|batch| {
                    batch.matrices().map_or_else(
                        || {
                            batch
                                .transforms()
                                .iter()
                                .map(|transform| (*transform).to_matrix())
                                .collect::<Vec<_>>()
                        },
                        <[[[f32; 4]; 4]]>::to_vec,
                    )
                })
                .collect::<Vec<_>>()
        });
    let frame_transforms = batch_transforms.as_deref().or(transforms);
    let frame_matrices = batch_matrices.as_deref();
    let shadow_bounds = if let Some(batches) = mesh_batches {
        let mut bounds = None;
        for batch in batches {
            if let Some(matrices) = batch.matrices() {
                for matrix in matrices {
                    let world_bounds = batch.mesh().bounds().transformed_by_matrix(*matrix);
                    bounds = Some(bounds.map_or(world_bounds, |current: MeshBounds| {
                        current.union(world_bounds)
                    }));
                }
            } else {
                merge_transformed_bounds(&mut bounds, batch.mesh().bounds(), batch.transforms());
            }
        }
        bounds
    } else if let Some(mesh) = mesh {
        let mut bounds = None;
        merge_transformed_bounds(&mut bounds, mesh.bounds(), frame_transforms.unwrap_or(&[]));
        bounds
    } else {
        let cube_bounds = MeshBounds::new([-0.7; 3], [0.7; 3]);
        let mut bounds = None;
        if let Some(transforms) = frame_transforms {
            merge_transformed_bounds(&mut bounds, cube_bounds, transforms);
        } else {
            bounds = Some(cube_bounds);
        }
        bounds
    };
    cube_pipeline.update_shadow_camera(queue, lighting, shadow_bounds);
    let instance_count =
        cube_pipeline.update_instances(device, queue, frame_transforms, frame_matrices)?;

    let mut batch_ranges = Vec::new();
    if let Some(batches) = mesh_batches {
        let mut first_instance = 0_u32;
        for (batch_index, batch) in batches.iter().enumerate() {
            let count = u32::try_from(batch.instance_count())
                .map_err(|_| GraphicsError::TooManyInstances)?;
            let end_instance = first_instance
                .checked_add(count)
                .ok_or(GraphicsError::TooManyInstances)?;
            if count > 0 {
                let joint_palette_offset = *joint_palette_offsets
                    .get(batch_index)
                    .ok_or(GraphicsError::TooManyInstances)?;
                batch_ranges.push((
                    batch.mesh(),
                    batch.material(),
                    batch.texture(),
                    joint_palette_offset,
                    first_instance..end_instance,
                ));
            }
            first_instance = end_instance;
        }
        if first_instance != instance_count {
            return Err(GraphicsError::TooManyInstances);
        }
    }

    {
        let mut shadow_pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("ZYNE Directional Shadow Pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: cube_pipeline.shadow_view(),
                depth_ops: Some(wgpu::Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        shadow_pass.set_pipeline(cube_pipeline.shadow_pipeline());
        shadow_pass.set_bind_group(0, cube_pipeline.shadow_camera_bind_group(), &[0]);
        shadow_pass.set_vertex_buffer(1, cube_pipeline.instance_buffer().slice(..));
        if !batch_ranges.is_empty() {
            for (mesh, _, _, joint_palette_offset, instances) in &batch_ranges {
                shadow_pass.set_bind_group(
                    0,
                    cube_pipeline.shadow_camera_bind_group(),
                    &[*joint_palette_offset],
                );
                shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer().slice(..));
                shadow_pass
                    .set_index_buffer(mesh.index_buffer().slice(..), wgpu::IndexFormat::Uint32);
                shadow_pass.draw_indexed(0..mesh.index_count(), 0, instances.clone());
            }
        } else if let Some(mesh) = mesh {
            shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer().slice(..));
            shadow_pass.set_index_buffer(mesh.index_buffer().slice(..), wgpu::IndexFormat::Uint32);
            shadow_pass.draw_indexed(0..mesh.index_count(), 0, 0..instance_count);
        } else if mesh_batches.is_none() {
            shadow_pass.set_vertex_buffer(0, cube_pipeline.vertex_buffer().slice(..));
            shadow_pass.draw(0..36, 0..instance_count);
        }
    }

    {
        let color_attachments = [Some(RenderPassColorAttachment {
            view: hdr_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: LoadOp::Clear(DEFAULT_CLEAR_COLOR),
                store: StoreOp::Store,
            },
        })];

        let mut render_pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("ZYNE 3D Cube Render Pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        render_pass.set_pipeline(cube_pipeline.pipeline());
        render_pass.set_bind_group(0, cube_pipeline.camera_bind_group(), &[0]);
        render_pass.set_bind_group(1, cube_pipeline.texture_bind_group(), &[]);
        render_pass.set_bind_group(2, cube_pipeline.lighting_bind_group(), &[]);
        render_pass.set_vertex_buffer(1, cube_pipeline.instance_buffer().slice(..));
        if !batch_ranges.is_empty() {
            for (mesh, material, texture, joint_palette_offset, instances) in &batch_ranges {
                render_pass.set_bind_group(
                    0,
                    cube_pipeline.camera_bind_group(),
                    &[*joint_palette_offset],
                );
                render_pass.set_bind_group(
                    1,
                    select_texture_binding(
                        texture.map(GpuTexture::bind_group),
                        cube_pipeline.texture_bind_group(),
                    ),
                    &[],
                );
                render_pass.set_bind_group(
                    3,
                    material.map_or_else(
                        || cube_pipeline.default_material_bind_group(),
                        |value| value.bind_group(),
                    ),
                    &[],
                );
                render_pass.set_vertex_buffer(0, mesh.vertex_buffer().slice(..));
                render_pass
                    .set_index_buffer(mesh.index_buffer().slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..mesh.index_count(), 0, instances.clone());
            }
        } else if let Some(mesh) = mesh {
            render_pass.set_bind_group(3, cube_pipeline.default_material_bind_group(), &[]);
            render_pass.set_vertex_buffer(0, mesh.vertex_buffer().slice(..));
            render_pass.set_index_buffer(mesh.index_buffer().slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(0..mesh.index_count(), 0, 0..instance_count);
        } else if mesh_batches.is_none() {
            render_pass.set_bind_group(3, cube_pipeline.default_material_bind_group(), &[]);
            render_pass.set_vertex_buffer(0, cube_pipeline.vertex_buffer().slice(..));
            render_pass.draw(0..36, 0..instance_count);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use wgpu::{
        CompositeAlphaMode, PresentMode, SurfaceCapabilities, TextureFormat, TextureUsages,
    };

    use super::build_surface_configuration;
    use crate::GraphicsError;

    fn sample_capabilities() -> SurfaceCapabilities {
        SurfaceCapabilities {
            usages: TextureUsages::RENDER_ATTACHMENT,
            formats: vec![TextureFormat::Bgra8Unorm, TextureFormat::Bgra8UnormSrgb],
            present_modes: vec![PresentMode::Immediate, PresentMode::Fifo],
            alpha_modes: vec![CompositeAlphaMode::Opaque, CompositeAlphaMode::Auto],
        }
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    #[allow(clippy::too_many_lines)]
    fn headless_scene_pass_isolates_joint_skinning_palettes_per_batch() {
        use std::sync::mpsc;
        use wgpu::util::DeviceExt;
        use wgpu::{DeviceDescriptor, Instance, MapMode, PollType, RequestAdapterOptions};
        use zyne_math::{Camera3d, Transform3d};

        use crate::mesh::{GpuMesh, MeshBounds, MeshRenderBatch, MeshVertex};
        use crate::pipeline::CubePipeline;
        use crate::texture::{TextureColorSpace, create_gpu_texture};

        const WIDTH: u32 = 64;
        const HEIGHT: u32 = 64;

        pollster::block_on(async {
            let instance = Instance::default();
            let adapter = match instance
                .request_adapter(&RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                })
                .await
            {
                Ok(adapter) => adapter,
                Err(error) => panic!(
                    "GPU pixel regression requires a headless adapter; test was explicitly enabled but no adapter is available: {error}"
                ),
            };

            println!("ZYNE selected wgpu adapter: {:?}", adapter.get_info());

            let (device, queue) = adapter
                .request_device(&DeviceDescriptor {
                    label: Some("ZYNE Headless Scene Render Test Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    ..Default::default()
                })
                .await
                .expect("headless render test device should initialize");

            let target_format = wgpu::TextureFormat::Rgba8Unorm;
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ZYNE Headless Scene Color Target"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let depth = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ZYNE Headless Scene Depth Target"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

            let mut pipeline = CubePipeline::new(&device, &queue, target_format);
            let vertices = [
                MeshVertex::new([-0.9, -0.9, 0.0], [1.0; 3], [0.0, 1.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [0, 0, 0, 0, 1, 0, 0, 0],
                        [0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0],
                    ),
                MeshVertex::new([0.9, -0.9, 0.0], [1.0; 3], [1.0, 1.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [0, 0, 0, 0, 1, 0, 0, 0],
                        [0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0],
                    ),
                MeshVertex::new([0.0, 0.9, 0.0], [1.0; 3], [0.5, 0.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [0, 0, 0, 0, 1, 0, 0, 0],
                        [0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0],
                    ),
            ];
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Headless Triangle Vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let indices = [0_u32, 1, 2];
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ZYNE Headless Triangle Indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            let mesh = GpuMesh::new(
                vertex_buffer,
                index_buffer,
                3,
                MeshBounds::new([-0.9, -0.9, 0.0], [0.9, 0.9, 0.0]),
            );
            let material_data = crate::MaterialData::new([1.0; 3], [1.0; 3], [0.0; 3], 16.0);
            let (material_buffer, material_bind_group) =
                pipeline.create_material_bind_group(&device, &material_data);
            let material = crate::GpuMaterial::new(material_buffer, material_bind_group);
            let texture = create_gpu_texture(
                &device,
                &queue,
                pipeline.texture_layout(),
                1,
                1,
                TextureColorSpace::Linear,
                &[255, 0, 0, 255],
            )
            .expect("solid red test texture should upload");
            let transforms = [Transform3d::identity()];
            let identity_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            let positive_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ];
            let negative_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [-1.0, 0.0, 0.0, 1.0],
            ];
            let positive_palette = crate::JointPalette::new(&[identity_joint, positive_joint])
                .expect("positive headless skinning palette should be valid");
            let negative_palette = crate::JointPalette::new(&[identity_joint, negative_joint])
                .expect("negative headless skinning palette should be valid");
            let batches = [
                MeshRenderBatch::with_material_and_texture(&mesh, &transforms, &material, &texture)
                    .with_joint_palette(&positive_palette),
                MeshRenderBatch::with_material_and_texture(&mesh, &transforms, &material, &texture)
                    .with_joint_palette(&negative_palette),
            ];
            let camera = Camera3d::new(
                [0.0, 0.0, 3.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                45.0_f32.to_radians(),
                1.0,
                0.1,
                100.0,
            )
            .expect("headless test camera should be valid");
            let mut lighting = crate::LightingData::with_ambient([0.05; 3]);
            // The first directional light owns the shadow map. Keep its diffuse
            // contribution at zero so this regression isolates the unshadowed
            // direct-light path of the second directional light.
            lighting.directional_lights = vec![
                crate::lighting::DirectionalLightData {
                    direction: [0.0, -1.0, 0.0],
                    color: [1.0; 3],
                    intensity: 1.0,
                },
                crate::lighting::DirectionalLightData {
                    direction: [0.0, 0.0, -1.0],
                    color: [1.0; 3],
                    intensity: 1.0,
                },
            ];
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Headless Scene Render Encoder"),
            });
            super::encode_scene_passes(
                &device,
                &queue,
                &mut pipeline,
                &mut encoder,
                &target_view,
                &depth_view,
                WIDTH,
                HEIGHT,
                Some(&camera),
                None,
                None,
                Some(&batches),
                Some(&lighting),
            )
            .expect("production scene passes should encode");

            let bytes_per_row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ZYNE Headless Scene Pixel Readback"),
                size: u64::from(bytes_per_row) * u64::from(HEIGHT),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bytes_per_row),
                        rows_per_image: Some(HEIGHT),
                    },
                },
                wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit([encoder.finish()]);

            let slice = readback.slice(..);
            let (sender, receiver) = mpsc::channel();
            slice.map_async(MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
            device
                .poll(PollType::Wait)
                .expect("headless scene render should complete");
            receiver
                .recv()
                .expect("headless scene map callback should run")
                .expect("headless scene readback should map");
            let (center_pixel, negative_palette_pixel, positive_palette_pixel) = {
                let mapped = slice.get_mapped_range();
                let pixel_at = |x: usize, y: usize| {
                    let offset = y * bytes_per_row as usize + x * 4;
                    [
                        mapped[offset],
                        mapped[offset + 1],
                        mapped[offset + 2],
                        mapped[offset + 3],
                    ]
                };
                (
                    pixel_at(WIDTH as usize / 2, HEIGHT as usize / 2),
                    pixel_at(WIDTH as usize / 2 - 13, HEIGHT as usize / 2),
                    pixel_at(WIDTH as usize / 2 + 13, HEIGHT as usize / 2),
                )
            };
            readback.unmap();

            assert!(
                center_pixel[0] < 32,
                "independent joint translations should leave the original center clear, got {center_pixel:?}"
            );
            for (label, pixel) in [
                ("negative", negative_palette_pixel),
                ("positive", positive_palette_pixel),
            ] {
                assert!(
                    pixel[0] > 80 && pixel[1] < 32 && pixel[2] < 32,
                    "{label} batch should render its own skinned red triangle, got {pixel:?}"
                );
            }
        });
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
    #[allow(clippy::too_many_lines)]
    fn headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output() {
        use std::sync::mpsc;
        use wgpu::util::DeviceExt;
        use wgpu::{DeviceDescriptor, Instance, MapMode, PollType, RequestAdapterOptions};
        use zyne_math::{Camera3d, Transform3d};

        use crate::mesh::{GpuMesh, MeshBounds, MeshRenderBatch, MeshVertex};
        use crate::pipeline::CubePipeline;
        use crate::texture::{TextureColorSpace, create_gpu_texture};

        const WIDTH: u32 = 64;
        const HEIGHT: u32 = 64;

        pollster::block_on(async {
            let instance = Instance::default();
            let adapter = match instance
                .request_adapter(&RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                })
                .await
            {
                Ok(adapter) => adapter,
                Err(error) => panic!(
                    "GPU shadow regression requires a headless adapter; test was explicitly enabled but no adapter is available: {error}"
                ),
            };

            println!("ZYNE selected wgpu adapter: {:?}", adapter.get_info());

            let (device, queue) = adapter
                .request_device(&DeviceDescriptor {
                    label: Some("ZYNE Headless Shadow Test Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    ..Default::default()
                })
                .await
                .expect("headless shadow test device should initialize");

            let target_format = wgpu::TextureFormat::Rgba8Unorm;
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ZYNE Headless Shadow Color Target"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let depth = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ZYNE Headless Shadow Depth Target"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

            let mut pipeline = CubePipeline::new(&device, &queue, target_format);
            let create_mesh = |label: &str,
                               vertices: &[MeshVertex],
                               indices: &[u32],
                               bounds: MeshBounds| {
                let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                GpuMesh::new(
                    vertex_buffer,
                    index_buffer,
                    u32::try_from(indices.len()).expect("test mesh index count should fit u32"),
                    bounds,
                )
            };

            // The receiver is a broad +Z-facing plane. A top-down camera sees
            // both the caster and the offset shadow region without overlap.
            let receiver_vertices = [
                MeshVertex::new([-1.5, -1.5, 0.0], [1.0; 3], [0.0, 1.0], [0.0, 0.0, 1.0]),
                MeshVertex::new([1.5, -1.5, 0.0], [1.0; 3], [1.0, 1.0], [0.0, 0.0, 1.0]),
                MeshVertex::new([1.5, 1.5, 0.0], [1.0; 3], [1.0, 0.0], [0.0, 0.0, 1.0]),
                MeshVertex::new([-1.5, 1.5, 0.0], [1.0; 3], [0.0, 0.0], [0.0, 0.0, 1.0]),
            ];
            let receiver_mesh = create_mesh(
                "ZYNE Shadow Receiver Plane",
                &receiver_vertices,
                &[0, 1, 2, 0, 2, 3],
                MeshBounds::new([-1.5, -1.5, 0.0], [1.5, 1.5, 0.0]),
            );

            // The small triangle sits one unit above the receiver. The light
            // rays travel diagonally (+X, -Z), shifting its shadow to +X.
            let caster_vertices = [
                MeshVertex::new([-0.25, -0.25, 0.0], [1.0; 3], [0.0, 1.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [1, 0, 0, 0, 0, 0, 0, 0],
                        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    ),
                MeshVertex::new([0.25, -0.25, 0.0], [1.0; 3], [1.0, 1.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [1, 0, 0, 0, 0, 0, 0, 0],
                        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    ),
                MeshVertex::new([0.0, 0.25, 0.0], [1.0; 3], [0.5, 0.0], [0.0, 0.0, 1.0])
                    .with_joint_influences(
                        [1, 0, 0, 0, 0, 0, 0, 0],
                        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    ),
            ];
            let caster_mesh = create_mesh(
                "ZYNE Directional Shadow Caster",
                &caster_vertices,
                &[0, 1, 2],
                MeshBounds::new([-0.25, -0.25, 0.0], [0.25, 0.25, 0.0]),
            );

            let material_data = crate::MaterialData::new([1.0; 3], [1.0; 3], [0.0; 3], 16.0);
            let (material_buffer, material_bind_group) =
                pipeline.create_material_bind_group(&device, &material_data);
            let material = crate::GpuMaterial::new(material_buffer, material_bind_group);
            let texture = create_gpu_texture(
                &device,
                &queue,
                pipeline.texture_layout(),
                1,
                1,
                TextureColorSpace::Linear,
                &[255, 0, 0, 255],
            )
            .expect("solid red shadow test texture should upload");

            let receiver_transforms = [Transform3d::identity()];
            let caster_transforms =
                [
                    Transform3d::new([0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                        .expect("shadow caster transform should be valid"),
                ];
            let receiver_batch = MeshRenderBatch::with_material_and_texture(
                &receiver_mesh,
                &receiver_transforms,
                &material,
                &texture,
            );
            let identity_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            let positive_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.5, 0.0, 0.0, 1.0],
            ];
            let negative_joint = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [-0.5, 0.0, 0.0, 1.0],
            ];
            let positive_palette = crate::JointPalette::new(&[identity_joint, positive_joint])
                .expect("positive shadow skinning palette should be valid");
            let negative_palette = crate::JointPalette::new(&[identity_joint, negative_joint])
                .expect("negative shadow skinning palette should be valid");
            let positive_caster_batch = MeshRenderBatch::with_material_and_texture(
                &caster_mesh,
                &caster_transforms,
                &material,
                &texture,
            )
            .with_joint_palette(&positive_palette);
            let negative_caster_batch = MeshRenderBatch::with_material_and_texture(
                &caster_mesh,
                &caster_transforms,
                &material,
                &texture,
            )
            .with_joint_palette(&negative_palette);

            let camera = Camera3d::new(
                [0.0, 0.0, 4.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                45.0_f32.to_radians(),
                1.0,
                0.1,
                100.0,
            )
            .expect("headless shadow test camera should be valid");
            let mut lighting = crate::LightingData::with_ambient([0.05; 3]);
            lighting.directional_lights = vec![crate::lighting::DirectionalLightData {
                direction: [0.5, 0.0, -1.0],
                color: [1.0; 3],
                intensity: 1.0,
            }];

            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Headless Shadow Render Encoder"),
            });
            super::encode_scene_passes(
                &device,
                &queue,
                &mut pipeline,
                &mut encoder,
                &target_view,
                &depth_view,
                WIDTH,
                HEIGHT,
                Some(&camera),
                None,
                None,
                Some(&[receiver_batch, negative_caster_batch, positive_caster_batch]),
                Some(&lighting),
            )
            .expect("production shadow and scene passes should encode");

            let bytes_per_row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ZYNE Headless Shadow Pixel Readback"),
                size: u64::from(bytes_per_row) * u64::from(HEIGHT),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bytes_per_row),
                        rows_per_image: Some(HEIGHT),
                    },
                },
                wgpu::Extent3d {
                    width: WIDTH,
                    height: HEIGHT,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit([encoder.finish()]);

            let slice = readback.slice(..);
            let (sender, receiver) = mpsc::channel();
            slice.map_async(MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
            device
                .poll(PollType::Wait)
                .expect("headless shadow render should complete");
            receiver
                .recv()
                .expect("headless shadow map callback should run")
                .expect("headless shadow readback should map");

            // Independent joint translations move the two caster shadows to
            // opposite sides of the original projected shadow center.
            let (negative_shadow_pixel, positive_shadow_pixel, lit_pixel) = {
                let mapped = slice.get_mapped_range();
                let pixel_at = |x: usize, y: usize| {
                    let offset = y * bytes_per_row as usize + x * 4;
                    [
                        mapped[offset],
                        mapped[offset + 1],
                        mapped[offset + 2],
                        mapped[offset + 3],
                    ]
                };
                (pixel_at(32, 32), pixel_at(52, 32), pixel_at(20, 32))
            };
            readback.unmap();

            assert!(
                lit_pixel[0] > 80,
                "unoccluded receiver pixel should remain directly illuminated, got {lit_pixel:?}"
            );
            for (label, shadow_pixel) in [
                ("negative-palette", negative_shadow_pixel),
                ("positive-palette", positive_shadow_pixel),
            ] {
                assert!(
                    lit_pixel[0] > shadow_pixel[0] + 40,
                    "{label} caster should create an independently positioned shadow; shadow={shadow_pixel:?}, lit={lit_pixel:?}"
                );
            }
        });
    }

    #[test]
    fn textured_batch_selects_its_texture_binding() {
        let texture = "material texture bind group";
        let fallback = "checker fallback bind group";

        let selected = super::select_texture_binding(Some(&texture), &fallback);

        assert_eq!(selected, &texture);
    }

    #[test]
    fn untextured_batch_selects_checker_fallback_binding() {
        let fallback = "checker fallback bind group";

        let selected: &&str = super::select_texture_binding(None, &fallback);

        assert_eq!(selected, &fallback);
    }

    #[test]
    fn resize_requires_reconfiguration_when_dimensions_change() {
        assert!(super::surface_resize_requires_configuration(
            1280, 720, false, 1920, 1080
        ));
    }

    #[test]
    fn resize_skips_reconfiguration_when_dimensions_are_unchanged() {
        assert!(!super::surface_resize_requires_configuration(
            1280, 720, false, 1280, 720
        ));
    }

    #[test]
    fn resize_reconfigures_after_surface_suspension_even_at_same_dimensions() {
        assert!(super::surface_resize_requires_configuration(
            1280, 720, true, 1280, 720
        ));
    }

    #[test]
    fn resize_does_not_configure_zero_sized_surface() {
        assert!(!super::surface_resize_requires_configuration(
            1280, 720, false, 0, 720
        ));
        assert!(!super::surface_resize_requires_configuration(
            1280, 720, false, 1280, 0
        ));
    }

    #[test]
    fn prefers_srgb_fifo_and_automatic_alpha_when_available() {
        let config = build_surface_configuration(&sample_capabilities(), 1280, 720)
            .expect("sample surface capabilities should produce a valid configuration");

        assert_eq!(config.format, TextureFormat::Bgra8UnormSrgb);
        assert_eq!(config.present_mode, PresentMode::Fifo);
        assert_eq!(config.alpha_mode, CompositeAlphaMode::Auto);
        assert_eq!((config.width, config.height), (1280, 720));
        assert_eq!(config.desired_maximum_frame_latency, 2);
    }

    #[test]
    fn falls_back_to_first_supported_surface_capabilities() {
        let capabilities = SurfaceCapabilities {
            usages: TextureUsages::RENDER_ATTACHMENT,
            formats: vec![TextureFormat::Bgra8Unorm],
            present_modes: vec![PresentMode::Immediate],
            alpha_modes: vec![CompositeAlphaMode::Opaque],
        };

        let config = build_surface_configuration(&capabilities, 640, 480)
            .expect("non-empty surface capabilities should produce a valid configuration");

        assert_eq!(config.format, TextureFormat::Bgra8Unorm);
        assert_eq!(config.present_mode, PresentMode::Immediate);
        assert_eq!(config.alpha_mode, CompositeAlphaMode::Opaque);
    }

    #[test]
    fn rejects_zero_sized_surface() {
        let result = build_surface_configuration(&sample_capabilities(), 0, 720);

        assert_eq!(result, Err(GraphicsError::ZeroSizedSurface));
    }

    #[test]
    fn rejects_empty_surface_formats() {
        let mut capabilities = sample_capabilities();
        capabilities.formats.clear();

        let result = build_surface_configuration(&capabilities, 1280, 720);

        assert_eq!(result, Err(GraphicsError::NoSurfaceFormats));
    }

    #[test]
    fn rejects_empty_presentation_modes() {
        let mut capabilities = sample_capabilities();
        capabilities.present_modes.clear();

        let result = build_surface_configuration(&capabilities, 1280, 720);

        assert_eq!(result, Err(GraphicsError::NoPresentModes));
    }

    #[test]
    fn rejects_empty_alpha_modes() {
        let mut capabilities = sample_capabilities();
        capabilities.alpha_modes.clear();

        let result = build_surface_configuration(&capabilities, 1280, 720);

        assert_eq!(result, Err(GraphicsError::NoAlphaModes));
    }

    #[test]
    fn disabled_bloom_selects_the_original_hdr_presentation_binding() {
        let scene = "original HDR presentation";
        let bloom = "bloom composite presentation";
        assert_eq!(
            super::select_presentation_binding(false, &bloom, &scene),
            &scene
        );
        assert_eq!(
            super::select_presentation_binding(true, &bloom, &scene),
            &bloom
        );
    }
}

