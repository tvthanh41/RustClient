// WGSL 2D Sprite Quad Shader for Võ Lâm Truyền Kỳ 2 (2021 Client Rebuilt)
//
// Renders batched 2.5D isometric sprites (.spr frames, UI elements, ground shadows)
// with viewport projection, color tinting, and time-of-day ambient lighting.

struct CameraUniform {
    viewport_size: vec2<f32>,
    _padding: vec2<f32>,
    ambient_rgba: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(0) @binding(1)
var t_diffuse: texture_2d<f32>;

@group(0) @binding(2)
var s_diffuse: sampler;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) depth_z: f32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Transform screen pixel space [0.0..viewport_w, 0.0..viewport_h]
    // to Normalized Device Coordinates (NDC):
    // X: [-1.0, 1.0] (left to right)
    // Y: [1.0, -1.0] (top to bottom, inverted for 2D screen space)
    let ndc_x = (model.position.x / camera.viewport_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (model.position.y / camera.viewport_size.y) * 2.0;

    out.clip_position = vec4<f32>(ndc_x, ndc_y, clamp(model.depth_z, 0.0, 1.0), 1.0);
    out.uv = model.uv;
    out.color = model.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    let final_rgb = tex_color.rgb * in.color.rgb * camera.ambient_rgba.rgb;
    let final_a = tex_color.a * in.color.a * camera.ambient_rgba.a;
    return vec4<f32>(final_rgb, final_a);
}

@fragment
fn fs_alpha_test(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    // represent3.dll 0x10004561 sets D3DRS_ALPHAREF = 0x00 (never 0x80/0.5); 5/255 discards near-zero alpha fringe; see docs/evidence/engine-perf-and-graphics-parity-audit.md
    const ALPHA_TEST_REF: f32 = 5.0 / 255.0;
    if (tex_color.a <= ALPHA_TEST_REF) {
        discard;
    }
    let final_rgb = tex_color.rgb * in.color.rgb * camera.ambient_rgba.rgb;
    let final_a = tex_color.a * in.color.a * camera.ambient_rgba.a;
    return vec4<f32>(final_rgb, final_a);
}

