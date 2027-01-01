#[path = "support/effect_gpu.rs"]
mod effect_gpu;
#[path = "support/role_preview_fixtures.rs"]
mod role_preview_fixtures;
use effect_gpu::{build_two_frame_4x4_spr, readback_rgba8};
use jx2_render::{
    DecorateEffectEntry, GraphicsContext, NpcResRegistry, RenderConfig, EFFECT_3E_MAGIC_3DE,
    MAT4_IDENTITY,
};
use jx2_screens::role_preview::{
    RolePreviewRenderer, RolePreviewState, RolePreviewTarget, RoleResourceConfig,
};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use role_preview_fixtures::{
    build_synthetic_skinned_box_mesh, create_offscreen_target, TempDirGuard,
};

fn fixture(kind: u8, y: f32, width: f32) -> TempDirGuard {
    let tmp = TempDirGuard::new("effect_preview");
    let mut data = vec![0; 32 + 144 + 24];
    data[..4].copy_from_slice(EFFECT_3E_MAGIC_3DE);
    data[8..12].copy_from_slice(&1u32.to_le_bytes());
    data[12..16].copy_from_slice(&1000u32.to_le_bytes());
    data[16..20].copy_from_slice(&18f32.to_le_bytes());
    let emitter = &mut data[32..];
    emitter[0] = kind;
    emitter[4..9].copy_from_slice(b"spark");
    emitter[0x28..0x2c].copy_from_slice(&y.to_le_bytes());
    emitter[0x30..0x34].copy_from_slice(&width.to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&80f32.to_le_bytes());
    let path = br"\spark.spr";
    emitter[0x44..0x44 + path.len()].copy_from_slice(path);
    tmp.write("preview.3e", &data);
    tmp.write("image/effect/sfx/relative.3e", &data);
    tmp.write(
        "spark.spr",
        &build_two_frame_4x4_spr([0, 255, 0], [255, 0, 255], 1),
    );
    tmp
}

fn renderer(ctx: &GraphicsContext, registry: NpcResRegistry) -> RolePreviewRenderer {
    let config = RoleResourceConfig {
        camera_position: [0.0, 130.0, -400.0],
        camera_look_at: [0.0, 130.0, 0.0],
        ..Default::default()
    };
    RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (192, 192),
        config,
        registry,
    )
}

fn render(
    ctx: &GraphicsContext,
    renderer: &mut RolePreviewRenderer,
    vfs: &VirtualFileSystem,
    target: RolePreviewTarget,
    time: f32,
) -> Vec<u8> {
    let (texture, view) = create_offscreen_target(ctx, 192, 192);
    let mut state = RolePreviewState::new();
    state.target = Some(target);
    state.anim_time_s = time;
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &view,
        (192, 192),
        [16.0, 24.0, 128.0, 128.0],
        Some(wgpu::Color::BLACK),
        vfs,
        &state,
    );
    readback_rgba8(ctx, &texture, 192, 192)
}
fn pixel(image: &[u8], x: usize, y: usize) -> &[u8] {
    let offset = (y * 192 + x) * 4;
    &image[offset..offset + 3]
}

#[test]
fn wnd_effect_animates_inside_offset_viewport() {
    let ctx = GraphicsContext::new_headless(192, 192, RenderConfig::default()).unwrap();
    let tmp = fixture(2, 100.0, 400.0);
    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut renderer = renderer(&ctx, NpcResRegistry::new_empty());
    let target = RolePreviewTarget::EffectPreview {
        ani_path: r"\preview.3e".into(),
        ani_speed_milli: 2000,
    };
    let first = render(&ctx, &mut renderer, &vfs, target.clone(), 0.0);
    assert_eq!(pixel(&first, 80, 88), [0, 255, 0]);
    assert_eq!(pixel(&first, 16, 88), [0, 255, 0]);
    assert_eq!(pixel(&first, 15, 88), [0, 0, 0]);
    assert_eq!(pixel(&first, 144, 88), [0, 0, 0]);
    let relative = RolePreviewTarget::EffectPreview {
        ani_path: "relative.3e".into(),
        ani_speed_milli: 2000,
    };
    assert_eq!(render(&ctx, &mut renderer, &vfs, relative, 0.0), first);
    let second = render(&ctx, &mut renderer, &vfs, target, 0.3);
    assert_eq!(pixel(&second, 80, 88), [255, 0, 255]);
}

#[test]
fn socket_billboard_is_occluded_by_character_depth() {
    let ctx = GraphicsContext::new_headless(192, 192, RenderConfig::default()).unwrap();
    let tmp = fixture(5, 0.0, 140.0);
    let mut mesh = build_synthetic_skinned_box_mesh(20.0, 50.0, 150.0, 10.0, 0.0);
    mesh.truncate(mesh.len() - 4);
    mesh.extend(1u32.to_le_bytes());
    mesh.extend(b"S_FX");
    mesh.extend([0; 56]);
    let mut socket = MAT4_IDENTITY;
    socket[3] = [0.0, 100.0, 50.0, 1.0];
    for value in socket.into_iter().flatten() {
        mesh.extend(value.to_le_bytes());
    }
    tmp.write("image/player/body.mesh", &mesh);
    let mut registry = NpcResRegistry::new_empty();
    registry.equipment_part_rows.insert(
        "标准男主角躯体.txt".into(),
        vec![("body.mesh".into(), "flat.mtl".into())],
    );
    registry.decorate_effects.insert(
        "Cap_5".into(),
        DecorateEffectEntry {
            section_name: "Cap_5".into(),
            trans_scale: [1.0; 3],
            trans_rot: [0.0; 3],
            trans_translate: [30.0, 0.0, 0.0],
            slot_name: "S_FX".into(),
            effect_name: r"\preview.3e".into(),
        },
    );
    let target = |cap_effect_id| RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: 0,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 0,
        coat_leg_res_id: 0,
        show_coat: false,
        main_weapon_res_id: None,
        off_hand_res_id: None,
        mount_res_id: None,
        cap_effect_id,
        cloth_effect_id: None,
        foot_effect_id: None,
        horse_effect_id: None,
    };
    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut renderer = renderer(&ctx, registry);
    let baseline = render(&ctx, &mut renderer, &vfs, target(None), 0.0);
    let with_effect = render(&ctx, &mut renderer, &vfs, target(Some(5)), 0.0);
    assert_ne!(pixel(&baseline, 80, 88), [0, 0, 0]);
    assert_eq!(pixel(&with_effect, 80, 88), pixel(&baseline, 80, 88));
    assert_eq!(pixel(&with_effect, 122, 88), [0, 255, 0]);
    assert_eq!(pixel(&with_effect, 50, 88), [0, 0, 0]);
}
