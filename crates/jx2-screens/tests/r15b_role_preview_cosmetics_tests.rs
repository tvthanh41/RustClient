use std::path::Path;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_render::{
    CharacterBodyType, CharacterTypeEntry, DecorateEffectEntry, GraphicsContext, NpcResRegistry,
    RenderConfig, RenderError, WeaponEntry, MAT4_IDENTITY,
};
use jx2_screens::role_preview::{
    RolePreviewRenderer, RolePreviewState, RolePreviewTarget, RoleResourceConfig,
};
use jx2_ui::{widgets::FixedMetrics, LEGACY_F3_FRAME_HASH};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

#[path = "support/f3_paperdoll_fixture.rs"]
mod f3_paperdoll_fixture;
#[path = "support/role_preview_fixtures.rs"]
mod role_preview_fixtures;
use f3_paperdoll_fixture::{build_f3_paperdoll_host, REAL_CLIENT_DIR};
use role_preview_fixtures::{
    build_synthetic_skinned_box_mesh, create_offscreen_target, TempDirGuard,
};

fn add_hand_sockets(mut mesh: Vec<u8>) -> Vec<u8> {
    mesh.truncate(mesh.len() - 4);
    mesh.extend(2u32.to_le_bytes());
    for (name, position) in [
        ("S_HR", [30.0, 95.0, 0.0]),
        ("s_hand_l", [-40.0, 80.0, 0.0]),
    ] {
        let mut socket_name = [0; 30];
        socket_name[..name.len()].copy_from_slice(name.as_bytes());
        mesh.extend(socket_name);
        mesh.extend([0; 30]);
        let mut transform = MAT4_IDENTITY;
        transform[3][..3].copy_from_slice(&position);
        for component in transform.into_iter().flatten() {
            mesh.extend(component.to_le_bytes());
        }
    }
    mesh
}

fn preview_registry() -> NpcResRegistry {
    let mut registry = NpcResRegistry::new_empty();
    let display_type = CharacterBodyType::StandardMale.as_str().to_string();
    let character = CharacterTypeEntry {
        display_type: display_type.clone(),
        is_player: true,
        base_dir: r"\image\player".into(),
        shadow_size: 0,
        height: 180.0,
        scale: 1.0,
        head_table: "标准男主角头部.txt".into(),
        body_table: "标准男主角躯体.txt".into(),
        leg_table: "标准男主角下身.txt".into(),
        mount_table: "标准男主角坐骑.txt".into(),
        body_action_dir: String::new(),
        mount_action_dir: String::new(),
    };
    for (table, mesh) in [
        (&character.head_table, "head.mesh"),
        (&character.body_table, "body.mesh"),
        (&character.leg_table, "leg.mesh"),
    ] {
        registry
            .equipment_part_rows
            .insert(table.clone(), vec![(mesh.into(), "flat.mtl".into())]);
    }
    registry.equipment_part_rows.insert(
        character.mount_table.clone(),
        vec![
            (String::new(), String::new()),
            ("mount.mesh".into(), "flat.mtl".into()),
        ],
    );
    registry.character_types.insert(display_type, character);
    registry.weapon_rows = vec![
        WeaponEntry::default(),
        WeaponEntry {
            left_mesh: Some(r"\image\player\left.mesh".into()),
            right_mesh: Some(r"\image\player\right.mesh".into()),
            left_mtl: Some(r"\image\player\flat.mtl".into()),
            right_mtl: Some(r"\image\player\flat.mtl".into()),
            ..WeaponEntry::default()
        },
    ];
    for key in ["Cap_5", "Cloth_7", "Foot_9", "Horse_3", "Horse_3_1"] {
        registry.decorate_effects.insert(
            key.into(),
            DecorateEffectEntry {
                section_name: key.into(),
                trans_scale: [2.0; 3],
                trans_rot: [0.0; 3],
                trans_translate: [1.0, 2.0, 3.0],
                slot_name: "S_COSMETIC".into(),
                effect_name: format!(r"\image\effect\sfx\{key}.3e"),
            },
        );
    }
    registry
}

#[test]
fn role_preview_renders_weapons_mount_and_decorate_effects() {
    let config = RoleResourceConfig::parse_str(
        r"[RoleDetail]
Height=300
Scale=1.9
[RoleAction]
ActionNormal=idle_pose
ActionSelected=selected_pose
[3DEffect]
File=\image\effect\sfx\ring.3e
Height=-120
Scale=1.25",
    );
    assert_eq!(config.preview_detail_framing(), (250.0, 1.0));
    assert_eq!(config.role_action_for(0, true), "selected_pose");
    assert_eq!(config.role_action_for(0, false), "idle_pose");
    assert_eq!(config.ground_effect_file, r"\image\effect\sfx\ring.3e");
    assert_eq!(config.ground_effect_height, -120.0);
    assert_eq!(config.ground_effect_scale, 1.25);

    let size = (128, 192);
    let ctx = match GraphicsContext::new_headless(size.0, size.1, RenderConfig::default()) {
        Ok(ctx) => ctx,
        Err(RenderError::NoAdapterFound) => {
            eprintln!("Skipping GPU assertions because no headless adapter was found");
            return;
        }
        Err(RenderError::DeviceRequestFailed(message))
            if message.contains("No suitable graphics adapter") =>
        {
            eprintln!("Skipping GPU assertions because no headless adapter was found: {message}");
            return;
        }
        Err(error) => panic!("headless graphics context: {error}"),
    };
    let tmp = TempDirGuard::new("cosmetics");
    for (name, height) in [
        ("leg", 10.0),
        ("body", 20.0),
        ("head", 30.0),
        ("right", 40.0),
        ("left", 50.0),
        ("mount", 60.0),
    ] {
        let mesh = build_synthetic_skinned_box_mesh(5.0, height, height + 9.0, 4.0, 0.0);
        let mesh = if name == "body" {
            add_hand_sockets(mesh)
        } else {
            mesh
        };
        tmp.write(&format!("image/player/{name}.mesh"), &mesh);
    }
    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        size,
        config,
        preview_registry(),
    );
    let target = RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: 0,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 0,
        coat_leg_res_id: 0,
        show_coat: true,
        main_weapon_res_id: Some(1),
        off_hand_res_id: Some(1),
        mount_res_id: Some(1),
        cap_effect_id: Some(5),
        cloth_effect_id: Some(7),
        foot_effect_id: Some(9),
        horse_effect_id: Some(3),
    };
    let mut state = RolePreviewState::new();
    state.target = Some(target.clone());
    let (_texture, view) = create_offscreen_target(&ctx, size.0, size.1);
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &view,
        size,
        [0.0, 0.0, size.0 as f32, size.1 as f32],
        Some(wgpu::Color::BLACK),
        &vfs,
        &state,
    );

    let models = renderer
        .cached_models(&target)
        .expect("render cached the models");
    assert_eq!(models.len(), 6);
    let heights: Vec<_> = models
        .iter()
        .map(|model| model.mesh.vertices[0].position[1])
        .collect();
    assert_eq!(heights, [10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
    assert_eq!(models[3].world_transform[3], [30.0, 95.0, 0.0, 1.0]);
    assert_eq!(models[4].world_transform[3], [-40.0, 80.0, 0.0, 1.0]);
    assert_eq!(models[5].world_transform, MAT4_IDENTITY);
    let effects = renderer
        .cached_effects(&target)
        .expect("render cached the effects");
    let keys: Vec<_> = effects.iter().map(|effect| effect.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "Cap_5",
            "Cloth_7",
            "Foot_9",
            "Horse_3",
            "Horse_3_1",
            "3DEffect"
        ]
    );
    assert_eq!(effects[0].effect_path, r"\image\effect\sfx\Cap_5.3e");
    assert_eq!(effects[0].slot_name, "S_COSMETIC");
    assert_eq!(effects[0].local_transform[3], [1.0, 2.0, 3.0, 1.0]);
    assert_eq!(effects[5].effect_path, r"\image\effect\sfx\ring.3e");
    assert_eq!(effects[5].local_transform[0][0], 1.25);
    assert_eq!(effects[5].local_transform[3], [0.0, -120.0, 0.0, 1.0]);

    let mut unmounted = target;
    if let RolePreviewTarget::RoleSelect { mount_res_id, .. } = &mut unmounted {
        *mount_res_id = None;
    }
    let effects = renderer.resolve_target_effects(&unmounted);
    let keys: Vec<_> = effects.iter().map(|effect| effect.key.as_str()).collect();
    assert_eq!(keys, ["Cap_5", "Cloth_7", "Foot_9", "3DEffect"]);
}

#[test]
fn f3_paperdoll_uses_live_local_entity_equipment() {
    if !Path::new(REAL_CLIENT_DIR).join("data").is_dir() {
        eprintln!("Skipping F3 preview test because local client data is missing");
        return;
    }
    let (mut host, _, _) = build_f3_paperdoll_host(false);
    let opened = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        100,
        &FixedMetrics { per_char: 7 },
    );
    assert_eq!(opened.opened, Some(LEGACY_F3_FRAME_HASH));
    let world = &mut host.world_session_mut().expect("world session").sim.world;
    let key = world
        .spawn_from_setting_idx(1001, (4u32 << 16) | 1, None)
        .expect("spawn local player");
    world.set_local_player(key);
    let player = world.get_mut(key).expect("local entity");
    player.equipment.ids.head = 2;
    player.equipment.ids.body = 3;
    player.equipment.ids.leg = 4;
    player.equipment.ids.coat_head = 5;
    player.equipment.ids.coat_body = 6;
    player.equipment.ids.coat_leg = 7;
    player.equipment.ids.weapon = 11;
    player.equipment.ids.weapon_hand_mode = 2;
    player.equipment.ids.horse = 15;
    player.equipment.extra_slots = [5, 0, 7, 0, 9, 0];
    player.set_riding(true);
    world.set_mount_aura(key, 0, true, 3);
    host.tick(200);
    let (state, _, _) = host.f3_paperdoll_inputs().expect("F3 Tab 0 preview");
    assert!(
        matches!(
            state.target,
            Some(RolePreviewTarget::RoleSelect {
                head_res_id: 2,
                body_res_id: 3,
                leg_res_id: 4,
                coat_head_res_id: 5,
                coat_body_res_id: 6,
                coat_leg_res_id: 7,
                main_weapon_res_id: Some(11),
                off_hand_res_id: Some(11),
                mount_res_id: Some(15),
                cap_effect_id: Some(5),
                cloth_effect_id: Some(7),
                foot_effect_id: Some(9),
                horse_effect_id: Some(3),
                ..
            })
        ),
        "unexpected mounted target: {:?}",
        state.target
    );

    let world = &mut host.world_session_mut().expect("world session").sim.world;
    let player = world.get_mut(key).expect("local entity");
    player.set_riding(false);
    player.equipment.ids.weapon_hand_mode = 0;
    host.tick(250);
    let (state, _, _) = host.f3_paperdoll_inputs().expect("F3 Tab 0 preview");
    assert!(
        matches!(
            state.target,
            Some(RolePreviewTarget::RoleSelect {
                main_weapon_res_id: Some(11),
                off_hand_res_id: None,
                mount_res_id: None,
                horse_effect_id: None,
                ..
            })
        ),
        "unexpected dismounted target: {:?}",
        state.target
    );
}
