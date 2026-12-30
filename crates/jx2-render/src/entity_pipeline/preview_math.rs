fn build_look_at_lh_view(eye: [f32; 3], target: [f32; 3]) -> [[f32; 4]; 4] {
    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }
    fn norm3(v: [f32; 3]) -> [f32; 3] {
        let len = dot3(v, v).sqrt();
        if len > 1e-6 {
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        }
    }

    let z_axis = norm3(sub3(target, eye));
    let raw_x = cross3([0.0, 1.0, 0.0], z_axis);
    let x_axis = if dot3(raw_x, raw_x) > 1e-12 {
        norm3(raw_x)
    } else {
        norm3(cross3([0.0, 0.0, 1.0], z_axis))
    };
    let y_axis = cross3(z_axis, x_axis);

    [
        [x_axis[0], y_axis[0], z_axis[0], 0.0],
        [x_axis[1], y_axis[1], z_axis[1], 0.0],
        [x_axis[2], y_axis[2], z_axis[2], 0.0],
        [
            -dot3(x_axis, eye),
            -dot3(y_axis, eye),
            -dot3(z_axis, eye),
            1.0,
        ],
    ]
}

fn mul_mat4_col_major(proj: &[[f32; 4]; 4], view: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for col in 0..4 {
        for row in 0..4 {
            out[col][row] = proj[0][row] * view[col][0]
                + proj[1][row] * view[col][1]
                + proj[2][row] * view[col][2]
                + proj[3][row] * view[col][3];
        }
    }
    out
}

/// Builds a left-handed perspective View-Projection matrix (`z` in `[0, 1]` for `wgpu`)
/// in WGSL column-major layout (`m[col][row]`), matching `skinned_mesh.wgsl`.
pub fn build_preview_view_proj(
    eye: [f32; 3],
    target: [f32; 3],
    aspect: f32,
    fov_y_rad: f32,
    near: f32,
    far: f32,
) -> [[f32; 4]; 4] {
    let view = build_look_at_lh_view(eye, target);

    let y_scale = 1.0 / (fov_y_rad * 0.5).tan().max(1e-6);
    let x_scale = y_scale / aspect.max(1e-6);
    let depth_span = (far - near).max(1e-6);
    let zf_zn = far / depth_span;

    let proj: [[f32; 4]; 4] = [
        [x_scale, 0.0, 0.0, 0.0],
        [0.0, y_scale, 0.0, 0.0],
        [0.0, 0.0, zf_zn, 1.0],
        [0.0, 0.0, -near * zf_zn, 0.0],
    ];

    mul_mat4_col_major(&proj, &view)
}

/// Left-handed orthographic View-Projection (`D3DXMatrixLookAtLH` + `D3DXMatrixOrthoLH`, `represent3.dll 0x10027929..0x10027b29`).
pub fn build_preview_ortho_view_proj(
    eye: [f32; 3],
    target: [f32; 3],
    ortho_width: f32,
    ortho_height: f32,
    near: f32,
    far: f32,
) -> [[f32; 4]; 4] {
    let view = build_look_at_lh_view(eye, target);

    let x_scale = 2.0 / ortho_width.max(1e-3);
    let y_scale = 2.0 / ortho_height.max(1e-3);
    let z_scale = 1.0 / (far - near).max(1e-3);

    let proj: [[f32; 4]; 4] = [
        [x_scale, 0.0, 0.0, 0.0],
        [0.0, y_scale, 0.0, 0.0],
        [0.0, 0.0, z_scale, 0.0],
        [0.0, 0.0, -near * z_scale, 1.0],
    ];

    mul_mat4_col_major(&proj, &view)
}

/// Builds a column-major model-to-world matrix (`T_y(offset_y) * R_y(yaw_rad) * S(scale)`)
/// matching `skinned_mesh.wgsl` (`model_uniforms.world_transform * pos`).
pub fn build_preview_world_transform(yaw_rad: f32, scale: f32, offset_y: f32) -> [[f32; 4]; 4] {
    let (sin_y, cos_y) = yaw_rad.sin_cos();
    [
        [scale * cos_y, 0.0, -scale * sin_y, 0.0],
        [0.0, scale, 0.0, 0.0],
        [scale * sin_y, 0.0, scale * cos_y, 0.0],
        [0.0, offset_y, 0.0, 1.0],
    ]
}
