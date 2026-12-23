//! Shared fixtures for the world-relation integration tests
//! (`world_relation_tests`, `world_relation_master_tests`,
//! `world_relation_packet_tests`, `world_relation_custom_camp_tests`).

use jx2_world::{
    EntityEquipment, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind, PlayerNormalSyncMirror,
    WorldEntity,
};
use slotmap::KeyData;

pub fn test_entity(kind: NpcKind, doing: NpcDoing, key_seed: u64) -> WorldEntity {
    WorldEntity {
        key: KeyData::from_ffi(key_seed).into(),
        dw_id: (key_seed & 0xffff_ffff) as u32,
        template_id: 1,
        level: 10,
        sex: 0,
        figure: 0,
        kind,
        series: FiveElementSeries::Metal,
        camp: 1,
        route: 0,
        current_camp: 1,
        name: "RelationProbe".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: "Probe".into(),
        walk_speed: 8,
        run_speed: 12,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing,
        cur_frame: 0,
        total_frames: 0,
        action_durations: Default::default(),
        duration_fallbacks: 0,
        target_mps: None,
        spatial: MapCellCoord::default(),
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
    }
}

pub fn npc_normal_packet(
    id: u32,
    kind: u8,
    camp: u8,
    state_byte: u8,
    aux_flag_0: u8,
    linked_npc_ids: [u32; 5],
    master_id: u32,
) -> jx2_protocol::dispatcher::ServerPacket {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};

    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte,
        stats_3d_41: [0; 5],
        camp,
        command_params: [0; 5],
        aux_flags_57_5d: [aux_flag_0, 0, 0, 0, 0, 0, 0],
        linked_npc_ids,
        master_id,
        tong_banner_raw: 0,
        tong_name_id: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Npc{id}"),
    }))
}

#[allow(clippy::too_many_arguments)]
pub fn npc_normal_packet_with_custom(
    id: u32,
    kind: u8,
    camp: u8,
    state_byte: u8,
    aux_flag_0: u8,
    linked_npc_ids: [u32; 5],
    master_id: u32,
    aux_c7: u32,
) -> jx2_protocol::dispatcher::ServerPacket {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};

    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte,
        stats_3d_41: [0; 5],
        camp,
        command_params: [0; 5],
        aux_flags_57_5d: [aux_flag_0, 0, 0, 0, 0, 0, 0],
        linked_npc_ids,
        master_id,
        tong_banner_raw: 0,
        tong_name_id: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Npc{id}"),
    }))
}

pub fn state_raw_with_owner(owner_id: u32, tail: [u8; 4]) -> [u8; 8] {
    let mut state_raw = [0u8; 8];
    state_raw[..4].copy_from_slice(&owner_id.to_le_bytes());
    state_raw[4..].copy_from_slice(&tail);
    state_raw
}

pub fn decode_0x40_packet(
    id: u32,
    npc_setting_idx: u32,
    mps: (u32, u32),
    life_percent: u8,
    duration_s: u8,
    state_raw: [u8; 8],
) -> jx2_protocol::dispatcher::ServerPacket {
    use jx2_protocol::ProtocolDispatcher;

    let mut bytes = [0u8; 25];
    bytes[0] = 0x40;
    bytes[1..5].copy_from_slice(&id.to_le_bytes());
    bytes[5..9].copy_from_slice(&npc_setting_idx.to_le_bytes());
    let word_x = (mps.0 & 0x00FF_FFFF) | (u32::from(life_percent) << 24);
    let word_y = (mps.1 & 0x00FF_FFFF) | (u32::from(duration_s) << 24);
    bytes[9..13].copy_from_slice(&word_x.to_le_bytes());
    bytes[13..17].copy_from_slice(&word_y.to_le_bytes());
    bytes[17..25].copy_from_slice(&state_raw);

    ProtocolDispatcher::new()
        .decode_s2c(&bytes)
        .expect("0x40 wire frame must decode")
}
