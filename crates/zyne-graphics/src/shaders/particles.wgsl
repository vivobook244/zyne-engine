struct Camera {
    view_projection: mat4x4<f32>,
    camera_right: vec4<f32>,
    camera_up: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

struct ParticleInput {
    @location(0) center_size: vec4<f32>,
    @location(1) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local_uv: vec2<f32>,
};

@vertex
fn vs_main(
    input: ParticleInput,
    @builtin(vertex_index) vertex_index: u32,
) -> VertexOutput {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5, -0.5),
        vec2<f32>( 0.5,  0.5),
        vec2<f32>(-0.5,  0.5),
    );
    let corner = corners[vertex_index];
    let world_position =
        input.center_size.xyz
        + camera.camera_right.xyz * (corner.x * input.center_size.w)
        + camera.camera_up.xyz * (corner.y * input.center_size.w);

    var output: VertexOutput;
    output.clip_position = camera.view_projection * vec4<f32>(world_position, 1.0);
    output.color = input.color;
    output.local_uv = corner + vec2<f32>(0.5, 0.5);
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Keep the billboard geometry square, but fade its corners to transparent
    // so untextured particles read as soft circular sprites instead of tiles.
    let centered_uv = (input.local_uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let radial_distance = length(centered_uv);
    let edge_alpha = 1.0 - smoothstep(0.72, 1.0, radial_distance);
    return vec4(input.color.rgb, input.color.a * edge_alpha);
}
