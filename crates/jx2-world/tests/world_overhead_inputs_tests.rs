//! Integration tests for overhead producer inputs (`TASK-11-06-63`):
//! - `KNpc+0x2a8` `stall_state` from `0x25` `flags1` `hint == 1` (`0x004e4ad2..0x004e4aea -> 0x004abb70`)
//! - `KNpc+0x1d8 == -1` `custom_text_title_enabled` from kind-5 `0x24` `tong_banner_raw` (`0x004e384e..0x004e3942`)
//! - `0x23` spawn defaults and `+0x8c` / `+0xcc` overhead string copies.

use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{NpcTemplateTable, WorldState, WorldSyncHandler};

fn decode_wire<P: EncodePacket>(dispatcher: &mut ProtocolDispatcher, packet: &P) -> ServerPacket {
    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).expect("encode S2C packet");
    dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C packet")
}

fn deliver_wire<P: EncodePacket>(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    packet: &P,
    tick: u64,
) {
    let decoded = decode_wire(dispatcher, packet);
    sync.handle_packet(world, &decoded, tick);
}

#[test]
fn overhead_inputs_wire_stall_state_and_custom_title_mode() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 100,
            region_id: 0x0003_0003,
            weather: 0,
            reserved: [0; 4],
        },
        1,
    );

    // `0x23` spawn initializes `stall_state == 0`, `custom_text_title_enabled == false`,
    // and copies `+0x8c` -> `stall_name` and `+0xcc` -> `secondary_name`.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 50,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 100 * 32,
            map_y: 100 * 32,
            state_flags: 0,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: "Local Title".to_string(),
            name: "LocalHero".to_string(),
            secondary_name: "Local Stall".to_string(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        },
        2,
    );

    let local_key = world.get_by_dw_id(1001).expect("local player spawned");
    let local = world.get(local_key).expect("local entity");
    assert_eq!(local.stall_state, 0);
    assert!(!local.custom_text_title_enabled);
    assert_eq!(local.stall_name, "Local Title");
    assert_eq!(local.secondary_name, "Local Stall");

    // Kind-5 `0x24` with `tong_banner_raw = 0x00ff_ffff` sets `custom_text_title_enabled == true`,
    // `stall_name == "Sword Saint"`, and `secondary_name == "Best Potions"`.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcNormalSync {
            id: 2001,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 5,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0x00ff_ffff,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: "Best Potions".to_string(),
            stall_name: "Sword Saint".to_string(),
            title: String::new(),
            name: "RemoteHero".to_string(),
        },
        3,
    );

    let remote_key = world.get_by_dw_id(2001).expect("remote player spawned");
    let remote = world.get(remote_key).expect("remote entity");
    assert!(remote.custom_text_title_enabled);
    assert_eq!(remote.stall_name, "Sword Saint");
    assert_eq!(remote.secondary_name, "Best Potions");
    assert_eq!(remote.stall_state, 0);

    // Follow-up kind-5 `0x24` with `tong_banner_raw = 0x0001_0002` clears `custom_text_title_enabled`.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcNormalSync {
            id: 2001,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 5,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0x0001_0002,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: "Best Potions".to_string(),
            stall_name: "Sword Saint".to_string(),
            title: String::new(),
            name: "RemoteHero".to_string(),
        },
        4,
    );
    assert!(!world.get(remote_key).unwrap().custom_text_title_enabled);

    // Non-player `0x24` (`kind = 6` Dialoger) with `tong_banner_raw = 0x00ff_ffff` leaves
    // `custom_text_title_enabled == false` (`0x004e3841: cmp kind, 5`).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcNormalSync {
            id: 3001,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 6,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0x00ff_ffff,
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
            name: "DialogerNpc".to_string(),
        },
        5,
    );
    let dialoger_key = world.get_by_dw_id(3001).expect("dialoger spawned");
    assert!(!world.get(dialoger_key).unwrap().custom_text_title_enabled);

    // `0x25` with `hint = 1, val8 = 2` sets `stall_state == 2` without incrementing
    // `unhandled_subcommands`; `0x25` with `hint = 1, val8 = 0` clears `stall_state == 0`.
    let before_unhandled = sync.stats.unhandled_subcommands;
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcPosMinSync {
            id: 2001,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: (1 << 12) | (2 << 8) | (1 << 4),
            flags2: 0,
        },
        6,
    );
    assert_eq!(sync.stats.unhandled_subcommands, before_unhandled);
    assert_eq!(world.get(remote_key).unwrap().stall_state, 2);

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcPosMinSync {
            id: 2001,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: (1 << 12) | (1 << 4),
            flags2: 0,
        },
        7,
    );
    assert_eq!(sync.stats.unhandled_subcommands, before_unhandled);
    assert_eq!(world.get(remote_key).unwrap().stall_state, 0);
}
