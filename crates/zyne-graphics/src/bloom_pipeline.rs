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
    #[cfg(test)]
    texture: wgpu::Texture,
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | if label == "ZYNE Bloom Composite Target" {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            #[cfg(test)]
            texture,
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

    #[cfg(test)]
    fn composite_texture(&self) -> &wgpu::Texture {
        &self.composite_target.texture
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
        // The blur shader only reads binding 0, but binding 1 is still part of
        // the bind group. Keep it away from the active render attachment to
        // avoid declaring simultaneous sampled/render usage of the same target.
        let horizontal_bind = bind(
            &self.extract_target.view,
            &self.extract_target.view,
            &self.horizontal_params,
        );
        let vertical_bind = bind(
            &self.blur_target.view,
            &self.blur_target.view,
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

#[cfg(test)]
mod gpu_pixel_tests {
    use super::BloomPipeline;
    use crate::BloomSettings;
    use std::sync::mpsc;
    use wgpu::{
        DeviceDescriptor, Instance, MapMode, PollType, RequestAdapterOptions, TextureDescriptor,
        TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    };

    const WIDTH: u32 = 16;
    const HEIGHT: u32 = 16;

    fn half_to_f32(value: u16) -> f32 {
        let sign = u32::from(value & 0x8000) << 16;
        let exponent = (value >> 10) & 0x1f;
        let fraction = u32::from(value & 0x03ff);
        let bits = match exponent {
            0 if fraction == 0 => sign,
            0 => {
                let mut mantissa = fraction;
                let mut shift = 0_u32;
                while mantissa & 0x0400 == 0 {
                    mantissa <<= 1;
                    shift += 1;
                }
                sign | ((127 - 15 - shift) << 23) | ((mantissa & 0x03ff) << 13)
            }
            0x1f => sign | 0x7f80_0000 | (fraction << 13),
            _ => sign | ((u32::from(exponent) + 112) << 23) | (fraction << 13),
        };
        f32::from_bits(bits)
    }

    #[allow(clippy::too_many_lines)]
    fn run_bloom(
        width: u32,
        height: u32,
        scene_pixels: &[[f32; 4]],
        intensity: f32,
    ) -> Vec<[f32; 4]> {
        pollster::block_on(async {
            let instance = Instance::default();
            let adapter = instance
                .request_adapter(&RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                })
                .await
                .expect("Mesa or another headless GPU adapter is required");
            let (device, queue) = adapter
                .request_device(&DeviceDescriptor {
                    label: Some("ZYNE Bloom Pixel Test Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    ..Default::default()
                })
                .await
                .expect("bloom test device should initialize");
            let scene = device.create_texture(&TextureDescriptor {
                label: Some("ZYNE Bloom Test HDR Scene"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba32Float,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &scene,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(scene_pixels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 16),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            let scene_view = scene.create_view(&TextureViewDescriptor::default());
            let bloom = BloomPipeline::new(&device, width, height);
            let settings = BloomSettings::new(true, 1.0, intensity).expect("valid bloom settings");
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ZYNE Bloom Pixel Test Encoder"),
            });
            bloom.encode(&device, &queue, &mut encoder, &scene_view, settings);
            let unpadded_row = width * 8;
            let padded_row = unpadded_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ZYNE Bloom HDR Readback"),
                size: u64::from(padded_row) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: bloom.composite_texture(),
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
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
                .expect("bloom GPU work should complete");
            receiver
                .recv()
                .expect("readback callback should run")
                .expect("HDR readback should map");
            let mapped = slice.get_mapped_range();
            let mut output = Vec::with_capacity((width * height) as usize);
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let offset = y * padded_row as usize + x * 8;
                    let channels = [
                        u16::from_le_bytes([mapped[offset], mapped[offset + 1]]),
                        u16::from_le_bytes([mapped[offset + 2], mapped[offset + 3]]),
                        u16::from_le_bytes([mapped[offset + 4], mapped[offset + 5]]),
                        u16::from_le_bytes([mapped[offset + 6], mapped[offset + 7]]),
                    ];
                    output.push(channels.map(half_to_f32));
                }
            }
            drop(mapped);
            readback.unmap();
            output
        })
    }

    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on Mesa lavapipe"]
    fn bloom_spreads_bright_pixels_rejects_dark_pixels_and_preserves_hdr() {
        let mut pixels = vec![[0.0, 0.0, 0.0, 1.0]; (WIDTH * HEIGHT) as usize];
        pixels[(8 * WIDTH + 8) as usize] = [8.0, 6.0, 4.0, 1.0];
        let output = run_bloom(WIDTH, HEIGHT, &pixels, 1.0);
        let at = |x: u32, y: u32| output[(y * WIDTH + x) as usize][0];
        assert!(
            at(8, 8) > 8.0,
            "HDR center should retain scene value and add bloom: {}",
            at(8, 8)
        );
        assert!(
            at(10, 8) > 0.01,
            "bloom should spread to neighboring pixels"
        );
        assert!(
            at(15, 15) < 0.001,
            "distant dark pixels should reject bloom"
        );

        let dark = vec![[0.1, 0.1, 0.1, 1.0]; (WIDTH * HEIGHT) as usize];
        let dark_output = run_bloom(WIDTH, HEIGHT, &dark, 1.0);
        assert!(
            dark_output.iter().all(|pixel| pixel[0] < 0.101),
            "sub-threshold scene must not produce bloom"
        );

        let low = run_bloom(WIDTH, HEIGHT, &pixels, 0.25);
        let high = run_bloom(WIDTH, HEIGHT, &pixels, 1.5);
        assert!(
            high[(8 * WIDTH + 8) as usize][0] > low[(8 * WIDTH + 8) as usize][0],
            "higher intensity should produce a stronger contribution"
        );
    }
    #[test]
    #[ignore = "requires a headless GPU adapter; run explicitly on Mesa lavapipe"]
    fn bloom_pipeline_handles_small_odd_and_resized_extents() {
        for (width, height) in [(1, 1), (3, 5), (17, 9), (64, 48)] {
            let pixels = vec![[2.0, 1.5, 1.0, 1.0]; (width * height) as usize];
            let output = run_bloom(width, height, &pixels, 0.65);
            assert_eq!(output.len(), (width * height) as usize);
            assert!(
                output.iter().flatten().all(|channel| channel.is_finite()),
                "bloom output must remain finite at {width}x{height}"
            );
        }
    }

}
