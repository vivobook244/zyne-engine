//! Optional pre-ACES HDR bloom passes.
use wgpu::util::DeviceExt;

use crate::bloom::{BloomSettings, half_resolution_extent};
use crate::presentation::HDR_FORMAT;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BloomParameters {
    threshold: f32,
    intensity: f32,
    horizontal: u32,
    padding: u32,
}

struct BloomTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl BloomTarget {
    fn new(device: &wgpu::Device, width: u32, height: u32, label: &'static str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            _texture: texture,
            view,
        }
    }
}

/// Owns half-resolution ping-pong targets and fullscreen bloom pipelines.
pub(super) struct BloomPipeline {
    extract: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    extract_target: BloomTarget,
    blur_target: BloomTarget,
    composite_target: BloomTarget,
    extract_params: wgpu::Buffer,
    horizontal_params: wgpu::Buffer,
    vertical_params: wgpu::Buffer,
    composite_params: wgpu::Buffer,
}

impl BloomPipeline {
    // Pipeline creation intentionally keeps the tightly coupled GPU descriptors together.
    #[allow(clippy::too_many_lines)]
    pub(super) fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let (half_width, half_height) = half_resolution_extent(width, height)
            .expect("bloom targets require non-zero dimensions");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ZYNE Bloom Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ZYNE Bloom Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ZYNE Bloom Pipeline Layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let make_pipeline = |label, entry_point| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let make_uniform = |label, horizontal| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(&BloomParameters {
                    threshold: 1.0,
                    intensity: 0.65,
                    horizontal,
                    padding: 0,
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        Self {
            extract: make_pipeline("ZYNE Bloom Extraction Pipeline", "fs_extract"),
            blur: make_pipeline("ZYNE Bloom Blur Pipeline", "fs_blur"),
            composite: make_pipeline("ZYNE Bloom Composite Pipeline", "fs_composite"),
            layout,
            extract_target: BloomTarget::new(
                device,
                half_width,
                half_height,
                "ZYNE Bloom Extract Target",
            ),
            blur_target: BloomTarget::new(
                device,
                half_width,
                half_height,
                "ZYNE Bloom Blur Target",
            ),
            composite_target: BloomTarget::new(
                device,
                width,
                height,
                "ZYNE Bloom Composite Target",
            ),
            extract_params: make_uniform("ZYNE Bloom Extract Parameters", 0),
            horizontal_params: make_uniform("ZYNE Bloom Horizontal Blur Parameters", 1),
            vertical_params: make_uniform("ZYNE Bloom Vertical Blur Parameters", 0),
            composite_params: make_uniform("ZYNE Bloom Composite Parameters", 0),
        }
    }

    pub(super) fn composite_view(&self) -> &wgpu::TextureView {
        &self.composite_target.view
    }

    // Encoding order is significant: extraction, horizontal/vertical blur, then HDR composite.
    #[allow(clippy::too_many_lines)]
    pub(super) fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        settings: BloomSettings,
    ) {
        if !settings.enabled() {
            return;
        }
        let update = |buffer: &wgpu::Buffer, horizontal| {
            queue.write_buffer(
                buffer,
                0,
                bytemuck::bytes_of(&BloomParameters {
                    threshold: settings.threshold(),
                    intensity: settings.intensity(),
                    horizontal,
                    padding: 0,
                }),
            );
        };
        update(&self.extract_params, 0);
        update(&self.horizontal_params, 1);
        update(&self.vertical_params, 0);
        update(&self.composite_params, 0);

        let bind =
            |source: &wgpu::TextureView, bloom: &wgpu::TextureView, params: &wgpu::Buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ZYNE Bloom Pass Bind Group"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(bloom),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: params.as_entire_binding(),
                        },
                    ],
                })
            };
        let extract_bind = bind(scene, &self.blur_target.view, &self.extract_params);
        let horizontal_bind = bind(
            &self.extract_target.view,
            &self.blur_target.view,
            &self.horizontal_params,
        );
        let vertical_bind = bind(
            &self.blur_target.view,
            &self.extract_target.view,
            &self.vertical_params,
        );
        let composite_bind = bind(scene, &self.extract_target.view, &self.composite_params);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Bloom Bright Extraction Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.extract_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.extract);
        pass.set_bind_group(0, &extract_bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Bloom Horizontal Blur Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.blur_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.blur);
        pass.set_bind_group(0, &horizontal_bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Bloom Vertical Blur Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.extract_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.blur);
        pass.set_bind_group(0, &vertical_bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ZYNE Bloom HDR Composite Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.composite_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.composite);
        pass.set_bind_group(0, &composite_bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
