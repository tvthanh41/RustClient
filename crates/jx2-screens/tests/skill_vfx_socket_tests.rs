use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_render::{
    build_entity_world_transform, calculate_isometric_sort_key, mat4_mul, BlendMode,
    GraphicsContext, IsometricCamera, MeshFile, RenderConfig, SceneItem, SceneLayer, SkeletalPose,
    WorldMpsCoord, EFFECT_3E_MAGIC_3DE, MESH_MAGIC, MIN_MESH_HEADER_SIZE, SPR_MAGIC,
    Z_ELEVATION_SCREEN_FACTOR,
};
use jx2_screens::world_renderer::{build_3e_socket_world_transform, build_3e_world_transform};
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{
    dir64_to_yaw_radians, MissileRenderDescriptor, RenderFrame, SkillEffectRenderDescriptor,
    WorldSimulation,
};

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let root = std::env::temp_dir().join(format!(
            "jx2_skill_vfx_socket_test_{tag}_{}_{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).expect("create temp VFS root");
        let dir = Self { root };
        dir.write(
            "settings/npcs.txt",
            b"Name\tKind\tSeriesDef\tSeriesAtk\tLifeMax\tNpcResType\tWalkSpeed\r\nSTR_G_MAN_STD\t5\t0\t0\t1000\tManStd\t8\r\n",
        );
        dir.write(
            "settings/player/player_setting.ini",
            b"[Main]\r\nWalk=8\r\nRun=16\r\n",
        );
        dir.write(
            "settings/skill/skills.txt",
            b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\r\n1\tNormalAttack\t1\t20\t20\t80\t0\t0\t0\t0\t0\r\n",
        );
        dir.write(
            "settings/npcres/character_name_color.ini",
            b"[NPC]\r\nLEVEL_DIFF_1=-100,0xFFFFFFFF\r\nDEFAULT=0xFFFFFFFF\r\nTARGET=0xFFFF0000\r\n[PLAYER]\r\nFACTION_NONE=0xFFFFFFFF\r\n",
        );
        for tab in [
            "settings/npcres/人物类型.txt",
            "settings/npcres/普通npc资源.txt",
            "settings/npcres/普通npc资源信息.txt",
            "settings/npcres/基本动作表.txt",
            "settings/npcres/武器图形类型表.txt",
            "settings/npcres/无坐骑行为关联表.txt",
            "settings/npcres/有坐骑行为关联表.txt",
        ] {
            dir.write(tab, b"Name\tDir\r\n");
        }
        dir
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let full = self.root.join(rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).expect("create parent dirs");
        }
        std::fs::write(&full, bytes).expect("write fixture file");
    }

    fn vfs(&self) -> Arc<VirtualFileSystem> {
        Arc::new(VirtualFileSystem::new(&self.root, FindFileMode::DiskFirst))
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn build_solid_4x4_spr(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    for _ in 0..4 {
        frame_bytes.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }

    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_synthetic_static_mesh_bytes() -> Vec<u8> {
    let num_v = 3usize;
    let num_f = 1usize;
    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

    let pos_off = MIN_MESH_HEADER_SIZE as u32;
    let norm_off = pos_off + (num_v * 12) as u32;
    let uv_off = norm_off + (num_v * 12) as u32;
    let idx_off = uv_off + (num_v * 12) as u32;
    let attr_off = idx_off + (num_f * 12) as u32;
    let total = attr_off + (num_f * 4) as u32;

    out[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());
    out[0xa0..0xa4].copy_from_slice(&norm_off.to_le_bytes());
    out[0xa8..0xac].copy_from_slice(&uv_off.to_le_bytes());
    out[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());
    out[0xb8..0xbc].copy_from_slice(&attr_off.to_le_bytes());
    out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());

    out.resize(total as usize, 0);

    let positions: [[f32; 3]; 3] = [[-5.0, 0.0, 0.0], [5.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
    for (i, p) in positions.iter().enumerate() {
        let base = pos_off as usize + i * 12;
        out[base..base + 4].copy_from_slice(&p[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&p[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&p[2].to_le_bytes());
    }
    let indices: [u32; 3] = [0, 1, 2];
    for (i, idx) in indices.iter().enumerate() {
        let base = idx_off as usize + i * 4;
        out[base..base + 4].copy_from_slice(&idx.to_le_bytes());
    }
    out
}

fn build_synthetic_3e(
    emitter_type: u8,
    base_offset: [f32; 3],
    base_size: [f32; 2],
    spr_path: &[u8],
    mesh_path: Option<&[u8]>,
    track3_scale: Option<[f32; 3]>,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let def_size = if emitter_type == 6 { 440 } else { 144 };
    let mut emitter = vec![0u8; def_size];
    emitter[0] = emitter_type;
    emitter[4..9].copy_from_slice(b"emit0");
    emitter[0x24..0x28].copy_from_slice(&base_offset[0].to_le_bytes());
    emitter[0x28..0x2c].copy_from_slice(&base_offset[1].to_le_bytes());
    emitter[0x2c..0x30].copy_from_slice(&base_offset[2].to_le_bytes());
    emitter[0x30..0x34].copy_from_slice(&base_size[0].to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&base_size[1].to_le_bytes());
    emitter[0x3c..0x40].copy_from_slice(&8u32.to_le_bytes());
    emitter[0x40..0x44].copy_from_slice(&6u32.to_le_bytes());
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    if emitter_type == 6 {
        if let Some(mp) = mesh_path {
            emitter[0x90..0x90 + mp.len()].copy_from_slice(mp);
        }
    }
    out.extend_from_slice(&emitter);

    let k3 = u32::from(track3_scale.is_some());
    out.extend_from_slice(&0u32.to_le_bytes()); // k0 pos
    out.extend_from_slice(&0u32.to_le_bytes()); // k1 rot_y
    out.extend_from_slice(&0u32.to_le_bytes()); // k2 color
    out.extend_from_slice(&k3.to_le_bytes()); // k3 scale_xyz
    out.extend_from_slice(&0u32.to_le_bytes()); // k4 alpha
    out.extend_from_slice(&0u32.to_le_bytes()); // k5 extra
    if let Some(s) = track3_scale {
        out.extend_from_slice(&s[0].to_le_bytes());
        out.extend_from_slice(&s[1].to_le_bytes());
        out.extend_from_slice(&s[2].to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out
}

fn vec3_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn assert_approx(actual: f32, expected: f32, eps: f32, label: &str) {
    assert!(
        (actual - expected).abs() <= eps,
        "{label}: expected {expected}, got {actual} (diff {})",
        (actual - expected).abs()
    );
}

fn make_socket_world(
    entity_mps: WorldMpsCoord,
    dir: u8,
    scale_pct: f32,
    socket_local_pos: [f32; 3],
) -> [[f32; 4]; 4] {
    let entity_world =
        build_entity_world_transform(entity_mps, dir64_to_yaw_radians(dir), scale_pct);
    let local_socket = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [
            socket_local_pos[0],
            socket_local_pos[1],
            socket_local_pos[2],
            1.0,
        ],
    ];
    mat4_mul(&local_socket, &entity_world)
}

#[test]
fn build_3e_socket_world_transform_scales_by_060_and_places_at_hand_socket() {
    let entity_mps = WorldMpsCoord::new(500, 420, 0);
    let s_hl_local = [-18.0, 46.0, 6.0];
    let s_hl_world = make_socket_world(entity_mps, 0, 60.0, s_hl_local);

    let m = build_3e_socket_world_transform(s_hl_world, [0.0, 0.0, 0.0], 0.0, 0.0, [1.0, 1.0, 1.0]);

    // Translation matches S_HL world position (NOT unscaled overhead Z = 96).
    assert_approx(m[3][0], s_hl_world[3][0], 1e-4, "S_HL world X");
    assert_approx(m[3][1], s_hl_world[3][1], 1e-4, "S_HL world Y");
    assert_approx(m[3][2], s_hl_world[3][2], 1e-4, "S_HL world Z");
    assert!(
        m[3][2] < 40.0,
        "hand socket Z ({}) must be below overhead 96 MPS",
        m[3][2]
    );

    // RotZ(-π/2) maps local X -> socket -Y (vertical Z) and local Y -> socket +X (horizontal 0.60).
    assert_approx(m[0][0], 0.0, 1e-5, "row0.x");
    assert_approx(m[0][1], 0.0, 1e-5, "row0.y");
    assert_approx(m[0][2], -0.60, 1e-4, "row0.z (-0.60)");
    assert_approx(m[1][0], 0.60, 1e-4, "row1.x (+0.60)");
    assert_approx(m[1][1], 0.0, 1e-5, "row1.y");
    assert_approx(m[1][2], 0.0, 1e-5, "row1.z");
    assert_approx(m[2][0], 0.0, 1e-5, "row2.x");
    assert_approx(m[2][1], -0.60, 1e-4, "row2.y (-0.60)");
    assert_approx(m[2][2], 0.0, 1e-5, "row2.z");

    // Unbound transform has unscaled horizontal norm 1.0 (1.67x larger than 0.60 socket scale).
    let unbound = build_3e_world_transform((500, 420), 0, 0, [0.0, 0.0, 0.0], 0.0, 0.0, [1.0; 3]);
    let socket_horiz_scale = vec3_len([m[1][0], m[1][1], m[1][2]]);
    let unbound_horiz_scale = vec3_len([unbound[0][0], unbound[0][1], unbound[0][2]]);
    assert_approx(
        unbound_horiz_scale / socket_horiz_scale,
        1.0 / 0.60,
        1e-4,
        "unbound vs 60% socket scale ratio",
    );
}

#[test]
fn thong_ty_quyen_sfxpos6_dual_descriptors_emit_two_distinct_hand_draws() {
    let dir = TempVfsDir::new("dual_hands");
    dir.write(
        "image/effect/sfx/test_hand.spr",
        &build_solid_4x4_spr([255, 180, 40]),
    );
    dir.write(
        "image/effect/sfx/301_b_test.mesh",
        &build_synthetic_static_mesh_bytes(),
    );
    dir.write(
        "image/effect/sfx/301_b_test.3e",
        &build_synthetic_3e(
            6,
            [0.0, 0.0, 0.0],
            [1.0, 1.0],
            br"\image\effect\sfx\test_hand.spr",
            Some(br"\image\effect\sfx\301_b_test.mesh"),
            Some([1.0, 1.0, 1.0]),
        ),
    );

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));
    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world sim");
    let camera = IsometricCamera::new(256, 256);

    let entity_mps = WorldMpsCoord::new(500, 420, 0);
    let s_hl = make_socket_world(entity_mps, 0, 60.0, [-20.0, 45.0, 4.0]);
    let s_hr = make_socket_world(entity_mps, 0, 60.0, [20.0, 45.0, 4.0]);

    let mut frame = RenderFrame::default();
    for socket in [s_hl, s_hr] {
        frame.skill_effects.push(SkillEffectRenderDescriptor {
            raw_sfx_path: b"301_b_test.3e".to_vec(),
            world_mps: (500, 420),
            height: 0,
            elapsed_ms: 50.0,
            looping: true,
            crit: false,
            socket_world_transform: Some(socket),
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
    }

    let inputs = WorldRenderInputs {
        camera: &camera,
        region_grid: None,
        vfs: Some(&vfs),
        sim: &sim,
        render_frame: Some(&frame),
        map_generation: 0,
        local_pos_mps: None,
        local_attacking: false,
    };
    let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);

    let mesh_draws: Vec<_> = scene
        .items()
        .iter()
        .filter_map(|item| match &item.item {
            SceneItem::Mesh(m) => Some((item.layer, item.entity_id, m.world_transform)),
            SceneItem::Sprite(_) => None,
        })
        .collect();

    assert_eq!(
        mesh_draws.len(),
        2,
        "SFXPos == 6 dual descriptors must emit two distinct mesh draw calls"
    );
    assert_ne!(
        mesh_draws[0].1, mesh_draws[1].1,
        "left and right hand draws must carry distinct entity_ids"
    );
    assert_eq!(mesh_draws[0].0, SceneLayer::WorldEntity);
    assert_eq!(mesh_draws[1].0, SceneLayer::WorldEntity);

    let mut xs = [mesh_draws[0].2[3][0], mesh_draws[1].2[3][0]];
    xs.sort_by(f32::total_cmp);
    assert_approx(xs[0], s_hl[3][0], 1e-4, "left hand S_HL world X");
    assert_approx(xs[1], s_hr[3][0], 1e-4, "right hand S_HR world X");
    assert!(
        (xs[1] - xs[0]).abs() > 20.0,
        "S_HL and S_HR must resolve to distinct left/right world positions"
    );
    assert_approx(
        vec3_len([
            mesh_draws[0].2[1][0],
            mesh_draws[0].2[1][1],
            mesh_draws[0].2[1][2],
        ]),
        0.60,
        1e-4,
        "hand draw inherits 0.60 scale_pct",
    );
}

#[test]
fn track3_sz_non_uniform_scaling_preserved_and_zero_sz_culled_for_type3_and_type6() {
    let dir = TempVfsDir::new("track3_sz");
    dir.write(
        "image/effect/sfx/dot.spr",
        &build_solid_4x4_spr([80, 220, 255]),
    );
    dir.write(
        "image/effect/sfx/t6.mesh",
        &build_synthetic_static_mesh_bytes(),
    );
    dir.write(
        "image/effect/sfx/t3_nonuniform.3e",
        &build_synthetic_3e(
            3,
            [0.0, 0.0, 0.0],
            [12.0, 12.0],
            br"\image\effect\sfx\dot.spr",
            None,
            Some([1.5, 2.0, 3.5]),
        ),
    );
    dir.write(
        "image/effect/sfx/t6_nonuniform.3e",
        &build_synthetic_3e(
            6,
            [0.0, 0.0, 0.0],
            [1.0, 1.0],
            br"\image\effect\sfx\dot.spr",
            Some(br"\image\effect\sfx\t6.mesh"),
            Some([1.5, 2.0, 3.5]),
        ),
    );
    dir.write(
        "image/effect/sfx/t3_zero_sz.3e",
        &build_synthetic_3e(
            3,
            [0.0, 0.0, 0.0],
            [12.0, 12.0],
            br"\image\effect\sfx\dot.spr",
            None,
            Some([1.5, 2.0, 0.0]),
        ),
    );
    dir.write(
        "image/effect/sfx/t6_zero_sz.3e",
        &build_synthetic_3e(
            6,
            [0.0, 0.0, 0.0],
            [1.0, 1.0],
            br"\image\effect\sfx\dot.spr",
            Some(br"\image\effect\sfx\t6.mesh"),
            Some([1.5, 2.0, 0.0]),
        ),
    );

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));
    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world sim");
    let camera = IsometricCamera::new(256, 256);

    let run_one = |renderer: &mut WorldGpuRenderer, path: &[u8]| -> Vec<[[f32; 4]; 4]> {
        let mut frame = RenderFrame::default();
        frame.skill_effects.push(SkillEffectRenderDescriptor {
            raw_sfx_path: path.to_vec(),
            world_mps: (500, 420),
            height: 0,
            elapsed_ms: 0.0,
            looping: true,
            crit: false,
            socket_world_transform: None,
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
        let inputs = WorldRenderInputs {
            camera: &camera,
            region_grid: None,
            vfs: Some(&vfs),
            sim: &sim,
            render_frame: Some(&frame),
            map_generation: 0,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer
            .compose_scene_queue(&ctx, &inputs, &frame)
            .items()
            .iter()
            .filter_map(|item| match &item.item {
                SceneItem::Mesh(m) => Some(m.world_transform),
                SceneItem::Sprite(_) => None,
            })
            .collect()
    };

    // Unit sphere caches radius=1.0, so base_size[0]=12.0 is folded into world_transform scale.
    let mats_t3 = run_one(&mut renderer, b"t3_nonuniform.3e");
    assert_eq!(mats_t3.len(), 1, "type=3 should emit 1 mesh");
    assert_approx(
        vec3_len([mats_t3[0][0][0], mats_t3[0][0][1], mats_t3[0][0][2]]),
        12.0 * 1.5,
        1e-4,
        "type=3 radius * sx",
    );
    assert_approx(
        vec3_len([mats_t3[0][2][0], mats_t3[0][2][1], mats_t3[0][2][2]]),
        12.0 * 3.5,
        1e-4,
        "type=3 radius * sz (not sx)",
    );

    // See docs/evidence/skill-animation-and-3e-sfx-rendering.md (Addendum 2026-12-11, `0x10036724`):
    // type=6 passes `[sx, sy, sx]` to D3DXMatrixScaling and never uses `sz`.
    let mats_t6 = run_one(&mut renderer, b"t6_nonuniform.3e");
    assert_eq!(mats_t6.len(), 1, "type=6 should emit 1 mesh");
    assert_approx(
        vec3_len([mats_t6[0][0][0], mats_t6[0][0][1], mats_t6[0][0][2]]),
        1.5,
        1e-4,
        "type=6 sx",
    );
    assert_approx(
        vec3_len([mats_t6[0][2][0], mats_t6[0][2][1], mats_t6[0][2][2]]),
        1.5,
        1e-4,
        "type=6 z-scale uses sx",
    );

    assert!(
        run_one(&mut renderer, b"t3_zero_sz.3e").is_empty(),
        "type=3 with sz <= 0 must be culled"
    );
    assert_eq!(
        run_one(&mut renderer, b"t6_zero_sz.3e").len(),
        1,
        "type=6 with sz == 0 must render using [sx, sy, sx]"
    );
}

#[test]
fn heading_dir_rotates_directional_missiles_and_skill_effects() {
    // Cardinal headings must match build_entity_world_transform's dir64_to_yaw_radians basis.
    for dir in [0u8, 16, 32, 48] {
        let fx_m =
            build_3e_world_transform((500, 420), 0, dir, [0.0, 0.0, 0.0], 0.0, 0.0, [1.0; 3]);
        let ent_m = build_entity_world_transform(
            WorldMpsCoord::new(500, 420, 0),
            dir64_to_yaw_radians(dir),
            100.0,
        );
        for row in 0..4 {
            for col in 0..4 {
                // Unbound .3e VFX retains 1/Z_ELEVATION_SCREEN_FACTOR on up-axis Z, whereas
                // entity transforms use uniform (s, s, s) scale.
                let expected = if row == 1 && col == 2 {
                    ent_m[1][2] / Z_ELEVATION_SCREEN_FACTOR
                } else {
                    ent_m[row][col]
                };
                assert_approx(
                    fx_m[row][col],
                    expected,
                    1e-4,
                    &format!("dir={dir} m[{row}][{col}]"),
                );
            }
        }
    }

    let temp = TempVfsDir::new("dir_yaw");
    temp.write(
        "image/effect/sfx/beam.spr",
        &build_solid_4x4_spr([255, 90, 90]),
    );
    temp.write(
        "image/effect/sfx/beam.3e",
        &build_synthetic_3e(
            3,
            [20.0, 0.0, 0.0],
            [8.0, 8.0],
            br"\image\effect\sfx\beam.spr",
            None,
            Some([1.0, 1.0, 2.0]),
        ),
    );

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));
    let vfs = temp.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world sim");
    let camera = IsometricCamera::new(256, 256);

    let eval_missile = |renderer: &mut WorldGpuRenderer, dir: u8| -> ([[f32; 4]; 4], f64) {
        let mut frame = RenderFrame::default();
        frame.missiles.push(MissileRenderDescriptor {
            def_id: 1,
            phase: MissilePhase::Fly,
            world_mps: (500, 420),
            height: 0,
            dir,
            sfx_raw: b"beam.3e".to_vec(),
            elapsed_ms: 0.0,
            crit: false,
        });
        let inputs = WorldRenderInputs {
            camera: &camera,
            region_grid: None,
            vfs: Some(&vfs),
            sim: &sim,
            render_frame: Some(&frame),
            map_generation: 0,
            local_pos_mps: None,
            local_attacking: false,
        };
        let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);
        let item = &scene.items()[0];
        match &item.item {
            SceneItem::Mesh(m) => (m.world_transform, item.sort_key),
            SceneItem::Sprite(_) => panic!("expected mesh item for type=3 missile"),
        }
    };

    let (m_south, sk_m_south) = eval_missile(&mut renderer, 0);
    let (m_west, sk_m_west) = eval_missile(&mut renderer, 16);
    assert_approx(m_south[3][0], 520.0, 1e-4, "missile dir=0 offset +X");
    assert_approx(m_south[3][1], 420.0, 1e-4, "missile dir=0 offset Y");
    assert_approx(m_west[3][0], 500.0, 1e-4, "missile dir=16 rotated offset X");
    assert_approx(
        m_west[3][1],
        440.0,
        1e-4,
        "missile dir=16 rotated offset +Y",
    );
    assert_approx(
        sk_m_south as f32,
        calculate_isometric_sort_key(f64::from(m_south[3][1]), f64::from(m_south[3][2])) as f32,
        1e-4,
        "missile dir=0 sort_key",
    );
    assert_approx(
        sk_m_west as f32,
        calculate_isometric_sort_key(f64::from(m_west[3][1]), f64::from(m_west[3][2])) as f32,
        1e-4,
        "missile dir=16 rotated sort_key",
    );

    let eval_skill_effect = |renderer: &mut WorldGpuRenderer, dir: u8| -> ([[f32; 4]; 4], f64) {
        let mut frame = RenderFrame::default();
        frame.skill_effects.push(SkillEffectRenderDescriptor {
            raw_sfx_path: b"beam.3e".to_vec(),
            world_mps: (500, 420),
            height: 0,
            elapsed_ms: 0.0,
            looping: true,
            crit: false,
            socket_world_transform: None,
            dir,
            rotate_by_dir: true,
            render_below_entity: false,
        });
        let inputs = WorldRenderInputs {
            camera: &camera,
            region_grid: None,
            vfs: Some(&vfs),
            sim: &sim,
            render_frame: Some(&frame),
            map_generation: 0,
            local_pos_mps: None,
            local_attacking: false,
        };
        let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);
        let item = &scene.items()[0];
        match &item.item {
            SceneItem::Mesh(m) => (m.world_transform, item.sort_key),
            SceneItem::Sprite(_) => panic!("expected mesh item for type=3 skill effect"),
        }
    };

    let (fx_south, sk_fx_south) = eval_skill_effect(&mut renderer, 0);
    let (fx_west, sk_fx_west) = eval_skill_effect(&mut renderer, 16);
    assert_approx(fx_south[3][0], 520.0, 1e-4, "skill_effect dir=0 offset +X");
    assert_approx(fx_south[3][1], 420.0, 1e-4, "skill_effect dir=0 offset Y");
    assert_approx(
        fx_west[3][0],
        500.0,
        1e-4,
        "skill_effect dir=16 rotated offset X",
    );
    assert_approx(
        fx_west[3][1],
        440.0,
        1e-4,
        "skill_effect dir=16 rotated offset +Y",
    );
    assert_approx(
        sk_fx_south as f32,
        calculate_isometric_sort_key(f64::from(fx_south[3][1]), f64::from(fx_south[3][2])) as f32,
        1e-4,
        "skill_effect dir=0 sort_key",
    );
    assert_approx(
        sk_fx_west as f32,
        calculate_isometric_sort_key(f64::from(fx_west[3][1]), f64::from(fx_west[3][2])) as f32,
        1e-4,
        "skill_effect dir=16 rotated sort_key",
    );
}

#[test]
fn render_below_entity_emits_on_ground_layer_and_billboard5_uses_socket_origin() {
    let temp = TempVfsDir::new("ground_and_billboard");
    temp.write(
        "image/effect/sfx/ring.spr",
        &build_solid_4x4_spr([60, 255, 120]),
    );
    temp.write(
        "image/effect/sfx/ground_ring.3e",
        &build_synthetic_3e(
            1,
            [0.0, 0.0, 0.0],
            [40.0, 40.0],
            br"\image\effect\sfx\ring.spr",
            None,
            None,
        ),
    );
    temp.write(
        "image/effect/sfx/billboard.3e",
        &build_synthetic_3e(
            5,
            [0.0, 0.0, 0.0],
            [24.0, 24.0],
            br"\image\effect\sfx\ring.spr",
            None,
            None,
        ),
    );

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));
    let vfs = temp.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world sim");
    let camera = IsometricCamera::new(256, 256);

    let dummy_mesh = Arc::new(
        MeshFile::parse(&build_synthetic_static_mesh_bytes()).expect("parse synthetic mesh"),
    );

    let mut frame = RenderFrame::default();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        420.0,
        42,
        dummy_mesh,
        SkeletalPose {
            bone_palette: Vec::new(),
            socket_matrices: Vec::new(),
        },
        None,
        build_entity_world_transform(WorldMpsCoord::new(500, 420, 0), 0.0, 60.0),
        BlendMode::Opaque,
        [1.0; 4],
    );
    // SFXPos == 0 ground aura (render_below_entity = true).
    frame.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"ground_ring.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 0.0,
        looping: true,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: true,
    });
    // SFXPos == 1 body effect (render_below_entity = false).
    frame.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"ground_ring.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 0.0,
        looping: true,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });

    let inputs = WorldRenderInputs {
        camera: &camera,
        region_grid: None,
        vfs: Some(&vfs),
        sim: &sim,
        render_frame: Some(&frame),
        map_generation: 0,
        local_pos_mps: None,
        local_attacking: false,
    };
    let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);

    assert_eq!(scene.len(), 3);
    assert_eq!(
        scene.items()[0].layer,
        SceneLayer::Ground,
        "render_below_entity=true must sort strictly before WorldEntity items"
    );
    assert_eq!(scene.items()[1].layer, SceneLayer::WorldEntity);
    assert_eq!(scene.items()[1].entity_id, 42);
    assert_eq!(scene.items()[2].layer, SceneLayer::WorldEntity);

    // Verify type == 5 billboard projects the socket origin when socket_world_transform is Some.
    let sock = make_socket_world(WorldMpsCoord::new(500, 420, 0), 0, 60.0, [40.0, 60.0, 0.0]);
    let expected_screen = camera.world_to_screen(WorldMpsCoord::new(
        sock[3][0].round() as i32,
        sock[3][1].round() as i32,
        sock[3][2].round() as i32,
    ));
    let mut bb_frame = RenderFrame::default();
    bb_frame.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"billboard.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 0.0,
        looping: true,
        crit: false,
        socket_world_transform: Some(sock),
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let bb_inputs = WorldRenderInputs {
        camera: &camera,
        region_grid: None,
        vfs: Some(&vfs),
        sim: &sim,
        render_frame: Some(&bb_frame),
        map_generation: 0,
        local_pos_mps: None,
        local_attacking: false,
    };
    let bb_scene = renderer.compose_scene_queue(&ctx, &bb_inputs, &bb_frame);
    assert_eq!(bb_scene.len(), 1);
    match &bb_scene.items()[0].item {
        SceneItem::Sprite(s) => {
            let cx = (s.quad.x0 + s.quad.x1) * 0.5;
            let cy = (s.quad.y0 + s.quad.y1) * 0.5;
            assert_approx(cx, expected_screen.x, 1e-2, "billboard5 socket screen X");
            assert_approx(cy, expected_screen.y, 1e-2, "billboard5 socket screen Y");
        }
        SceneItem::Mesh(_) => panic!("expected sprite quad for type=5 billboard"),
    }
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("skill_vfx_socket_gpu_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn readback_rgba8(
    ctx: &GraphicsContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("skill_vfx_socket_gpu_readback_staging"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("skill_vfx_socket_gpu_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .expect("readback channel closed")
        .expect("readback map_async failed");

    let mapped = slice.get_mapped_range().expect("get_mapped_range failed");
    let mut out = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        out.extend_from_slice(&mapped[start..start + unpadded_bytes_per_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

fn build_synthetic_opaque_quad_mesh_bytes() -> Vec<u8> {
    let num_v = 4usize;
    let num_f = 2usize;
    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

    let pos_off = MIN_MESH_HEADER_SIZE as u32;
    let norm_off = pos_off + (num_v * 12) as u32;
    let uv_off = norm_off + (num_v * 12) as u32;
    let idx_off = uv_off + (num_v * 12) as u32;
    let attr_off = idx_off + (num_f * 12) as u32;
    let total = attr_off + (num_f * 4) as u32;

    out[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());
    out[0xa0..0xa4].copy_from_slice(&norm_off.to_le_bytes());
    out[0xa8..0xac].copy_from_slice(&uv_off.to_le_bytes());
    out[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());
    out[0xb8..0xbc].copy_from_slice(&attr_off.to_le_bytes());
    out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());

    out.resize(total as usize, 0);

    let positions: [[f32; 3]; 4] = [
        [-40.0, -40.0, 0.0],
        [40.0, -40.0, 0.0],
        [40.0, 40.0, 0.0],
        [-40.0, 40.0, 0.0],
    ];
    for (i, p) in positions.iter().enumerate() {
        let base = pos_off as usize + i * 12;
        out[base..base + 4].copy_from_slice(&p[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&p[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&p[2].to_le_bytes());
    }
    let normal: [f32; 3] = [0.0, 1.0, 0.0];
    for i in 0..num_v {
        let base = norm_off as usize + i * 12;
        out[base..base + 4].copy_from_slice(&normal[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&normal[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&normal[2].to_le_bytes());
    }
    let indices: [u32; 6] = [0, 1, 2, 0, 2, 3];
    for (i, idx) in indices.iter().enumerate() {
        let base = idx_off as usize + i * 4;
        out[base..base + 4].copy_from_slice(&idx.to_le_bytes());
    }
    out
}

#[test]
fn gpu_render_world_occludes_depth_disabled_ground_emitter_below_opaque_entity() {
    let temp = TempVfsDir::new("gpu_ground_occlusion");
    temp.write(
        "image/effect/sfx/green.spr",
        &build_solid_4x4_spr([0, 255, 0]),
    );
    let mut fx_bytes = build_synthetic_3e(
        1,
        [0.0, 0.0, 0.0],
        [80.0, 80.0],
        br"\image\effect\sfx\green.spr",
        None,
        None,
    );
    // flags = 0x10101 -> Additive blend + depth_test_enabled() == false ((flags >> 16) & 0xff == 1).
    let flags_off = 32 + 0x84;
    fx_bytes[flags_off..flags_off + 4].copy_from_slice(&0x10101u32.to_le_bytes());
    temp.write("image/effect/sfx/ground_nodepth.3e", &fx_bytes);

    let ctx =
        GraphicsContext::new_headless(128, 128, RenderConfig::default()).expect("headless gpu");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let vfs = temp.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("world sim");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 420, Some(5500));

    let body_mesh = Arc::new(
        MeshFile::parse(&build_synthetic_opaque_quad_mesh_bytes()).expect("parse opaque quad mesh"),
    );
    let clear = wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    let render_center_px =
        |renderer: &mut WorldGpuRenderer, render_below_entity: bool| -> [u8; 4] {
            let mut frame = RenderFrame::default();
            frame.scene.push_mesh(
                SceneLayer::WorldEntity,
                420.0,
                42,
                Arc::clone(&body_mesh),
                SkeletalPose {
                    bone_palette: Vec::new(),
                    socket_matrices: Vec::new(),
                },
                None,
                build_entity_world_transform(WorldMpsCoord::new(500, 420, 0), 0.0, 100.0),
                BlendMode::Opaque,
                [1.0, 0.0, 1.0, 1.0],
            );
            frame.skill_effects.push(SkillEffectRenderDescriptor {
                raw_sfx_path: b"ground_nodepth.3e".to_vec(),
                world_mps: (500, 420),
                height: 0,
                elapsed_ms: 0.0,
                looping: true,
                crit: false,
                socket_world_transform: None,
                dir: 0,
                rotate_by_dir: false,
                render_below_entity,
            });
            let inputs = WorldRenderInputs {
                camera: &camera,
                region_grid: None,
                vfs: Some(&vfs),
                sim: &sim,
                render_frame: Some(&frame),
                map_generation: 1,
                local_pos_mps: None,
                local_attacking: false,
            };
            renderer.render_world(&ctx, &target_view, clear, &inputs, 100);
            let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
            let center = camera.world_to_screen(WorldMpsCoord::new(500, 420, 0));
            let px_x = (center.x.round() as i32).clamp(0, 127) as u32;
            let px_y = (center.y.round() as i32).clamp(0, 127) as u32;
            let idx = ((px_y * 128 + px_x) * 4) as usize;
            [
                pixels[idx],
                pixels[idx + 1],
                pixels[idx + 2],
                pixels[idx + 3],
            ]
        };

    let px_below = render_center_px(&mut renderer, true);
    assert!(
        px_below[0] >= 80 && px_below[2] >= 80 && px_below[1] <= 30,
        "opaque magenta WorldEntity must occlude render_below_entity=true flags=0x10101 green emitter, got {px_below:?}"
    );

    let px_above = render_center_px(&mut renderer, false);
    assert!(
        px_above[1] >= 180,
        "render_below_entity=false flags=0x10101 green emitter must draw over WorldEntity, got {px_above:?}"
    );
}
