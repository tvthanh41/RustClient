// WGSL Hardware-Skinned 3D Mesh Shader for Võ Lâm Truyền Kỳ 2 (2021 Client Rebuilt)
//
// Replaces Kingsoft's 10 fixed vs.1.1 assembly shaders from represent3.dll
// (VA 0x10117a90..0x1011bf10) with a modern unified hardware skeletal skinning pipeline.
//
// Supports:
// - Up to 4 bone influences per vertex with normalized blend weights.
// - Read-only storage buffer bone palette with per-draw bone_offset and bone_count.
// - Directional lighting + ambient lighting + per-model tint color.
// - Standard Opaque, AlphaTest (alpha <= 5/255 discard), AlphaBlend, and Additive rendering.

struct SceneUniforms {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>,
    ambient_color: vec4<f32>,
    diffuse_color: vec4<f32>,
};

struct GpuPointLight {
    pos_radius: vec4<f32>,
    color_intensity: vec4<f32>,
};

struct PointLightsUniform {
    count: vec4<u32>,
    lights: array<GpuPointLight, 8>,
};

struct ModelUniforms {
    world_transform: mat4x4<f32>,
    tint_color: vec4<f32>,
    bone_offset: u32,
    bone_count: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniforms;

@group(0) @binding(1)
var<uniform> point_lights: PointLightsUniform;

@group(1) @binding(0)
var<uniform> model_uniforms: ModelUniforms;

@group(1) @binding(1)
var<storage, read> bone_matrices: array<mat4x4<f32>>;

@group(1) @binding(2)
var t_diffuse: texture_2d<f32>;

@group(1) @binding(3)
var s_diffuse: sampler;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) bone_indices: vec4<u32>,
    @location(4) bone_weights: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) world_pos: vec3<f32>,
};

fn skin_matrix(idx: u32) -> mat4x4<f32> {
    if (idx < model_uniforms.bone_count) {
        return bone_matrices[model_uniforms.bone_offset + idx];
    }
    return mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
}

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    let pos4 = vec4<f32>(model.pos, 1.0);
    let norm4 = vec4<f32>(model.normal, 0.0);

    var skinned_pos = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var skinned_norm = vec3<f32>(0.0, 0.0, 0.0);

    let total_weight = model.bone_weights.x + model.bone_weights.y + model.bone_weights.z + model.bone_weights.w;

    if (total_weight > 0.0001) {
        // Accumulate up to 4 bone influences
        if (model.bone_weights.x > 0.0) {
            let m0 = skin_matrix(model.bone_indices.x);
            skinned_pos += (m0 * pos4) * model.bone_weights.x;
            skinned_norm += (m0 * norm4).xyz * model.bone_weights.x;
        }
        if (model.bone_weights.y > 0.0) {
            let m1 = skin_matrix(model.bone_indices.y);
            skinned_pos += (m1 * pos4) * model.bone_weights.y;
            skinned_norm += (m1 * norm4).xyz * model.bone_weights.y;
        }
        if (model.bone_weights.z > 0.0) {
            let m2 = skin_matrix(model.bone_indices.z);
            skinned_pos += (m2 * pos4) * model.bone_weights.z;
            skinned_norm += (m2 * norm4).xyz * model.bone_weights.z;
        }
        if (model.bone_weights.w > 0.0) {
            let m3 = skin_matrix(model.bone_indices.w);
            skinned_pos += (m3 * pos4) * model.bone_weights.w;
            skinned_norm += (m3 * norm4).xyz * model.bone_weights.w;
        }
    } else {
        // Unskinned static mesh
        skinned_pos = pos4;
        skinned_norm = model.normal;
    }

    // Apply model world transform
    let world_pos = model_uniforms.world_transform * vec4<f32>(skinned_pos.xyz, 1.0);
    let world_norm_vec = model_uniforms.world_transform * vec4<f32>(skinned_norm, 0.0);
    let n_len_sq = dot(world_norm_vec.xyz, world_norm_vec.xyz);
    let world_normal = select(vec3<f32>(0.0, 1.0, 0.0), world_norm_vec.xyz * inverseSqrt(n_len_sq), n_len_sq > 1e-12);

    out.clip_position = scene.view_proj * world_pos;
    out.world_normal = world_normal;
    out.uv = model.uv;
    out.tint = model_uniforms.tint_color;
    out.world_pos = world_pos.xyz;

    return out;
}

fn accumulate_point_lights(world_pos: vec3<f32>) -> vec3<f32> {
    var accum = vec3<f32>(0.0);
    let n = min(point_lights.count.x, 8u);
    for (var i = 0u; i < n; i = i + 1u) {
        let light = point_lights.lights[i];
        let radius = light.pos_radius.w;
        if (radius > 0.0) {
            let d = distance(world_pos, light.pos_radius.xyz);
            let att = clamp(1.0 - d / radius, 0.0, 1.0);
            accum += light.color_intensity.rgb * light.color_intensity.w * (att * att);
        }
    }
    return accum;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);

    // Directional lighting calculation: max(N . -L, 0.0)
    let n_dot_l = max(dot(in.world_normal, -scene.light_dir.xyz), 0.0);
    let point_light = accumulate_point_lights(in.world_pos);
    // represent3.dll .rdata 0x101180d0: min oD0, r0, c0.x
    let lighting = min(scene.ambient_color.rgb + scene.diffuse_color.rgb * n_dot_l + point_light, vec3<f32>(1.0));

    let final_rgb = tex_color.rgb * lighting * in.tint.rgb;
    let final_a = tex_color.a * in.tint.a;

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

    let n_dot_l = max(dot(in.world_normal, -scene.light_dir.xyz), 0.0);
    let point_light = accumulate_point_lights(in.world_pos);
    // represent3.dll .rdata 0x101180d0: min oD0, r0, c0.x
    let lighting = min(scene.ambient_color.rgb + scene.diffuse_color.rgb * n_dot_l + point_light, vec3<f32>(1.0));

    let final_rgb = tex_color.rgb * lighting * in.tint.rgb;
    let final_a = tex_color.a * in.tint.a;

    return vec4<f32>(final_rgb, final_a);
}

