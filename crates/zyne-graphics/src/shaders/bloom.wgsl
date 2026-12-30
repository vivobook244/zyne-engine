struct VertexOutput {
    @builtin(position) position: vec4<f32>,
};

struct BloomParameters {
    threshold: f32,
    intensity: f32,
    horizontal: u32,
    _padding: u32,
};

@group(0) @binding(0)
var source_texture: texture_2d<f32>;

@group(0) @binding(1)
var bloom_texture: texture_2d<f32>;

@group(0) @binding(2)
var<uniform> parameters: BloomParameters;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var output: VertexOutput;
    output.position = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    return output;
}

fn luminance(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_extract(input: VertexOutput) -> @location(0) vec4<f32> {
    let output_pixel = vec2<u32>(input.position.xy);
    let source_size = textureDimensions(source_texture);
    let base = output_pixel * 2u;
    var accumulated = vec3<f32>(0.0);
    var samples = 0.0;

    for (var y = 0u; y < 2u; y += 1u) {
        for (var x = 0u; x < 2u; x += 1u) {
            let pixel = base + vec2<u32>(x, y);
            if (pixel.x < source_size.x && pixel.y < source_size.y) {
                let color = max(textureLoad(source_texture, vec2<i32>(pixel), 0).rgb, vec3<f32>(0.0));
                let brightness = luminance(color);
                let contribution = max(brightness - parameters.threshold, 0.0) / max(brightness, 0.00001);
                accumulated += color * contribution;
                samples += 1.0;
            }
        }
    }
    return vec4<f32>(accumulated / max(samples, 1.0), 1.0);
}

@fragment
fn fs_blur(input: VertexOutput) -> @location(0) vec4<f32> {
    let dimensions = textureDimensions(source_texture);
    let pixel = clamp(vec2<i32>(input.position.xy), vec2<i32>(0), vec2<i32>(dimensions) - vec2<i32>(1));
    let axis = select(vec2<i32>(0, 1), vec2<i32>(1, 0), parameters.horizontal != 0u);
    let maximum = vec2<i32>(dimensions) - vec2<i32>(1);
    let weights = array<f32, 5>(0.06136, 0.24477, 0.38774, 0.24477, 0.06136);
    var color = vec3<f32>(0.0);

    for (var index = 0; index < 5; index += 1) {
        let offset = index - 2;
        let sample_pixel = clamp(pixel + axis * offset, vec2<i32>(0), maximum);
        color += textureLoad(source_texture, sample_pixel, 0).rgb * weights[u32(index)];
    }
    return vec4<f32>(color, 1.0);
}

@fragment
fn fs_composite(input: VertexOutput) -> @location(0) vec4<f32> {
    let scene_size = textureDimensions(source_texture);
    let bloom_size = textureDimensions(bloom_texture);
    let scene_pixel = clamp(vec2<i32>(input.position.xy), vec2<i32>(0), vec2<i32>(scene_size) - vec2<i32>(1));
    let bloom_pixel = min(vec2<u32>(input.position.xy) / 2u, bloom_size - vec2<u32>(1));
    let scene = textureLoad(source_texture, scene_pixel, 0);
    let bloom = textureLoad(bloom_texture, vec2<i32>(bloom_pixel), 0).rgb;
    return vec4<f32>(scene.rgb + bloom * parameters.intensity, scene.a);
}
