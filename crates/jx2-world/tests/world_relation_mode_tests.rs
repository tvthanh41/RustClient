//! Relation rows 10–12 (`0x00493c37..0x00493db9`) mode/DWORD predicate tests
//! (TASK-11-06-53).
//! Evidence: `docs/evidence/social-relation-predicates.md` claims 11, 14, and 2026-11-23 addenda.
//! Shared fixtures: `relation_common`.

#[allow(dead_code)]
mod relation_common;

use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCustomCampSync, S2cNpcNormalSync,
    S2cNpcTagValueSync, S2cNpcTongSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{
    evaluate_verified_prefix_with_lookup, CustomCampTable, LocalPkRelationView, NpcDoing, NpcKind,
    NpcTemplateTable, RelationContext, RelationOutcome, RelationRaw, ViewerCounterpartView,
    WorldEntity, WorldState, WorldSyncHandler, RELATION_RAW_MODE_GATE_200,
    RELATION_RAW_MODE_GATE_400, RELATION_RAW_OBSERVED_NEUTRAL, RELATION_RAW_PLAYER_CAMP_ZERO,
    RELATION_RAW_TARGET_DOING_5_6,
};

use relation_common::test_entity;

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

fn kind5_player_fixture(
    key_seed: u64,
    camp: u8,
    custom_camp: u32,
    tt_210: Option<i8>,
    mode_211: Option<i8>,
    submode_212: Option<i8>,
    tong_name_id: Option<u32>,
) -> WorldEntity {
    let mut entity = test_entity(NpcKind::Player, NpcDoing::Stand, key_seed);
    entity.camp = camp;
    entity.custom_camp = Some(custom_camp);
    entity.relation_byte_210 = tt_210;
    entity.relation_mode_211 = mode_211;
    entity.relation_submode_212 = submode_212;
    entity.tong_name_id = tong_name_id;
    entity
}

fn eval_pair(viewer: &WorldEntity, target: &WorldEntity, ctx: &RelationContext) -> RelationOutcome {
    let empty_table = CustomCampTable::new();
    evaluate_verified_prefix_with_lookup(
        Some(viewer),
        Some(target),
        ctx,
        |_| None,
        &empty_table,
        |_, _| ViewerCounterpartView::VerifiedAbsent,
        LocalPkRelationView::Unavailable,
    )
}

fn assert_peace_outcomes(viewer: &WorldEntity, target: &mut WorldEntity, label: &str) {
    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let ctx_viewer_peace = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let ctx_target_peace = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(true),
        team_shortcut: Some(false),
    };
    let ctx_missing = RelationContext::without_peace().with_team_shortcut(false);

    target.doing = NpcDoing::Stand;
    assert_eq!(
        eval_pair(viewer, target, &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "{label}: Stand hostile peace -> 0x8"
    );
    assert_eq!(
        eval_pair(viewer, target, &ctx_viewer_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
        "{label}: Stand viewer_peace=true -> 0x1"
    );
    assert_eq!(
        eval_pair(viewer, target, &ctx_target_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
        "{label}: Stand target_peace=true -> 0x1"
    );
    assert_eq!(
        eval_pair(viewer, target, &ctx_missing),
        RelationOutcome::ConservativeUnknown {
            reason: "unobserved conditional peace input",
        },
        "{label}: missing peace -> ConservativeUnknown"
    );

    for doing in [NpcDoing::Death, NpcDoing::Corpse] {
        target.doing = doing;
        assert_eq!(
            eval_pair(viewer, target, &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(0x20)),
            "{label}: {doing:?} hostile peace -> 0x20"
        );
        assert_eq!(
            eval_pair(viewer, target, &ctx_viewer_peace),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
            "{label}: {doing:?} viewer_peace=true -> 0x1"
        );
    }
    target.doing = NpcDoing::Stand;
}

fn assert_gate_outcomes(
    viewer: &WorldEntity,
    target: &mut WorldEntity,
    default_raw: u32,
    label: &str,
) {
    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    target.doing = NpcDoing::Stand;
    assert_eq!(
        eval_pair(viewer, target, &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(default_raw)),
        "{label}: Stand -> {default_raw:#x}"
    );
    for doing in [NpcDoing::Death, NpcDoing::Corpse] {
        target.doing = doing;
        assert_eq!(
            eval_pair(viewer, target, &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6)),
            "{label}: {doing:?} -> 0x10"
        );
    }
    target.doing = NpcDoing::Stand;
}

#[test]
fn mode_block_rows_10_to_12_match_binary() {
    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };

    // -------------------------------------------------------------------------
    // Row 10: mv == 1
    // -------------------------------------------------------------------------

    // Signed tt = -128 (0x80) must NOT fire `tt >= 4`; mt == 0 falls through to 0x200 gate.
    let v_mv1_gv0 = kind5_player_fixture(0x101, 1, 11, Some(0), Some(1), Some(2), Some(0));
    let mut t_tt_neg128 =
        kind5_player_fixture(0x102, 2, 22, Some(-128), Some(0), Some(2), Some(99));
    assert_gate_outcomes(
        &v_mv1_gv0,
        &mut t_tt_neg128,
        RELATION_RAW_MODE_GATE_200,
        "mv==1, tt=-128 (0x80 signed), mt==0",
    );

    // tt == 4 with mt == 0 fires `tt >= 4 && mt != 1` -> conditional peace (0x8/0x20/0x1).
    let mut t_tt4_mt0 = kind5_player_fixture(0x103, 2, 22, Some(4), Some(0), Some(2), Some(99));
    assert_peace_outcomes(&v_mv1_gv0, &mut t_tt4_mt0, "mv==1, tt==4, mt==0");

    // tt == 4 with mt == 1 bypasses `tt >= 4` and reaches submode comparison (`sv == st` -> 0x400,
    // `sv != st` -> peace).
    let mut t_tt4_mt1_same =
        kind5_player_fixture(0x104, 2, 22, Some(4), Some(1), Some(2), Some(99));
    assert_gate_outcomes(
        &v_mv1_gv0,
        &mut t_tt4_mt1_same,
        RELATION_RAW_MODE_GATE_400,
        "mv==1, tt==4, mt==1, sv==st",
    );
    let mut t_tt4_mt1_diff =
        kind5_player_fixture(0x105, 2, 22, Some(4), Some(1), Some(5), Some(99));
    assert_peace_outcomes(
        &v_mv1_gv0,
        &mut t_tt4_mt1_diff,
        "mv==1, tt==4, mt==1, sv!=st",
    );

    // mt == 3: gv == 0 -> peace, gv != 0 -> 0x200 gate.
    let mut t_mt3 = kind5_player_fixture(0x106, 2, 22, Some(0), Some(3), Some(0), Some(99));
    assert_peace_outcomes(&v_mv1_gv0, &mut t_mt3, "mv==1, mt==3, gv==0");
    let v_mv1_gv_nonzero = kind5_player_fixture(0x107, 1, 11, Some(0), Some(1), Some(2), Some(77));
    assert_gate_outcomes(
        &v_mv1_gv_nonzero,
        &mut t_mt3,
        RELATION_RAW_MODE_GATE_200,
        "mv==1, mt==3, gv!=0",
    );

    // mt == 2 -> peace (with tt < 4 so mt==2 arm itself is exercised).
    let mut t_mt2 = kind5_player_fixture(0x108, 2, 22, Some(-1), Some(2), Some(0), Some(99));
    assert_peace_outcomes(&v_mv1_gv_nonzero, &mut t_mt2, "mv==1, mt==2");

    // -------------------------------------------------------------------------
    // Row 11: mv == 2 and mv == 3
    // -------------------------------------------------------------------------

    // mv == 2 -> peace (lazily ignores unobserved target mode/byte/submode/tong fields).
    let v_mv2 = kind5_player_fixture(0x109, 1, 11, None, Some(2), None, None);
    let mut t_unobserved = kind5_player_fixture(0x10a, 2, 22, None, None, None, None);
    assert_peace_outcomes(&v_mv2, &mut t_unobserved, "mv==2 (lazy fields)");

    // mv == 3 -> gv == gt -> 0x4 gate; gv != gt -> peace (even when both are observed 0 vs nonzero).
    let v_mv3_g100 = kind5_player_fixture(0x10b, 1, 11, None, Some(3), None, Some(100));
    let mut t_g100 = kind5_player_fixture(0x10c, 2, 22, None, None, None, Some(100));
    assert_gate_outcomes(
        &v_mv3_g100,
        &mut t_g100,
        RELATION_RAW_PLAYER_CAMP_ZERO,
        "mv==3, gv==gt",
    );
    let v_mv3_g0 = kind5_player_fixture(0x10d, 1, 11, None, Some(3), None, Some(0));
    let mut t_g0 = kind5_player_fixture(0x10e, 2, 22, None, None, None, Some(0));
    assert_gate_outcomes(
        &v_mv3_g0,
        &mut t_g0,
        RELATION_RAW_PLAYER_CAMP_ZERO,
        "mv==3, gv==gt==0",
    );
    let mut t_g200 = kind5_player_fixture(0x10f, 2, 22, None, None, None, Some(200));
    assert_peace_outcomes(&v_mv3_g100, &mut t_g200, "mv==3, gv!=gt");

    // -------------------------------------------------------------------------
    // Row 12: final arm (`mv` outside {1, 2, 3})
    // -------------------------------------------------------------------------
    let v_mv0 = kind5_player_fixture(0x110, 1, 11, None, Some(0), None, None);
    for mt in [1i8, 2, 3] {
        let mut t_mt = kind5_player_fixture(0x111, 2, 22, None, Some(mt), None, None);
        assert_gate_outcomes(
            &v_mv0,
            &mut t_mt,
            RELATION_RAW_OBSERVED_NEUTRAL,
            &format!("mv==0, mt=={mt} -> 0x1"),
        );
    }
    for mt in [0i8, 4, -1] {
        let mut t_mt = kind5_player_fixture(0x112, 2, 22, None, Some(mt), None, None);
        assert_gate_outcomes(
            &v_mv0,
            &mut t_mt,
            RELATION_RAW_MODE_GATE_200,
            &format!("mv==0, mt=={mt} -> 0x200"),
        );
    }

    // -------------------------------------------------------------------------
    // Unobserved `None` vs observed `Some(0)` stays ConservativeUnknown on every arm
    // -------------------------------------------------------------------------
    let v_none_mv = kind5_player_fixture(0x120, 1, 11, Some(0), None, Some(0), Some(0));
    let t_zeroed = kind5_player_fixture(0x121, 2, 22, Some(0), Some(0), Some(0), Some(0));
    assert!(matches!(
        eval_pair(&v_none_mv, &t_zeroed, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let t_none_tt = kind5_player_fixture(0x122, 2, 22, None, Some(0), Some(0), Some(0));
    assert!(matches!(
        eval_pair(&v_mv1_gv0, &t_none_tt, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let t_none_mt = kind5_player_fixture(0x123, 2, 22, Some(0), None, Some(0), Some(0));
    assert!(matches!(
        eval_pair(&v_mv1_gv0, &t_none_mt, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let v_mv1_none_gv = kind5_player_fixture(0x124, 1, 11, Some(0), Some(1), Some(0), None);
    assert!(matches!(
        eval_pair(&v_mv1_none_gv, &t_mt3, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let v_mv1_none_sv = kind5_player_fixture(0x125, 1, 11, Some(0), Some(1), None, Some(0));
    let t_mt1_none_st = kind5_player_fixture(0x126, 2, 22, Some(0), Some(1), None, Some(0));
    assert!(matches!(
        eval_pair(&v_mv1_none_sv, &t_tt4_mt1_same, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        eval_pair(&v_mv1_gv0, &t_mt1_none_st, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let v_mv3_none_gv = kind5_player_fixture(0x127, 1, 11, None, Some(3), None, None);
    assert!(matches!(
        eval_pair(&v_mv3_none_gv, &t_g100, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    let t_none_gt = kind5_player_fixture(0x128, 2, 22, None, None, None, None);
    assert!(matches!(
        eval_pair(&v_mv3_g100, &t_none_gt, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    assert!(matches!(
        eval_pair(&v_mv0, &t_unobserved, &ctx_hostile),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}

fn npc_normal(
    id: u32,
    camp: u8,
    aux0: u8,
    aux1: u8,
    tong_name_id: u32,
    custom_camp: u32,
) -> S2cNpcNormalSync {
    S2cNpcNormalSync {
        id,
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
        camp,
        command_params: [0; 5],
        aux_flags_57_5d: [aux0, aux1, 0, 0, 0, 0, 0],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: custom_camp,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Player{id}"),
    }
}

fn player_normal(id: u32, camp: u8, aux_0c: u8, tong_name_id: u32) -> S2cPlayerNormalSync {
    S2cPlayerNormalSync {
        player_id: id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 40,
        camp,
        raw_0b: 0,
        aux_0c,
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
        mana: 50,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 100 * 32,
        map_y: 100 * 32,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: format!("Local{id}"),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id,
    }
}

fn pk_sub3_payload(mode: u8, id: u32) -> Vec<u8> {
    let mut payload = Vec::with_capacity(5);
    payload.push(mode);
    payload.extend_from_slice(&id.to_le_bytes());
    payload
}

#[test]
fn mode_sync_preserves_relation_precedence() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    const ID_LOCAL: u32 = 7001;
    const ID_REMOTE_B: u32 = 7002;
    const ID_REMOTE_C: u32 = 7003;

    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let ctx_viewer_peace = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
        next_tick(),
    );

    // -------------------------------------------------------------------------
    // 1. Remote 0x24 kind-5 pair (VerifiedAbsent): 0x24, 0x34, and 0x65 wire updates
    // -------------------------------------------------------------------------
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(ID_REMOTE_B, 2, 0, 0x21, 111, 222),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(ID_REMOTE_C, 3, 0, 0x21, 333, 333),
        next_tick(),
    );
    let key_b = world.get_by_dw_id(ID_REMOTE_B).expect("remote B spawned");
    let key_c = world.get_by_dw_id(ID_REMOTE_C).expect("remote C spawned");

    // Initial kind-5 0x24: mv=1, sv=2, mt=1, st=2 -> 0x400.
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_MODE_GATE_400))
    );

    // Kind-5 0x24 update on C changes mt=0, st=2 (0x20) -> flips 0x400 to 0x200.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(ID_REMOTE_C, 3, 0, 0x20, 333, 333),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_MODE_GATE_200))
    );

    // Restore C to mt=1, st=2 -> 0x400, then live 0x34 tag 0x52 on B flips sv=1 (0x11) -> peace 0x8.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(ID_REMOTE_C, 3, 0, 0x21, 333, 333),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_MODE_GATE_400))
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: ID_REMOTE_B,
            pairs: vec![(0x52, 0x11)],
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "0x34 tag 0x52 changing sv from 2 to 1 must flip mv==1,mt==1 from 0x400 to peace 0x8"
    );

    // Live 0x34 tag 0x52 sets B to mv=3 (0x03): initially gv=111 != gt=333 -> peace 0x8;
    // then live 0x65 sets B's tong_name_id to 333 -> gv == gt -> 0x4;
    // then live 0x65 sets B's tong_name_id to 444 -> gv != gt -> peace 0x8.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: ID_REMOTE_B,
            pairs: vec![(0x52, 0x03)],
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8))
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: ID_REMOTE_B,
            tong_figure: 1,
            tong_name_id: 333,
            tong_flag: 0,
            tong_name: "Guild333".to_string(),
            tong_title: String::new(),
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "live 0x65 matching tong_name_id must flip mv==3 from peace 0x8 to 0x4"
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: ID_REMOTE_B,
            tong_figure: 1,
            tong_name_id: 444,
            tong_flag: 0,
            tong_name: "Guild444".to_string(),
            tong_title: String::new(),
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "live 0x65 mismatching tong_name_id must flip mv==3 back to peace 0x8"
    );

    // -------------------------------------------------------------------------
    // 2. Local 0x23 player + 0x34 tag 0x52 + 0x23 refresh after verified Row-9 fallthrough
    // -------------------------------------------------------------------------
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(ID_LOCAL, 1, 0, 500),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcCustomCampSync {
            id: ID_LOCAL,
            custom_camp: 111,
        },
        next_tick(),
    );
    let key_local = world.get_by_dw_id(ID_LOCAL).expect("local player spawned");

    // Initially 0x23 leaves 211/212 None -> rows 10-12 hold conservatively after Row-9 fallthrough.
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "unobserved viewer mode byte (+0x211) for rows 10-12",
        }
    );

    // 0x34 tag 0x52 sets local mv=3, sv=0 (0x03): gv=500 != gt=333 -> peace 0x8.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: ID_LOCAL,
            pairs: vec![(0x52, 0x03)],
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8))
    );

    // 0x23 refresh preserves 211/212 (`mv=3`) while updating tong_name_id to 333 -> flips to 0x4.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(ID_LOCAL, 1, 2, 333),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "0x23 refresh preserving mv==3 while updating tong_name_id==333 must evaluate row-11 gv==gt -> 0x4"
    );

    // -------------------------------------------------------------------------
    // 3. Negative precedence controls: Row 9 must beat rows 10-12 (0x400)
    // -------------------------------------------------------------------------
    // Set local to mv=1, sv=2 (0x21) matching C (mt=1, st=2), which yields 0x400 when Row 9 falls through.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: ID_LOCAL,
            pairs: vec![(0x52, 0x21)],
        },
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_MODE_GATE_400))
    );

    // Activate Row-9 enmity (0x3A sub-cmd 3 mode 2 targeting C): Row 9 must win with peace (0x8/0x1),
    // never leaking 0x400 from rows 10-12.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_C)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "active Row-9 enmity must precede rows 10-12 (0x400)"
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_viewer_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
        "active Row-9 enmity with viewer_peace=true must return 0x1, not 0x400"
    );

    // Detached 0x22 + 0x3A sub-cmd 3 + rebind 0x23 + 0x34 tag 0x52 (0x400 setup):
    // local_pk is Unavailable -> Row 9 must stop conservatively, never leaking rows 10-12.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 2,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_C)),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(ID_LOCAL, 1, 0, 500),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcCustomCampSync {
            id: ID_LOCAL,
            custom_camp: 111,
        },
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: ID_LOCAL,
            pairs: vec![(0x52, 0x21)],
        },
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(ID_REMOTE_C, 3, 0, 0x21, 333, 333),
        next_tick(),
    );
    let key_local_rebound = world.get_by_dw_id(ID_LOCAL).expect("local rebound");
    let key_c_rebound = world.get_by_dw_id(ID_REMOTE_C).expect("remote C rebound");
    assert_eq!(
        world.evaluate_relation(Some(key_local_rebound), Some(key_c_rebound), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "local PK state unavailable for row-9 block A",
        },
        "Unavailable local_pk after detached 0x22+0x3A must stop at Row 9 and never leak rows 10-12"
    );
}
