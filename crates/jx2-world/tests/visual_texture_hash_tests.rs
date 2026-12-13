//! `TASK-21-06`: diffuse TGA `texture_hash` resolution, `resolved_texture_path` lookup,
//! and sorted `RenderFrame.scene` verification using synthetic in-memory VFS entries.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use jx2_nav::VisualPositionReconciler;
use jx2_render::{
    hash_gbk_path, IsometricCamera, MaterialFile, MaterialSubsetFlags, RegionCoord, SceneItem,
    ANI_EOF_SENTINEL, ANI_MAGIC, MESH_MAGIC, MIN_MESH_HEADER_SIZE, MTL_MAGIC,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
use jx2_world::{
    resolve_subset_textures_from_mtl, NpcKind, ResolvedTextureSource, WorldSimulation,
};

const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const PLAYER_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 400);
const NPC_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 100);

fn encode_gbk(text: &str) -> Vec<u8> {
    jx2_text::utf8_to_gbk(text).expect("encode gbk")
}

fn build_synthetic_pak(entries: Vec<(&str, Vec<u8>)>) -> PakArchive {
    let mut hashed: Vec<(u32, Vec<u8>)> = entries
        .into_iter()
        .map(|(path, bytes)| (hash_gbk_path(path), bytes))
        .collect();
    hashed.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut payload = Vec::new();
    let mut index_records = Vec::with_capacity(hashed.len());

    for (hash, bytes) in hashed {
        let offset = data_offset + payload.len() as u32;
        let size = bytes.len() as u32;
        payload.extend_from_slice(&bytes);
        index_records.push((hash, offset, size, size));
    }

    let index_offset = data_offset + payload.len() as u32;
    let count = index_records.len() as u32;

    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(&payload);

    for (hash, offset, u_size, c_size) in index_records {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&u_size.to_le_bytes());
        buf.extend_from_slice(&c_size.to_le_bytes());
    }

    PakArchive::from_bytes(buf).expect("build synthetic PAK archive")
}

fn build_synthetic_mesh() -> Vec<u8> {
    let mut bytes = vec![0u8; MIN_MESH_HEADER_SIZE];
    let pos_offset = MIN_MESH_HEADER_SIZE as u32;
    let index_offset = pos_offset + 3 * 12;

    bytes[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    bytes[0x90..0x94].copy_from_slice(&3u32.to_le_bytes());
    bytes[0x94..0x98].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x9c..0xa0].copy_from_slice(&pos_offset.to_le_bytes());
    bytes[0xb4..0xb8].copy_from_slice(&index_offset.to_le_bytes());

    for pos in [[0.0f32, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]] {
        for coord in pos {
            bytes.extend_from_slice(&coord.to_le_bytes());
        }
    }
    for idx in [0u32, 1, 2] {
        bytes.extend_from_slice(&idx.to_le_bytes());
    }
    bytes
}

fn build_synthetic_multi_subset_mtl(subsets: &[&[(&str, &str)]]) -> Vec<u8> {
    let mut subsets_bytes = Vec::new();
    for stages in subsets {
        // 68-byte D3D material block
        for val in [1.0f32; 4] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [1.0f32; 4] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        subsets_bytes.extend_from_slice(&0.0f32.to_le_bytes());

        // flags + num_subset_ops
        subsets_bytes.extend_from_slice(&MaterialSubsetFlags::LIGHTING.to_le_bytes());
        subsets_bytes.extend_from_slice(&0u32.to_le_bytes());
        // num_stages
        subsets_bytes.extend_from_slice(&(stages.len() as u32).to_le_bytes());

        for (map_type, raw_path) in *stages {
            subsets_bytes.extend_from_slice(&1.0f32.to_le_bytes());
            let mut map_type_buf = [0u8; 20];
            let mt_bytes = map_type.as_bytes();
            map_type_buf[..mt_bytes.len()].copy_from_slice(mt_bytes);
            subsets_bytes.extend_from_slice(&map_type_buf);

            let mut path_buf = [0u8; 256];
            let rp_bytes = raw_path.as_bytes();
            path_buf[..rp_bytes.len()].copy_from_slice(rp_bytes);
            subsets_bytes.extend_from_slice(&path_buf);

            subsets_bytes.extend_from_slice(&0u32.to_le_bytes());
        }
    }

    let total_len = 12 + subsets_bytes.len() as u32;
    let mut data = Vec::with_capacity(total_len as usize);
    data.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    data.extend_from_slice(&total_len.to_le_bytes());
    data.extend_from_slice(&(subsets.len() as u32).to_le_bytes());
    data.extend_from_slice(&subsets_bytes);
    data
}

fn build_synthetic_mtl(stages: &[(&str, &str)]) -> Vec<u8> {
    build_synthetic_multi_subset_mtl(&[stages])
}

fn build_synthetic_ani(clip_name: &str) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&ANI_MAGIC.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes()); // mask
    data.extend_from_slice(&1u32.to_le_bytes()); // num_anims
    data.extend_from_slice(&10u32.to_le_bytes()); // anim_type = 10 (skeletal)

    let mut name_buf = [0u8; 30];
    let name_gbk = encode_gbk(clip_name);
    name_buf[..name_gbk.len()].copy_from_slice(&name_gbk);
    data.extend_from_slice(&name_buf);

    data.extend_from_slice(&1u32.to_le_bytes()); // num_bones
    data.extend_from_slice(&2u32.to_le_bytes()); // num_frames
    data.extend_from_slice(&100.0f32.to_le_bytes()); // frame_interval

    let mut bone_name = [0u8; 30];
    bone_name[..4].copy_from_slice(b"Root");
    data.extend_from_slice(&bone_name);

    let identity = [
        [1.0f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    for _ in 0..2 {
        for row in &identity {
            for val in row {
                data.extend_from_slice(&val.to_le_bytes());
            }
        }
    }
    data.extend_from_slice(&ANI_EOF_SENTINEL.to_le_bytes());
    data
}

fn build_test_vfs(include_npc_tga: bool) -> Arc<VirtualFileSystem> {
    let mesh = build_synthetic_mesh();
    let dummy_tga = vec![
        0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 32, 0, 255, 0, 0, 255,
    ];

    // Put a separate opacity stage before the diffuse stage on the NPC material to ensure
    // resolve_subset_textures_from_mtl selects diffuse as primary and keeps opacity separate.
    let npc_mtl = build_synthetic_mtl(&[
        ("*MAP_OPACITY", r"D:\Work\enemy\001\texture\npc_opacity.tga"),
        ("*MAP_DIFFUSE", r"D:\Work\enemy\001\texture\npc_diffuse.tga"),
    ]);
    let head_mtl =
        build_synthetic_mtl(&[("*MAP_DIFFUSE", r"D:\Work\player\texture\player_head.tga")]);
    let body_mtl =
        build_synthetic_mtl(&[("*MAP_DIFFUSE", r"D:\Work\player\texture\player_body.tga")]);
    let leg_mtl =
        build_synthetic_mtl(&[("*MAP_DIFFUSE", r"D:\Work\player\texture\player_leg.tga")]);

    let npc_ani = build_synthetic_ani("stand01");
    let player_ani = build_synthetic_ani("空手普通站立");

    let npcs_txt = "Name\tKind\tNpcResType\nPlayer\t0\tSTR_G_MAN_STD\nDummy\t0\tdummy_res\n";
    let char_types_txt = concat!(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n",
        "标准男主角\t主角\t\\image\\player\t2\t130\t60\thead.txt\tbody.txt\tleg.txt\t\t\\MA_STD\t\n",
        "dummy_res\t普通\t\\image\\enemy\\001\t2\t130\t50\t\t\t\t\t\t\n",
    );
    let normal_npcs_txt = "Npc显示类型\t模型\t贴图\t动画\n\
                           dummy_res\t001.mesh\t001a.mtl\t001a.ani\n";
    let basic_actions_txt = "Doing\t动画名\n普通站立\tstand01\n";
    let head_txt = "装备显示类型\t模型\t贴图\nhead01\thd.mesh\thd.mtl\n";
    let body_txt = "装备显示类型\t模型\t贴图\nbody01\tbd.mesh\tbd.mtl\n";
    let leg_txt = "装备显示类型\t模型\t贴图\nleg01\tle.mesh\tle.mtl\n";

    let mut entries: Vec<(&str, Vec<u8>)> = vec![
        (r"\settings\npcs.txt", encode_gbk(npcs_txt)),
        (
            r"\settings\skill\skills.txt",
            b"SkillName\tSkillId\n".to_vec(),
        ),
        (
            r"\settings\player\player_setting.ini",
            b"[Main]\nWalk=6\nRun=12\n".to_vec(),
        ),
        (
            r"\settings\npcres\character_name_color.ini",
            b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n".to_vec(),
        ),
        (r"\settings\npcres\人物类型.txt", encode_gbk(char_types_txt)),
        (
            r"\settings\npcres\普通npc资源.txt",
            encode_gbk(normal_npcs_txt),
        ),
        (r"\settings\npcres\普通npc资源信息.txt", b"ID\n".to_vec()),
        (
            r"\settings\npcres\基本动作表.txt",
            encode_gbk(basic_actions_txt),
        ),
        (r"\settings\npcres\武器图形类型表.txt", b"Weapon\n".to_vec()),
        (
            r"\settings\npcres\无坐骑行为关联表.txt",
            encode_gbk("武器显示类型\n"),
        ),
        (
            r"\settings\npcres\有坐骑行为关联表.txt",
            encode_gbk("武器显示类型\n"),
        ),
        (r"\settings\npcres\head.txt", encode_gbk(head_txt)),
        (r"\settings\npcres\body.txt", encode_gbk(body_txt)),
        (r"\settings\npcres\leg.txt", encode_gbk(leg_txt)),
        (r"\image\enemy\001\001.mesh", mesh.clone()),
        (r"\image\enemy\001\001a.mtl", npc_mtl),
        (r"\image\enemy\001\001a.ani", npc_ani),
        (
            r"\image\enemy\001\texture\npc_opacity.tga",
            dummy_tga.clone(),
        ),
        (r"\image\player\hd.mesh", mesh.clone()),
        (r"\image\player\hd.mtl", head_mtl),
        (r"\image\player\bd.mesh", mesh.clone()),
        (r"\image\player\bd.mtl", body_mtl),
        (r"\image\player\le.mesh", mesh),
        (r"\image\player\le.mtl", leg_mtl),
        (r"\image\player\MA_STD\空手普通站立.ani", player_ani),
        (r"\image\player\texture\player_head.tga", dummy_tga.clone()),
        (r"\image\player\texture\player_body.tga", dummy_tga.clone()),
        (r"\image\player\texture\player_leg.tga", dummy_tga.clone()),
    ];

    if include_npc_tga {
        entries.push((r"\image\enemy\001\texture\npc_diffuse.tga", dummy_tga));
    }

    let pak = build_synthetic_pak(entries);
    let mut vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
    vfs.add_package(pak);
    Arc::new(vfs)
}

#[test]
fn normal_npc_and_player_paperdoll_resolve_diffuse_texture_hashes_and_sort_scene() {
    let vfs = build_test_vfs(true);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    sim.world.recenter_region_window(ACTIVE_CENTER);

    // Spawn player at larger Y first, then NPC at smaller Y so sorting must reorder them.
    let player_key = sim
        .world
        .spawn_from_setting_idx(100, (1u32 << 16) | 1, Some(PLAYER_MPS))
        .expect("spawn player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(player_key, 100));

    let npc_key = sim
        .world
        .spawn_from_setting_idx(200, (1u32 << 16) | 1, Some(NPC_MPS))
        .expect("spawn normal npc");
    assert_eq!(sim.world.get(npc_key).unwrap().npc_res_type, "dummy_res");

    let camera = IsometricCamera::with_focus(NPC_MPS.0, NPC_MPS.1, 1024, 768);
    let reconciler = VisualPositionReconciler::new();
    let frame = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    assert!(frame.scene.is_sorted(), "RenderFrame.scene must be sorted");
    let items = frame.scene.items();
    assert_eq!(
        items.len(),
        4,
        "1 NormalNpc mesh + 3 PlayerPaperdoll meshes"
    );

    // Verify ascending sort order (NPC at Y+100 must precede Player parts at Y+400).
    for pair in items.windows(2) {
        assert!(
            pair[0] <= pair[1],
            "SceneQueue items out of order: {:?} > {:?}",
            pair[0].sort_key,
            pair[1].sort_key
        );
    }
    assert_eq!(items[0].entity_id, 200);
    assert!(items[1..].iter().all(|it| it.entity_id == 100));

    // Verify NormalNpc combined diffuse+opacity texture hash and resolved source.
    let expected_npc_tga = r"\image\enemy\001\texture\npc_diffuse.tga";
    let expected_npc_opacity_tga = r"\image\enemy\001\texture\npc_opacity.tga";
    let expected_npc_hash =
        hash_gbk_path(&format!("{expected_npc_tga}|{expected_npc_opacity_tga}"));
    match &items[0].item {
        SceneItem::Mesh(mesh_item) => {
            assert_eq!(mesh_item.texture_hash, Some(expected_npc_hash));
            assert_eq!(
                mesh_item.subset_texture_hashes.as_ref(),
                &[Some(expected_npc_hash)]
            );
        }
        other => panic!("expected SceneItem::Mesh for NormalNpc, got {other:?}"),
    }
    assert_eq!(
        sim.resolved_texture_path(expected_npc_hash),
        Some(expected_npc_tga)
    );
    assert_eq!(
        sim.render_bridge.resolved_texture_path(expected_npc_hash),
        Some(expected_npc_tga)
    );
    assert_eq!(
        sim.resolved_texture_source(expected_npc_hash),
        Some((expected_npc_tga, Some(expected_npc_opacity_tga)))
    );

    // Verify PlayerPaperdoll part diffuse texture hashes and resolved paths.
    let expected_player_tgas = [
        r"\image\player\texture\player_head.tga",
        r"\image\player\texture\player_body.tga",
        r"\image\player\texture\player_leg.tga",
    ];
    let expected_player_hashes: HashSet<u32> = expected_player_tgas
        .iter()
        .map(|p| hash_gbk_path(p))
        .collect();

    let mut seen_player_hashes = HashSet::new();
    for item in &items[1..] {
        match &item.item {
            SceneItem::Mesh(mesh_item) => {
                let hash = mesh_item
                    .texture_hash
                    .expect("player paperdoll part must have texture_hash");
                seen_player_hashes.insert(hash);
            }
            other => panic!("expected SceneItem::Mesh for PlayerPaperdoll, got {other:?}"),
        }
    }
    assert_eq!(seen_player_hashes, expected_player_hashes);

    for tga in expected_player_tgas {
        let hash = hash_gbk_path(tga);
        assert_eq!(sim.resolved_texture_path(hash), Some(tga));
    }
}

#[test]
fn missing_diffuse_tga_leaves_texture_hash_none_without_failing_model_load() {
    let vfs = build_test_vfs(false);
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    sim.world.recenter_region_window(ACTIVE_CENTER);

    let player_key = sim
        .world
        .spawn_from_setting_idx(101, (1u32 << 16) | 1, Some(PLAYER_MPS))
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(player_key, 101));

    sim.world
        .spawn_from_setting_idx(201, (1u32 << 16) | 1, Some(NPC_MPS))
        .expect("spawn normal npc");

    let camera = IsometricCamera::with_focus(NPC_MPS.0, NPC_MPS.1, 1024, 768);
    let reconciler = VisualPositionReconciler::new();
    let frame = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    assert!(frame.scene.is_sorted());
    let npc_item = frame
        .scene
        .items()
        .iter()
        .find(|item| item.entity_id == 201)
        .expect("NormalNpc must still render when its diffuse TGA is missing");
    match &npc_item.item {
        SceneItem::Mesh(mesh_item) => {
            assert_eq!(
                mesh_item.texture_hash, None,
                "opacity-only or missing diffuse TGA must yield None"
            );
        }
        other => panic!("expected SceneItem::Mesh, got {other:?}"),
    }
    let missing_hash = hash_gbk_path(r"\image\enemy\001\texture\npc_diffuse.tga");
    assert_eq!(sim.resolved_texture_path(missing_hash), None);
}

#[test]
fn npc_029a_resolves_one_hash_per_subset() {
    let mesh = build_synthetic_mesh();
    let dummy_tga = vec![
        0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 32, 0, 255, 0, 0, 255,
    ];

    // Two-subset 029a.Mtl matching docs/evidence/npc-actions-weapons-mounts-audit.md §1 & §2.1:
    // subset 0 has diffuse + same-file opacity; subset 1 has an empty map_type diffuse stage.
    let mtl_029a_bytes = build_synthetic_multi_subset_mtl(&[
        &[
            (
                "*MAP_DIFFUSE",
                r"D:\Work\passby\029\texture\npc_tex029a.tga",
            ),
            (
                "*MAP_OPACITY",
                r"D:\Work\passby\029\texture\npc_tex029a.tga",
            ),
        ],
        &[("", r"D:\Work\passby\029\texture\npc_tex029aw.tga")],
    ]);
    let ani_029a = build_synthetic_ani("stand01");

    let npcs_txt = "Name\tKind\tNpcResType\nPlayer\t0\tSTR_G_MAN_STD\nPassby029\t0\tpassby_029a\n";
    let char_types_txt = concat!(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n",
        "passby_029a\t普通\t\\image\\passby\\029\t2\t130\t50\t\t\t\t\t\t\n",
    );
    let normal_npcs_txt =
        "Npc显示类型\t模型\t贴图\t动画\npassby_029a\t029.mesh\t029a.Mtl\t029a.Ani\n";
    let basic_actions_txt = "Doing\t动画名\n普通站立\tstand01\n";

    let entries: Vec<(&str, Vec<u8>)> = vec![
        (r"\settings\npcs.txt", encode_gbk(npcs_txt)),
        (
            r"\settings\skill\skills.txt",
            b"SkillName\tSkillId\n".to_vec(),
        ),
        (
            r"\settings\player\player_setting.ini",
            b"[Main]\nWalk=6\nRun=12\n".to_vec(),
        ),
        (
            r"\settings\npcres\character_name_color.ini",
            b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n".to_vec(),
        ),
        (r"\settings\npcres\人物类型.txt", encode_gbk(char_types_txt)),
        (
            r"\settings\npcres\普通npc资源.txt",
            encode_gbk(normal_npcs_txt),
        ),
        (r"\settings\npcres\普通npc资源信息.txt", b"ID\n".to_vec()),
        (
            r"\settings\npcres\基本动作表.txt",
            encode_gbk(basic_actions_txt),
        ),
        (r"\settings\npcres\武器图形类型表.txt", b"Weapon\n".to_vec()),
        (
            r"\settings\npcres\无坐骑行为关联表.txt",
            encode_gbk("武器显示类型\n"),
        ),
        (
            r"\settings\npcres\有坐骑行为关联表.txt",
            encode_gbk("武器显示类型\n"),
        ),
        (r"\image\passby\029\029.mesh", mesh),
        (r"\image\passby\029\029a.Mtl", mtl_029a_bytes),
        (r"\image\passby\029\029a.Ani", ani_029a),
        (
            r"\image\passby\029\texture\npc_tex029a.tga",
            dummy_tga.clone(),
        ),
        (
            r"\image\passby\029\texture\npc_tex029aw.tga",
            dummy_tga.clone(),
        ),
        (
            r"\image\passby\029\texture\npc_tex029a_alpha.tga",
            dummy_tga,
        ),
    ];

    let pak = build_synthetic_pak(entries);
    let mut vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);

    // Direct unit boundary check on resolve_subset_textures_from_mtl:
    // separate opacity vs opacity-only (resolves as primary texture, opacity_path = None) vs same-file opacity (opacity_path = None).
    let boundary_mtl = MaterialFile::parse(&build_synthetic_multi_subset_mtl(&[
        &[
            (
                "*MAP_DIFFUSE",
                r"D:\Work\passby\029\texture\npc_tex029a.tga",
            ),
            (
                "*MAP_OPACITY",
                r"D:\Work\passby\029\texture\npc_tex029a_alpha.tga",
            ),
        ],
        &[(
            "*MAP_OPACITY",
            r"D:\Work\passby\029\texture\npc_tex029a_alpha.tga",
        )],
        &[
            (
                "*MAP_DIFFUSE",
                r"D:\Work\passby\029\texture\npc_tex029aw.tga",
            ),
            (
                "*MAP_OPACITY",
                r"D:\Work\passby\029\texture\npc_tex029aw.tga",
            ),
        ],
    ]))
    .expect("parse boundary mtl");
    let resolved_boundary =
        resolve_subset_textures_from_mtl(&vfs, r"\image\passby\029\029a.Mtl", &boundary_mtl);
    assert_eq!(
        resolved_boundary,
        vec![
            Some(ResolvedTextureSource {
                diffuse_path: r"\image\passby\029\texture\npc_tex029a.tga".to_string(),
                opacity_path: Some(r"\image\passby\029\texture\npc_tex029a_alpha.tga".to_string()),
            }),
            Some(ResolvedTextureSource {
                diffuse_path: r"\image\passby\029\texture\npc_tex029a_alpha.tga".to_string(),
                opacity_path: None,
            }),
            Some(ResolvedTextureSource {
                diffuse_path: r"\image\passby\029\texture\npc_tex029aw.tga".to_string(),
                opacity_path: None,
            }),
        ]
    );

    // Production path: WorldSimulation -> WorldRenderBridge::reconcile_active_entities -> NpcVisualCache::load_model.
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    sim.world.recenter_region_window(ACTIVE_CENTER);
    let player_key = sim
        .world
        .spawn_from_setting_idx(300, (1u32 << 16) | 1, Some(PLAYER_MPS))
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(player_key, 300));
    sim.world
        .spawn_from_setting_idx(301, (1u32 << 16) | 1, Some(NPC_MPS))
        .expect("spawn 029a npc");

    let camera = IsometricCamera::with_focus(NPC_MPS.0, NPC_MPS.1, 1024, 768);
    let reconciler = VisualPositionReconciler::new();
    let frame = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    let npc_item = frame
        .scene
        .items()
        .iter()
        .find(|item| item.entity_id == 301)
        .expect("029a NPC mesh must be queued");

    let expected_sub0_tga = r"\image\passby\029\texture\npc_tex029a.tga";
    let expected_sub1_tga = r"\image\passby\029\texture\npc_tex029aw.tga";
    let expected_sub0_hash = hash_gbk_path(expected_sub0_tga);
    let expected_sub1_hash = hash_gbk_path(expected_sub1_tga);
    assert_ne!(expected_sub0_hash, expected_sub1_hash);

    match &npc_item.item {
        SceneItem::Mesh(mesh_item) => {
            assert_eq!(mesh_item.texture_hash, Some(expected_sub0_hash));
            assert_eq!(
                mesh_item.subset_texture_hashes.as_ref(),
                &[Some(expected_sub0_hash), Some(expected_sub1_hash)]
            );
        }
        other => panic!("expected SceneItem::Mesh, got {other:?}"),
    }

    assert_eq!(
        sim.resolved_texture_path(expected_sub0_hash),
        Some(expected_sub0_tga)
    );
    assert_eq!(
        sim.resolved_texture_source(expected_sub0_hash),
        Some((expected_sub0_tga, None))
    );
    assert_eq!(
        sim.resolved_texture_path(expected_sub1_hash),
        Some(expected_sub1_tga)
    );
    assert_eq!(
        sim.resolved_texture_source(expected_sub1_hash),
        Some((expected_sub1_tga, None))
    );
}
