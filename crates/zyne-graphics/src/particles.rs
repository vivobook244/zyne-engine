//! Camera-facing, alpha-blended GPU particle billboards.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use zyne_math::Camera3d;

/// One renderer-facing particle. The caller supplies a stable key used to
/// break equal-depth sorting ties deterministically.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleRenderInstance {
    center: [f32; 3],
    size: f32,
    color: [f32; 4],
    sort_key: u64,
}

impl ParticleRenderInstance {
    /// Creates a particle with a world-space center, diameter, linear RGBA,
    /// and stable identity key.
    ///
    /// # Errors
    ///
    /// Returns `GraphicsError::InvalidParticleInstance` for non-finite
    /// coordinates/colors, non-positive size, negative RGB, or alpha outside
    /// the inclusive zero-to-one range.
    pub fn new(
        center: [f32; 3],
        size: f32,
        color: [f32; 4],
        sort_key: u64,
    ) -> Result<Self, crate::GraphicsError> {
        if !center.iter().all(|value| value.is_finite())
            || !size.is_finite()
            || size <= 0.0
            || !color.iter().all(|value| value.is_finite())
            || color[..3].iter().any(|value| *value < 0.0)
            || !(0.0..=1.0).contains(&color[3])
        {
            return Err(crate::GraphicsError::InvalidParticleInstance);
        }
        Ok(Self {
            center,
            size,
            color,
            sort_key,
        })
    }

    /// Returns the world-space particle center.
    #[must_use]
    pub const fn center(&self) -> [f32; 3] {
        self.center
    }

    /// Returns the particle diameter in world units.
    #[must_use]
    pub const fn size(&self) -> f32 {
        self.size
    }

    /// Returns linear RGBA color.
    #[must_use]
    pub const fn color(&self) -> [f32; 4] {
        self.color
    }

    /// Returns the stable sorting identity supplied by the caller.
    #[must_use]
    pub const fn sort_key(&self) -> u64 {
        self.sort_key
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ParticleGpuInstance {
    center_size: [f32; 4],
    color: [f32; 4],
}

impl From<ParticleRenderInstance> for ParticleGpuInstance {
    fn from(value: ParticleRenderInstance) -> Self {
        Self {
            center_size: [
                value.center[0],
                value.center[1],
                value.center[2],
                value.size,
            ],
            color: value.color,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ParticleCameraUniform {
    view_projection: [[f32; 4]; 4],
    camera_right: [f32; 4],
    camera_up: [f32; 4],
}

const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4
];

/// Owns the alpha-blended billboard pipeline and its reusable instance buffer.
pub(super) struct ParticlePipeline {
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    staging: Vec<ParticleGpuInstance>,
}

impl ParticlePipeline {
    #[allow(clippy::too_many_lines)]
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ZYNE Particle Billboard Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/particles.wgsl").into()),
        });
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ZYNE Particle Camera Uniform"),
            size: std::mem::size_of::<ParticleCameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ZYNE Particle Camera Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<ParticleCameraUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ZYNE Particle Camera Bind Group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ZYNE Particle Billboard Pipeline Layout"),
            bind_group_layouts: &[&camera_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ZYNE Particle Billboard Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ParticleGpuInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &INSTANCE_ATTRIBUTES,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ZYNE Particle Instance Buffer"),
            contents: bytemuck::bytes_of(&ParticleGpuInstance::zeroed()),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        Self {
            pipeline,
            camera_buffer,
            camera_bind_group,
            instance_buffer,
            instance_capacity: 1,
            staging: Vec::with_capacity(1),
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        camera: Option<&Camera3d>,
        particles: &mut [ParticleRenderInstance],
    ) -> Result<(), crate::GraphicsError> {
        if particles.is_empty() {
            return Ok(());
        }
        if width == 0 || height == 0 {
            return Ok(());
        }

        let default_camera;
        let camera = if let Some(camera) = camera {
            camera
        } else {
            #[allow(clippy::cast_precision_loss)]
            let aspect = width as f32 / height as f32;
            default_camera = Camera3d::new(
                [4.0, 2.8, 4.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                55.0_f32.to_radians(),
                aspect,
                0.1,
                100.0,
            )
            .expect("built-in particle camera must be valid");
            &default_camera
        };

        let view = camera.view_matrix();
        let right = [view[0][0], view[1][0], view[2][0]];
        let up = [view[0][1], view[1][1], view[2][1]];
        let uniform = ParticleCameraUniform {
            view_projection: camera.view_projection_matrix(),
            camera_right: [right[0], right[1], right[2], 0.0],
            camera_up: [up[0], up[1], up[2], 0.0],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        let position = camera.position();
        let target = camera.target();
        let forward = normalize(sub(target, position));
        sort_back_to_front(particles, position, forward);

        let count =
            u32::try_from(particles.len()).map_err(|_| crate::GraphicsError::TooManyParticles)?;
        let required_bytes = u64::try_from(particles.len())
            .map_err(|_| crate::GraphicsError::TooManyParticles)?
            .checked_mul(std::mem::size_of::<ParticleGpuInstance>() as u64)
            .ok_or(crate::GraphicsError::TooManyParticles)?;
        let maximum_buffer_size = device.limits().max_buffer_size;
        if required_bytes > maximum_buffer_size {
            return Err(crate::GraphicsError::TooManyParticles);
        }
        if particles.len() > self.instance_capacity {
            let rounded_capacity = particles
                .len()
                .checked_next_power_of_two()
                .unwrap_or(particles.len());
            let rounded_bytes = u64::try_from(rounded_capacity)
                .map_err(|_| crate::GraphicsError::TooManyParticles)?
                .checked_mul(std::mem::size_of::<ParticleGpuInstance>() as u64)
                .ok_or(crate::GraphicsError::TooManyParticles)?;
            let (capacity, byte_size) = if rounded_bytes <= maximum_buffer_size {
                (rounded_capacity, rounded_bytes)
            } else {
                (particles.len(), required_bytes)
            };
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ZYNE Particle Instance Buffer"),
                size: byte_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = capacity;
            self.staging
                .reserve(capacity.saturating_sub(self.staging.len()));
        }
        self.staging.clear();
        self.staging
            .extend(particles.iter().copied().map(ParticleGpuInstance::from));
        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.staging),
        );

        let color_attachments = [Some(wgpu::RenderPassColorAttachment {
            view: color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Transparent Particle Pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        pass.draw(0..6, 0..count);
        Ok(())
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(vector: [f32; 3]) -> [f32; 3] {
    let length = dot(vector, vector).sqrt();
    [vector[0] / length, vector[1] / length, vector[2] / length]
}

fn sort_back_to_front(
    particles: &mut [ParticleRenderInstance],
    camera_position: [f32; 3],
    camera_forward: [f32; 3],
) {
    particles.sort_by(|a, b| {
        let depth_a = dot(sub(a.center, camera_position), camera_forward);
        let depth_b = dot(sub(b.center, camera_position), camera_forward);
        depth_b
            .total_cmp(&depth_a)
            .then_with(|| a.sort_key.cmp(&b.sort_key))
    });
}

/// A normalized texture sub-rectangle used by a textured particle sprite.
///
/// Coordinates use a top-left origin: minimum is the upper-left UV and
/// maximum is the lower-right UV. Both corners must lie in the inclusive
/// zero-to-one range and describe a non-empty rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleSpriteRegion {
    minimum: [f32; 2],
    maximum: [f32; 2],
}

impl ParticleSpriteRegion {
    /// Creates a normalized, non-empty sprite UV rectangle.
    ///
    /// # Errors
    ///
    /// Returns `GraphicsError::InvalidParticleSpriteRegion` when a coordinate
    /// is non-finite, outside zero-to-one, or the rectangle has no area.
    pub fn new(minimum: [f32; 2], maximum: [f32; 2]) -> Result<Self, crate::GraphicsError> {
        if !minimum
            .iter()
            .chain(maximum.iter())
            .all(|value| value.is_finite())
            || minimum.iter().any(|value| !(0.0..=1.0).contains(value))
            || maximum.iter().any(|value| !(0.0..=1.0).contains(value))
            || minimum[0] >= maximum[0]
            || minimum[1] >= maximum[1]
        {
            return Err(crate::GraphicsError::InvalidParticleSpriteRegion);
        }
        Ok(Self { minimum, maximum })
    }

    /// Returns the upper-left UV coordinate.
    #[must_use]
    pub const fn minimum(&self) -> [f32; 2] {
        self.minimum
    }

    /// Returns the lower-right UV coordinate.
    #[must_use]
    pub const fn maximum(&self) -> [f32; 2] {
        self.maximum
    }

    /// Returns the full-texture region.
    #[must_use]
    pub const fn full_texture() -> Self {
        Self {
            minimum: [0.0, 0.0],
            maximum: [1.0, 1.0],
        }
    }
}

/// One renderer-facing textured particle. A batch uses one shared GPU texture;
/// callers retain a stable identity key for deterministic depth-sort ties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexturedParticleRenderInstance {
    center: [f32; 3],
    size: f32,
    tint: [f32; 4],
    opacity: f32,
    region: ParticleSpriteRegion,
    sort_key: u64,
}

impl TexturedParticleRenderInstance {
    /// Creates a textured billboard using linear tint and independent opacity.
    /// Texture RGB is decoded according to the uploaded texture color space;
    /// sampled alpha remains linear. Tint RGB multiplies sampled linear RGB,
    /// while tint alpha and opacity multiply sampled alpha.
    ///
    /// # Errors
    ///
    /// Returns [`crate::GraphicsError::InvalidParticleInstance`] when the center,
    /// size, tint, or opacity contains invalid values.
    pub fn new(
        center: [f32; 3],
        size: f32,
        tint: [f32; 4],
        opacity: f32,
        region: ParticleSpriteRegion,
        sort_key: u64,
    ) -> Result<Self, crate::GraphicsError> {
        if !center.iter().all(|value| value.is_finite())
            || !size.is_finite()
            || size <= 0.0
            || !tint.iter().all(|value| value.is_finite())
            || tint[..3].iter().any(|value| *value < 0.0)
            || !(0.0..=1.0).contains(&tint[3])
            || !opacity.is_finite()
            || !(0.0..=1.0).contains(&opacity)
        {
            return Err(crate::GraphicsError::InvalidParticleInstance);
        }
        Ok(Self {
            center,
            size,
            tint,
            opacity,
            region,
            sort_key,
        })
    }

    #[must_use]
    pub const fn center(&self) -> [f32; 3] {
        self.center
    }

    #[must_use]
    pub const fn size(&self) -> f32 {
        self.size
    }

    #[must_use]
    pub const fn tint(&self) -> [f32; 4] {
        self.tint
    }

    #[must_use]
    pub const fn opacity(&self) -> f32 {
        self.opacity
    }

    #[must_use]
    pub const fn region(&self) -> ParticleSpriteRegion {
        self.region
    }

    #[must_use]
    pub const fn sort_key(&self) -> u64 {
        self.sort_key
    }
}

#[cfg(test)]
mod tests {
    use super::{ParticleRenderInstance, TexturedParticleRenderInstance, sort_back_to_front};

    #[test]
    fn textured_particle_instance_validates_tint_and_opacity() {
        let region = super::ParticleSpriteRegion::full_texture();
        let particle = TexturedParticleRenderInstance::new(
            [1.0, 2.0, 3.0],
            0.75,
            [0.5, 0.75, 1.0, 0.8],
            0.6,
            region,
            99,
        )
        .expect("valid textured particle should be accepted");
        assert_eq!(particle.center(), [1.0, 2.0, 3.0]);
        assert_eq!(particle.size(), 0.75);
        assert_eq!(particle.tint(), [0.5, 0.75, 1.0, 0.8]);
        assert_eq!(particle.opacity(), 0.6);
        assert_eq!(particle.region(), region);
        assert_eq!(particle.sort_key(), 99);
        assert!(
            TexturedParticleRenderInstance::new([0.0; 3], 1.0, [1.0; 4], f32::NAN, region, 0,)
                .is_err()
        );
        assert!(
            TexturedParticleRenderInstance::new([0.0; 3], 1.0, [1.0; 4], 1.1, region, 0,).is_err()
        );
        assert!(
            TexturedParticleRenderInstance::new(
                [0.0; 3],
                1.0,
                [1.0, -0.1, 1.0, 1.0],
                1.0,
                region,
                0,
            )
            .is_err()
        );
    }

    use zyne_math::Camera3d;

    #[test]
    fn particle_sprite_region_validates_normalized_non_empty_uvs() {
        let region = super::ParticleSpriteRegion::new([0.25, 0.1], [0.75, 0.9])
            .expect("valid sprite region should be accepted");
        assert_eq!(region.minimum(), [0.25, 0.1]);
        assert_eq!(region.maximum(), [0.75, 0.9]);
        assert_eq!(
            super::ParticleSpriteRegion::full_texture(),
            super::ParticleSpriteRegion::new([0.0, 0.0], [1.0, 1.0])
                .expect("full texture UVs should be valid")
        );
        assert!(super::ParticleSpriteRegion::new([-0.1, 0.0], [1.0, 1.0]).is_err());
        assert!(super::ParticleSpriteRegion::new([0.0, 0.0], [1.1, 1.0]).is_err());
        assert!(super::ParticleSpriteRegion::new([0.5, 0.0], [0.5, 1.0]).is_err());
        assert!(super::ParticleSpriteRegion::new([0.0, f32::NAN], [1.0, 1.0]).is_err());
    }

    #[test]
    fn particle_instance_rejects_invalid_geometry_and_color() {
        assert!(ParticleRenderInstance::new([0.0; 3], 0.0, [1.0; 4], 0).is_err());
        assert!(ParticleRenderInstance::new([f32::NAN, 0.0, 0.0], 1.0, [1.0; 4], 0).is_err());
        assert!(ParticleRenderInstance::new([0.0; 3], 1.0, [1.0, -0.1, 0.0, 1.0], 0).is_err());
        assert!(ParticleRenderInstance::new([0.0; 3], 1.0, [1.0, 1.0, 1.0, 1.1], 0).is_err());
    }

    #[test]
    fn particle_sort_is_back_to_front_with_stable_identity_ties() {
        let camera = Camera3d::new(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            60.0_f32.to_radians(),
            1.0,
            0.1,
            100.0,
        )
        .expect("test camera should be valid");
        let mut particles = [
            ParticleRenderInstance::new([0.0, 0.0, 2.0], 1.0, [1.0; 4], 20)
                .expect("particle input should be valid"),
            ParticleRenderInstance::new([0.0, 0.0, 5.0], 1.0, [1.0; 4], 30)
                .expect("particle input should be valid"),
            ParticleRenderInstance::new([0.0, 0.0, 5.0], 1.0, [1.0; 4], 10)
                .expect("particle input should be valid"),
        ];
        sort_back_to_front(&mut particles, camera.position(), [0.0, 0.0, 1.0]);
        assert_eq!(particles.map(|particle| particle.sort_key()), [10, 30, 20]);
    }

    #[test]
    fn particle_shader_parses_and_passes_wgsl_validation() {
        let source = include_str!("shaders/particles.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .expect("particles.wgsl should parse as valid WGSL syntax");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("particles.wgsl should pass Naga semantic validation");
    }

    #[test]
    fn particle_instance_accepts_finite_linear_rgba() {
        let particle =
            ParticleRenderInstance::new([1.0, 2.0, 3.0], 0.5, [2.0, 0.5, 0.25, 0.75], 42)
                .expect("valid particle should be accepted");
        assert_eq!(particle.center(), [1.0, 2.0, 3.0]);
        assert_eq!(particle.size(), 0.5);
        assert_eq!(particle.sort_key(), 42);
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct TexturedParticleGpuInstance {
    center_size: [f32; 4],
    tint: [f32; 4],
    uv_rect: [f32; 4],
    params: [f32; 4],
}

impl From<TexturedParticleRenderInstance> for TexturedParticleGpuInstance {
    fn from(value: TexturedParticleRenderInstance) -> Self {
        let minimum = value.region.minimum();
        let maximum = value.region.maximum();
        Self {
            center_size: [
                value.center[0],
                value.center[1],
                value.center[2],
                value.size,
            ],
            tint: value.tint,
            uv_rect: [minimum[0], minimum[1], maximum[0], maximum[1]],
            params: [value.opacity, 0.0, 0.0, 0.0],
        }
    }
}

const TEXTURED_INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];

/// Owns the single-texture alpha-blended billboard pipeline.
pub(super) struct TexturedParticlePipeline {
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    staging: Vec<TexturedParticleGpuInstance>,
}

impl TexturedParticlePipeline {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        texture_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ZYNE Textured Particle Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("shaders/textured_particles.wgsl").into(),
            ),
        });
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ZYNE Textured Particle Camera Uniform"),
            size: std::mem::size_of::<ParticleCameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ZYNE Textured Particle Camera Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<ParticleCameraUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ZYNE Textured Particle Camera Bind Group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ZYNE Textured Particle Pipeline Layout"),
            bind_group_layouts: &[&camera_layout, texture_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ZYNE Textured Particle Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TexturedParticleGpuInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &TEXTURED_INSTANCE_ATTRIBUTES,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ZYNE Textured Particle Instance Buffer"),
            contents: bytemuck::bytes_of(&TexturedParticleGpuInstance::zeroed()),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        Self {
            pipeline,
            camera_buffer,
            camera_bind_group,
            instance_buffer,
            instance_capacity: 1,
            staging: Vec::with_capacity(1),
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        camera: Option<&Camera3d>,
        texture: &crate::GpuTexture,
        particles: &mut [TexturedParticleRenderInstance],
    ) -> Result<(), crate::GraphicsError> {
        if particles.is_empty() || width == 0 || height == 0 {
            return Ok(());
        }
        let default_camera;
        let camera = if let Some(camera) = camera {
            camera
        } else {
            #[allow(clippy::cast_precision_loss)]
            let aspect = width as f32 / height as f32;
            default_camera = Camera3d::new(
                [4.0, 2.8, 4.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                55.0_f32.to_radians(),
                aspect,
                0.1,
                100.0,
            )
            .expect("built-in textured particle camera must be valid");
            &default_camera
        };
        let view = camera.view_matrix();
        let uniform = ParticleCameraUniform {
            view_projection: camera.view_projection_matrix(),
            camera_right: [view[0][0], view[1][0], view[2][0], 0.0],
            camera_up: [view[0][1], view[1][1], view[2][1], 0.0],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        let position = camera.position();
        let forward = normalize(sub(camera.target(), position));
        particles.sort_by(|a, b| {
            let da = dot(sub(a.center, position), forward);
            let db = dot(sub(b.center, position), forward);
            db.total_cmp(&da).then_with(|| a.sort_key.cmp(&b.sort_key))
        });
        let count =
            u32::try_from(particles.len()).map_err(|_| crate::GraphicsError::TooManyParticles)?;
        let required = u64::try_from(particles.len())
            .map_err(|_| crate::GraphicsError::TooManyParticles)?
            .checked_mul(std::mem::size_of::<TexturedParticleGpuInstance>() as u64)
            .ok_or(crate::GraphicsError::TooManyParticles)?;
        let maximum = device.limits().max_buffer_size;
        if required > maximum {
            return Err(crate::GraphicsError::TooManyParticles);
        }
        if particles.len() > self.instance_capacity {
            let rounded = particles
                .len()
                .checked_next_power_of_two()
                .unwrap_or(particles.len());
            let rounded_bytes = u64::try_from(rounded)
                .map_err(|_| crate::GraphicsError::TooManyParticles)?
                .checked_mul(std::mem::size_of::<TexturedParticleGpuInstance>() as u64)
                .ok_or(crate::GraphicsError::TooManyParticles)?;
            let (capacity, bytes) = if rounded_bytes <= maximum {
                (rounded, rounded_bytes)
            } else {
                (particles.len(), required)
            };
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ZYNE Textured Particle Instance Buffer"),
                size: bytes,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = capacity;
            self.staging
                .reserve(capacity.saturating_sub(self.staging.len()));
        }
        self.staging.clear();
        self.staging.extend(
            particles
                .iter()
                .copied()
                .map(TexturedParticleGpuInstance::from),
        );
        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.staging),
        );
        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Textured Particle Pass"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, texture.bind_group(), &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        pass.draw(0..6, 0..count);
        Ok(())
    }
}
