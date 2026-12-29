struct Camera {
    view_projection: mat4x4<f32>,
    camera_right: vec4<f32>,
    camera_up: vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var sprite_texture: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
struct ParticleInput {
    @location(0) center_size: vec4<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) uv_rect: vec4<f32>,
    @location(3) params: vec4<f32>,
};
struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tint: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) opacity: f32,
};
@vertex
fn vs_main(input: ParticleInput, @builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, -0.5), vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, 0.5), vec2<f32>(-0.5, 0.5),
    );
    let corner = corners[vertex_index];
    let world = input.center_size.xyz + camera.camera_right.xyz * (corner.x * input.center_size.w) + camera.camera_up.xyz * (corner.y * input.center_size.w);
    let local_uv = vec2<f32>(corner.x + 0.5, 0.5 - corner.y);
    var output: VertexOutput;
    output.clip_position = camera.view_projection * vec4<f32>(world, 1.0);
    output.tint = input.tint;
    output.uv = mix(input.uv_rect.xy, input.uv_rect.zw, local_uv);
    output.opacity = input.params.x;
    return output;
}
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let sampled = textureSample(sprite_texture, sprite_sampler, input.uv);
    return vec4<f32>(sampled.rgb * input.tint.rgb, sampled.a * input.tint.a * input.opacity);
}
