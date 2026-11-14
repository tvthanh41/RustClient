//! `TASK-11-06-05`: evidence-based relations and mode-mirror consumer.
//!
//! Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`,
//! `19,681,280` bytes,
//! `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
//! (private-server repack, not proof of official VNG rules).
//!
//! Extraction commands (read-only, no tool installation):
//! `objdump -s --start-address=0x008f8160 --stop-address=0x008f8560 <exe>`
//! `objdump -d -M intel --start-address=0x00493450 --stop-address=0x00494100 <exe>`
//! `objdump -d -M intel --start-address=0x004ae130 --stop-address=0x004ae280 <exe>`
//!
//! No GPU device is required. No production caller exists yet: the verified
//! prefix is explicitly public library API for `TASK-11-06-07` (`build_overhead`
//! display adapter), per the parent wiring exception.

use jx2_world::{
    base_relation_value, display_category_for_raw, evaluate_verified_prefix, EntityEquipment,
    EntityKey, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind, PlayerNormalSyncMirror,
    RelationContext, RelationDisplay, RelationOutcome, RelationRaw, WorldEntity,
    BASE_RELATION_TABLE, RELATION_RAW_KIND6_GATE_DEFAULT, RELATION_RAW_OBSERVED_NEUTRAL,
    RELATION_RAW_PLAYER_CAMP_ZERO, RELATION_RAW_SELF, RELATION_RAW_TARGET_DOING_5_6,
};
use slotmap::KeyData;

fn test_entity(kind: NpcKind, doing: NpcDoing, key_seed: u64) -> WorldEntity {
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
        current_camp: 1,
        name: "RelationProbe".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        stall_name: String::new(),
        secondary_name: String::new(),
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
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
    }
}

/// AC-1: the lookup matches the independently extracted `256`-entry fixture,
/// covers asymmetric pairs and valid/invalid kinds, and never clamps.
#[test]
fn base_relation_fixture_matches_all_kind_pairs() {
    // Independently extracted expectation from the `0x008f8160` dump: rows
    // `0..4` share `[1,1,1,1,1,8,1,8,8,1,1,1,8,1,1,1]`, rows `5/7/12` share
    // `[8,8,8,8,8,1,1,1,1,1,1,1,1,1,1,1]`, all other rows are all `1`.
    let monster_row = [1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1];
    let player_like_row = [8, 8, 8, 8, 8, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
    let peaceful_row = [1; 16];
    let expected_rows: [&[u32; 16]; 16] = [
        &monster_row,
        &monster_row,
        &monster_row,
        &monster_row,
        &monster_row,
        &player_like_row,
        &peaceful_row,
        &player_like_row,
        &peaceful_row,
        &peaceful_row,
        &peaceful_row,
        &peaceful_row,
        &player_like_row,
        &peaceful_row,
        &peaceful_row,
        &peaceful_row,
    ];
    let mut expected = [0u32; 256];
    for (row, values) in expected_rows.iter().enumerate() {
        for (col, value) in values.iter().enumerate() {
            expected[row * 16 + col] = *value;
        }
    }
    assert_eq!(
        BASE_RELATION_TABLE, expected,
        "TASK-11-06-05: base table must match the independent 0x008f8160 extraction"
    );

    // Every valid kind pair resolves through the orientation
    // `viewer * 16 + target` (stride `64` bytes at `VA 0x00493432`).
    for viewer_raw in 0..16 {
        for target_raw in 0..16 {
            let viewer = NpcKind::from_raw(viewer_raw);
            let target = NpcKind::from_raw(target_raw);
            assert_eq!(
                viewer.relation_index(),
                Some(viewer_raw as usize),
                "valid viewer kind {viewer_raw} keeps its matrix index"
            );
            let got = base_relation_value(viewer, target);
            assert_eq!(
                got,
                Some(expected[viewer_raw as usize * 16 + target_raw as usize]),
                "orientation viewer={viewer_raw} target={target_raw}"
            );
        }
    }

    // Spot checks from the dumped matrix, including cross-row pairs.
    assert_eq!(
        base_relation_value(NpcKind::CombatNpc, NpcKind::Player),
        Some(8)
    );
    assert_eq!(
        base_relation_value(NpcKind::Player, NpcKind::CombatNpc),
        Some(8)
    );
    assert_eq!(
        base_relation_value(NpcKind::Player, NpcKind::Player),
        Some(1)
    );
    assert_eq!(
        base_relation_value(NpcKind::Dialoger, NpcKind::Player),
        Some(1)
    );
    assert_eq!(base_relation_value(NpcKind::Pet, NpcKind::Guard), Some(1));

    // Invalid kinds never clamp into row `15`.
    assert_eq!(base_relation_value(NpcKind::Unknown, NpcKind::Player), None);
    assert_eq!(base_relation_value(NpcKind::Player, NpcKind::Unknown), None);
    assert_eq!(
        base_relation_value(NpcKind::Other(16), NpcKind::Player),
        None
    );
    assert_eq!(
        base_relation_value(NpcKind::Player, NpcKind::Other(255)),
        None
    );
    // A stale key idea: an unknown kind is not silently treated as peaceful.
    assert_ne!(
        base_relation_value(NpcKind::Unknown, NpcKind::Unknown),
        Some(1)
    );
}

/// AC-2: self and the kind-`6` gate preserve verified raw returns; peace stays opaque.
/// The obsolete kind-`6 = 0x8` claim must fail.
#[test]
fn relation_branches_preserve_verified_values() {
    let ctx = RelationContext::without_peace();

    // Self (`nIdx1 == nIdx2`) returns raw `0x2` at `VA 0x00493ed3`.
    let mut hero = test_entity(NpcKind::Player, NpcDoing::Stand, 0x11);
    hero.key = EntityKey::from(KeyData::from_ffi(0x77));
    let same_key = hero.key;
    let mut mirror = hero.clone();
    mirror.key = same_key;
    assert_eq!(
        evaluate_verified_prefix(Some(&hero), Some(&mirror), &ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF))
    );

    // Peace bytes are read only inside the conditional block at `VA 0x00493edd`
    // (TASK-11-06-27): the prefix must not turn one into a raw value.
    // The Unknown reason is diagnostic; `TASK-11-06-34` refines it.
    let viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x21);
    let target = test_entity(NpcKind::Monster, NpcDoing::Stand, 0x22);
    let peace_ctx = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
    };
    assert!(matches!(
        evaluate_verified_prefix(Some(&viewer), Some(&target), &peace_ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // Either kind raw `6` with target raw `m_Doing` `5`/`6` returns raw `0x10`.
    // Arm raw 5: the viewer is kind 6, the target (a Player) has raw doing 5.
    let player_doing_5 = test_entity(NpcKind::Player, NpcDoing::Death, 0x31);
    let kind6_viewer = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x33);
    assert_eq!(
        evaluate_verified_prefix(Some(&kind6_viewer), Some(&player_doing_5), &ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
    );
    // Arm raw 6: the target is kind 6 and has raw doing 6.
    let dialoger_doing_6 = test_entity(NpcKind::Dialoger, NpcDoing::Corpse, 0x34);
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer), Some(&dialoger_doing_6), &ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
    );

    // Alive kind-`6` returns raw `0x40` at `VA 0x00493ff3`, not `0x8`.
    let standing_dialoger = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x35);
    let outcome = evaluate_verified_prefix(Some(&viewer), Some(&standing_dialoger), &ctx);
    assert_eq!(
        outcome,
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT))
    );
    assert_ne!(
        outcome.raw_value(),
        Some(0x8),
        "obsolete kind-6 = 0x8 claim must fail; binary returns 0x40"
    );

    // Display adapter keeps raw and presentation separate.
    assert_eq!(
        display_category_for_raw(RELATION_RAW_SELF),
        RelationDisplay::SelfEntity
    );
    assert_eq!(
        display_category_for_raw(RELATION_RAW_PLAYER_CAMP_ZERO),
        RelationDisplay::PlayerTargetCampZero
    );
    assert_eq!(
        display_category_for_raw(RELATION_RAW_KIND6_GATE_DEFAULT),
        RelationDisplay::Kind6GateDefault
    );
    assert_eq!(
        display_category_for_raw(RELATION_RAW_TARGET_DOING_5_6),
        RelationDisplay::TargetDoing5Or6
    );
    // Raw `0x8` is also returned by the peace block (`VA 0x00493f2b`) and
    // `VA 0x00494079`; it must not be read as the base-table hostile value.
    assert_eq!(
        display_category_for_raw(0x8),
        RelationDisplay::ConservativeUnknown
    );
    // Other deferred raw returns (`0x20`, `0x100`, `0x20000`) also stay unknown.
    for deferred_raw in [0x20, 0x100, 0x20000] {
        assert_eq!(
            display_category_for_raw(deferred_raw),
            RelationDisplay::ConservativeUnknown
        );
    }
    // The base-table value `8` stays reachable only through `base_relation_value`.
    assert_eq!(
        base_relation_value(NpcKind::Player, NpcKind::Monster),
        Some(8)
    );
}

/// AC-3: missing/stale inputs, unresolved mode, and unowned camp/master/peace
/// never invent hostility or alliance.
#[test]
fn unknown_relation_inputs_are_not_invented() {
    let viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x41);
    let target = test_entity(NpcKind::Monster, NpcDoing::Stand, 0x42);

    // Missing viewer/target stays explicitly unknown.
    assert_eq!(
        evaluate_verified_prefix(None, Some(&target), &RelationContext::without_peace()),
        RelationOutcome::ConservativeUnknown {
            reason: "missing or stale viewer/target; no hostility fabricated",
        }
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer), None, &RelationContext::without_peace()),
        RelationOutcome::ConservativeUnknown {
            reason: "missing or stale viewer/target; no hostility fabricated",
        }
    );

    // Unobserved peace bytes do not trigger the `0x1` branch.
    // `TASK-11-06-34` refines the diagnostic reason (missing custom-camp vs
    // substitution); the guard is the Unknown outcome, not the exact string.
    let no_peace = RelationContext::without_peace();
    let outcome = evaluate_verified_prefix(Some(&viewer), Some(&target), &no_peace);
    assert!(
        matches!(outcome, RelationOutcome::ConservativeUnknown { .. }),
        "unproven Player-vs-Monster shape must stay unknown"
    );
    assert_ne!(outcome.raw_value(), Some(0x1));

    // `mode_val` (U-9) belongs to visibility (`0x004ae130`, TASK-11-06-06) and
    // never influences relation evaluation.
    let mut mode_a_target = target.clone();
    mode_a_target.mode_val = 3;
    let mut mode_b_target = target.clone();
    mode_b_target.mode_val = 7;
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer), Some(&mode_a_target), &no_peace),
        evaluate_verified_prefix(Some(&viewer), Some(&mode_b_target), &no_peace)
    );

    // `current_camp` (`[npc+0xab]`) is never read by `KNpcSet::GetRelation`:
    // differing `current_camp` on nonzero-`camp` players or monsters stays
    // unresolved (`ConservativeUnknown`) without fabricating `0x1`/`0x4`/`0x20`.
    let player_b = test_entity(NpcKind::Player, NpcDoing::Stand, 0x45);
    for mut candidate in [target.clone(), player_b.clone()] {
        for override_current_camp in [
            0u8,
            viewer.current_camp,
            viewer.current_camp.wrapping_add(1),
        ] {
            candidate.current_camp = override_current_camp;
            let outcome = evaluate_verified_prefix(Some(&viewer), Some(&candidate), &no_peace);
            assert!(
                matches!(outcome, RelationOutcome::ConservativeUnknown { .. }),
                "current_camp ({override_current_camp}) must not decide relation"
            );
            assert_ne!(outcome.raw_value(), Some(0x20));
            assert_ne!(outcome.raw_value(), Some(0x4));
        }
    }

    // Pet viewer without master resolution stays conservative unknown (and
    // Player viewer vs Pet target requires `+0xb4/+0xb8` master ownership check
    // at `VA 0x00494089`, so it also stays unknown here). Reasons are
    // diagnostic only; `TASK-11-06-34` refines them.
    let pet = test_entity(NpcKind::Pet, NpcDoing::Stand, 0x43);
    let player = test_entity(NpcKind::Player, NpcDoing::Stand, 0x44);
    assert!(matches!(
        evaluate_verified_prefix(Some(&pet), Some(&player), &no_peace),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        evaluate_verified_prefix(Some(&player), Some(&pet), &no_peace),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert_eq!(base_relation_value(NpcKind::Pet, NpcKind::Player), Some(1));
}

/// TASK-11-06-05 (AC-5 RE completion): `target.kind == 7` (`Pet`) with a
/// non-player viewer (`VA 0x00493521..0x0049353e -> 0x00493ea1`) and
/// `Player`-vs-`Player` `camp == 0` (`[npc+0xaa]` at `VA 0x00493925..0x00493968`)
/// match canonical `GetRelation` without consulting `current_camp` or peace.
#[test]
fn pet_nonplayer_and_player_camp_zero_branches_match_binary() {
    let no_peace = RelationContext::without_peace();
    let peace_set = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(true),
    };

    // Non-player viewer vs `Pet` target (`VA 0x00493521 -> 0x00493ea1`):
    // raw `0x1` when alive, raw `0x10` when target raw `m_Doing` is 5/6.
    let standing_pet = test_entity(NpcKind::Pet, NpcDoing::Stand, 0x81);
    let dead_pet = test_entity(NpcKind::Pet, NpcDoing::Death, 0x82);
    let corpse_pet = test_entity(NpcKind::Pet, NpcDoing::Corpse, 0x83);
    for viewer_kind in [
        NpcKind::Monster,
        NpcKind::CombatNpc,
        NpcKind::Guard,
        NpcKind::Pet,
    ] {
        let viewer = test_entity(viewer_kind, NpcDoing::Stand, 0x80);
        for ctx in [&no_peace, &peace_set] {
            assert_eq!(
                evaluate_verified_prefix(Some(&viewer), Some(&standing_pet), ctx),
                RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
                "{viewer_kind:?} vs standing Pet must return raw 0x1"
            );
            for defeated_pet in [&dead_pet, &corpse_pet] {
                assert_eq!(
                    evaluate_verified_prefix(Some(&viewer), Some(defeated_pet), ctx),
                    RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6)),
                    "{viewer_kind:?} vs defeated Pet must return raw 0x10"
                );
            }
        }
    }

    // `Player` vs `Player` with `[npc+0xaa]` `camp == 0` (`VA 0x00493925..0x00493968`):
    let mut viewer_camp0 = test_entity(NpcKind::Player, NpcDoing::Stand, 0x91);
    viewer_camp0.camp = 0;
    viewer_camp0.current_camp = 2; // `[+0xab]` ignored by `GetRelation`
    let mut target_camp0 = test_entity(NpcKind::Player, NpcDoing::Stand, 0x92);
    target_camp0.camp = 0;
    target_camp0.current_camp = 3;
    let mut target_camp0_death = test_entity(NpcKind::Player, NpcDoing::Death, 0x93);
    target_camp0_death.camp = 0;
    let mut viewer_camp1 = test_entity(NpcKind::Player, NpcDoing::Stand, 0x94);
    viewer_camp1.camp = 1;
    viewer_camp1.current_camp = 0; // nonzero `camp` must NOT trigger viewer.camp == 0
    let mut target_camp2 = test_entity(NpcKind::Player, NpcDoing::Stand, 0x95);
    target_camp2.camp = 2;
    target_camp2.current_camp = 0; // nonzero `camp` must NOT trigger target.camp == 0

    // `viewer.camp == 0` wins before `target.camp == 0` (`0x1` alive / `0x10` doing 5/6).
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_camp0), Some(&target_camp2), &no_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_camp0), Some(&target_camp0), &no_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_camp0), Some(&target_camp0_death), &no_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
    );

    // `viewer.camp != 0 && target.camp == 0` -> `0x4` alive (`0x00493f5d`), `0x10` doing 5/6 (`0x00493f51`).
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_camp1), Some(&target_camp0), &peace_set),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_camp1), Some(&target_camp0_death), &peace_set),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
    );

    // Both `camp != 0` stay unknown even when `current_camp` is `0`.
    assert!(matches!(
        evaluate_verified_prefix(Some(&viewer_camp1), Some(&target_camp2), &no_peace),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}

/// TASK-11-06-26: viewer raw `m_Doing` `5`/`6` returns raw `0x1` right after the
/// self check and before the kind-`6` gate (`VA 0x004934d9..0x004934f5`).
/// Peace context is `None` on both sides, so the peace branch cannot hide a regression.
#[test]
fn viewer_doing_raw_5_or_6_returns_raw_1_before_kind6_gate() {
    let ctx = RelationContext::without_peace();
    let neutral = RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL));

    // (viewer doing, label); raw 5 = NpcDoing::Death, raw 6 = NpcDoing::Corpse.
    for (viewer_doing, label) in [(NpcDoing::Death, "raw 5"), (NpcDoing::Corpse, "raw 6")] {
        let viewer = test_entity(NpcKind::Player, viewer_doing, 0x51);
        let standing_dialoger = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x52);
        let standing_player = test_entity(NpcKind::Player, NpcDoing::Stand, 0x53);
        let dialoger_doing_5 = test_entity(NpcKind::Dialoger, NpcDoing::Death, 0x54);
        let dialoger_doing_6 = test_entity(NpcKind::Dialoger, NpcDoing::Corpse, 0x55);

        // Gate wins over the kind-6 gate (`0x40` / `0x10` before the fix).
        for target in [
            &standing_dialoger,
            &standing_player,
            &dialoger_doing_5,
            &dialoger_doing_6,
        ] {
            assert_eq!(
                evaluate_verified_prefix(Some(&viewer), Some(target), &ctx),
                neutral,
                "viewer {label} must return 0x1 against kind {:?}",
                target.kind
            );
        }

        // Self check stays first: same key -> `0x2`, not `0x1`.
        let same_viewer = viewer.clone();
        assert_eq!(
            evaluate_verified_prefix(Some(&viewer), Some(&same_viewer), &ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF)),
            "self with viewer {label} must stay 0x2"
        );

        // Missing viewer or target stays the Rust-only safe guard.
        let unknown = RelationOutcome::ConservativeUnknown {
            reason: "missing or stale viewer/target; no hostility fabricated",
        };
        assert_eq!(
            evaluate_verified_prefix(Some(&viewer), None, &ctx),
            unknown,
            "viewer {label} with no target must stay ConservativeUnknown"
        );
        let target_same_doing = match viewer_doing {
            NpcDoing::Death => &dialoger_doing_5,
            _ => &dialoger_doing_6,
        };
        assert_eq!(
            evaluate_verified_prefix(None, Some(&standing_dialoger), &ctx),
            unknown,
            "no viewer with a standing Dialoger target must stay ConservativeUnknown"
        );
        assert_eq!(
            evaluate_verified_prefix(None, Some(target_same_doing), &ctx),
            unknown,
            "no viewer with a {label} Dialoger target must stay ConservativeUnknown"
        );
    }

    // Controls: a `Stand` viewer must NOT trigger the new gate (kind-6 gate unchanged).
    let stand_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x61);
    let standing_dialoger = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x62);
    let dialoger_doing_5 = test_entity(NpcKind::Dialoger, NpcDoing::Death, 0x63);
    let dialoger_doing_6 = test_entity(NpcKind::Dialoger, NpcDoing::Corpse, 0x64);
    assert_eq!(
        evaluate_verified_prefix(Some(&stand_viewer), Some(&standing_dialoger), &ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT))
    );
    for target in [&dialoger_doing_5, &dialoger_doing_6] {
        assert_eq!(
            evaluate_verified_prefix(Some(&stand_viewer), Some(target), &ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
        );
    }
    // A `Stand` viewer vs a plain `Player` target with nonzero camps is still beyond the verified prefix.
    let standing_player = test_entity(NpcKind::Player, NpcDoing::Stand, 0x65);
    assert!(matches!(
        evaluate_verified_prefix(Some(&stand_viewer), Some(&standing_player), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}

/// TASK-11-06-27: peace bytes never override the kind-6 gate and never fabricate
/// raw `0x1` for shapes whose peace-block entry is unproven (`VA 0x00493edd`).
#[test]
fn peace_bytes_do_not_override_kind6_gate_or_fabricate_neutral() {
    let peace_variants = [
        (Some(true), Some(true)),
        (Some(true), Some(false)),
        (Some(false), Some(true)),
        (Some(true), None),
        (None, Some(true)),
    ];

    let viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x71);
    let standing_dialoger = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x72);
    let dialoger_doing_5 = test_entity(NpcKind::Dialoger, NpcDoing::Death, 0x73);
    let dialoger_doing_6 = test_entity(NpcKind::Dialoger, NpcDoing::Corpse, 0x74);
    let dialoger_viewer = test_entity(NpcKind::Dialoger, NpcDoing::Stand, 0x75);
    let other_player = test_entity(NpcKind::Player, NpcDoing::Stand, 0x76);
    let monster = test_entity(NpcKind::Monster, NpcDoing::Stand, 0x77);
    let guard = test_entity(NpcKind::Guard, NpcDoing::Stand, 0x78);
    let kind12 = test_entity(NpcKind::Kind12, NpcDoing::Stand, 0x79);

    for (viewer_peace, target_peace) in peace_variants {
        let ctx = RelationContext {
            viewer_peace,
            target_peace,
        };
        let label = format!("peace = ({viewer_peace:?}, {target_peace:?})");

        // Kind-6 gate wins over peace (`0x40` alive, `0x10` target doing raw 5/6).
        assert_eq!(
            evaluate_verified_prefix(Some(&viewer), Some(&standing_dialoger), &ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT)),
            "{label}: standing Dialoger target"
        );
        for target in [&dialoger_doing_5, &dialoger_doing_6] {
            assert_eq!(
                evaluate_verified_prefix(Some(&viewer), Some(target), &ctx),
                RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6)),
                "{label}: Dialoger target doing raw 5/6"
            );
        }
        // Dialoger as the viewer: still the kind-6 gate.
        assert_eq!(
            evaluate_verified_prefix(Some(&dialoger_viewer), Some(&other_player), &ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT)),
            "{label}: Dialoger viewer"
        );

        // Unproven shapes stay unknown even when peace is observed.
        // `TASK-11-06-34` refines the unknown reason (missing custom-camp,
        // Task-35 continuation, Task-36 peace entry); the regression guard is
        // the Unknown outcome itself, not the exact diagnostic string.
        for target in [&other_player, &monster, &guard, &kind12] {
            assert!(
                matches!(
                    evaluate_verified_prefix(Some(&viewer), Some(target), &ctx),
                    RelationOutcome::ConservativeUnknown { .. }
                ),
                "{label}: peace must not fabricate a raw for kind {:?}",
                target.kind
            );
        }

        // Self check still precedes everything.
        let same_viewer = viewer.clone();
        assert_eq!(
            evaluate_verified_prefix(Some(&viewer), Some(&same_viewer), &ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF)),
            "{label}: self"
        );
    }
}

/// TASK-11-06-32: non-kind-6 defeated targets cross the evaluator -> raw word
/// -> display-adapter seam under the generalized `TargetDoing5Or6` name.
///
/// Covers the two non-kind-6 gates that return raw `0x10` when the target raw
/// `m_Doing` is `5` (`NpcDoing::Death`) or `6` (`NpcDoing::Corpse`):
/// non-player viewer vs `Pet` at `VA 0x00493ebd` (via `VA 0x00493ea1`), and
/// `Player`-vs-`Player` camp-zero at `VA 0x00493f51` (via `VA 0x00493f35`) plus
/// the viewer-camp-zero path via `VA 0x00493ea1`. The either-kind-`6` site at
/// `VA 0x00493fe7` shares the same word but neither participant here is kind 6.
#[test]
fn non_kind6_defeated_targets_use_target_doing_display() {
    let ctx = RelationContext::without_peace();
    assert_eq!(
        RELATION_RAW_TARGET_DOING_5_6, 0x10,
        "generalized raw word must stay 0x10"
    );

    let monster_viewer = test_entity(NpcKind::Monster, NpcDoing::Stand, 0xA1);
    let mut viewer_camp0 = test_entity(NpcKind::Player, NpcDoing::Stand, 0xA2);
    viewer_camp0.camp = 0;
    let mut viewer_camp1 = test_entity(NpcKind::Player, NpcDoing::Stand, 0xA3);
    viewer_camp1.camp = 1;

    // (target doing, label) for raw 5/6: Death/Corpse per Task 11-06-29.
    for (target_doing, label) in [(NpcDoing::Death, "raw 5"), (NpcDoing::Corpse, "raw 6")] {
        let defeated_pet = test_entity(NpcKind::Pet, target_doing, 0xA4);
        let mut defeated_camp2 = test_entity(NpcKind::Player, target_doing, 0xA5);
        defeated_camp2.camp = 2;
        let mut defeated_camp0 = test_entity(NpcKind::Player, target_doing, 0xA6);
        defeated_camp0.camp = 0;

        // Monster -> Pet (`VA 0x00493ebd` via `0x00493ea1`).
        // Player camp 0 -> Player camp 2 (viewer-camp-zero via `0x00493ea1`).
        // Player camp 1 -> Player camp 0 (`VA 0x00493f51` via `0x00493f35`).
        let cases: [(&WorldEntity, &WorldEntity, &str); 3] = [
            (&monster_viewer, &defeated_pet, "Monster -> Pet"),
            (
                &viewer_camp0,
                &defeated_camp2,
                "Player camp 0 -> Player camp 2",
            ),
            (
                &viewer_camp1,
                &defeated_camp0,
                "Player camp 1 -> Player camp 0",
            ),
        ];
        for (viewer, target, case) in cases {
            assert_ne!(
                viewer.kind.to_raw(),
                6,
                "{case} {label}: viewer must not be kind 6"
            );
            assert_ne!(
                target.kind.to_raw(),
                6,
                "{case} {label}: target must not be kind 6"
            );
            assert_ne!(viewer.key, target.key, "{case} {label}: distinct keys");
            let outcome = evaluate_verified_prefix(Some(viewer), Some(target), &ctx);
            assert_eq!(
                outcome,
                RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6)),
                "{case} target {label} must return the generalized raw word"
            );
            assert_eq!(
                outcome.raw_value(),
                Some(0x10),
                "{case} target {label} must return literal raw 0x10"
            );
            let raw = outcome
                .raw_value()
                .unwrap_or_else(|| panic!("{case} defeated target {label} must carry a raw word"));
            assert_eq!(
                display_category_for_raw(raw),
                RelationDisplay::TargetDoing5Or6,
                "{case} target {label} raw 0x10 must map to TargetDoing5Or6"
            );
        }
    }

    // Standing-target controls: these shapes must NOT route into the renamed
    // category, proving the test is not a tautology over every result.
    let standing_pet = test_entity(NpcKind::Pet, NpcDoing::Stand, 0xA7);
    let neutral = evaluate_verified_prefix(Some(&monster_viewer), Some(&standing_pet), &ctx);
    assert_eq!(
        neutral.raw_value(),
        Some(0x1),
        "Monster -> standing Pet must return literal raw 0x1"
    );
    let neutral_raw = neutral
        .raw_value()
        .expect("standing Pet control must carry a raw word");
    assert_eq!(
        display_category_for_raw(neutral_raw),
        RelationDisplay::ObservedNeutral,
        "Monster -> standing Pet raw 0x1 must map to ObservedNeutral"
    );

    let mut standing_camp0 = test_entity(NpcKind::Player, NpcDoing::Stand, 0xA8);
    standing_camp0.camp = 0;
    let camp_zero = evaluate_verified_prefix(Some(&viewer_camp1), Some(&standing_camp0), &ctx);
    assert_eq!(
        camp_zero.raw_value(),
        Some(0x4),
        "Player camp 1 -> standing Player camp 0 must return literal raw 0x4"
    );
    let camp_zero_raw = camp_zero
        .raw_value()
        .expect("standing camp-zero control must carry a raw word");
    assert_eq!(
        display_category_for_raw(camp_zero_raw),
        RelationDisplay::PlayerTargetCampZero,
        "Player camp 1 -> standing Player camp 0 raw 0x4 must map to PlayerTargetCampZero"
    );
}

fn npc_normal_packet(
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
fn npc_normal_packet_with_custom(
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

fn state_raw_with_owner(owner_id: u32, tail: [u8; 4]) -> [u8; 8] {
    let mut state_raw = [0u8; 8];
    state_raw[..4].copy_from_slice(&owner_id.to_le_bytes());
    state_raw[4..].copy_from_slice(&tail);
    state_raw
}

fn decode_0x40_packet(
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

/// TASK-11-06-33: world/protocol-to-relation seam test covering valid master,
/// missing master, removed/reused identity, both resolution sides, repeated
/// post-substitution gates, and the preserved non-player-to-Pet early gate.
#[test]
fn relation_master_resolution_preserves_identity_and_precedence() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, WorldState, WorldSyncHandler};

    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );

    // 1. Spawn kind 13 pet BEFORE its master (missing master -> ConservativeUnknown).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        2,
    );
    let pet13_key = world.get_by_dw_id(2002).expect("kind 13 spawned");
    let other_player_key = world.get_by_dw_id(1002).expect("other player spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(pet13_key), Some(other_player_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "kind 13 with missing master must stay ConservativeUnknown"
    );

    // 2. Spawn owner Player with linked_npc_ids[0] = 2002 (back-patches kind 13 master.key).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        3,
    );
    let owner_key = world.get_by_dw_id(1001).expect("owner spawned");
    assert_eq!(
        world.evaluate_relation(Some(pet13_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "kind 13 viewing its own Player master must return 0x80000"
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(pet13_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2000)),
        "Player viewing kind 13 target must return 0x2000"
    );

    // 3. kind 13 with 0x4000_0000 flag routes Player/owner/monster to ConservativeUnknown.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2004, 13, 1, 0, 1, [0; 5], 1001),
        4,
    );
    let flagged13_key = world.get_by_dw_id(2004).expect("flagged kind 13 spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(flagged13_key), Some(owner_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "flagged kind 13 viewing owner must route to ConservativeUnknown"
    );

    // 4. Spawn kind 7 Pet owned by 1001 via 0x24.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        5,
    );
    let pet7_key = world.get_by_dw_id(2001).expect("kind 7 spawned");
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x20000)),
        "Player owner vs Pet target must return 0x20000"
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Non-owner Player vs Pet target must return 0x1"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "Pet viewer vs Player owner must return 0x80000"
    );

    // 5. Preserved non-player-to-Pet early gate (`kind 0` -> `Pet`) and `kind 0` -> `kind 13`.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3001, 0, 1, 0, 0, [0; 5], 0),
        6,
    );
    let monster_key = world.get_by_dw_id(3001).expect("monster spawned");
    assert_eq!(
        world.evaluate_relation(Some(monster_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Non-player Monster -> Pet must preserve early 0x1 gate"
    );
    assert_eq!(
        world.evaluate_relation(Some(monster_key), Some(pet13_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "Non-player Monster -> kind 13 must return 0x8"
    );

    // 6. Post-substitution gates: camp-zero Player, Dialoger (kind 6), self, and doing 5.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1003, 5, 0, 0, 0, [0; 5], 0),
        7,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        8,
    );
    let camp0_player_key = world.get_by_dw_id(1003).expect("camp 0 player spawned");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger spawned");
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "Pet -> camp 0 Player substitutes Pet to owner (camp 1) and returns 0x4"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40)),
        "Pet -> Dialoger reaches post-substitution kind-6 gate and returns 0x40"
    );

    // Kind-4 viewer and target substitution driven by 0x40 (`+0x11` linked ID).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (4 << 16) | 1,
            (100 * 32, 100 * 32),
            100,
            5,
            state_raw_with_owner(1001, [0; 4]),
        ),
        9,
    );
    let linked4_key = world.get_by_dw_id(3002).expect("linked kind 4 spawned");
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "kind-4 viewer viewing its Player owner must return 0x80000"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2)),
        "Pet and kind 4 sharing owner must hit post-substitution self (0x2)"
    );

    // Post-substitution viewer doing 5 (`Death`) -> `0x1`.
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Pet with Death-state master must hit post-substitution doing 5/6 gate (0x1)"
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    // 7. Removed & reused dw_id must stay ConservativeUnknown (never resolve to replacement).
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        10,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        11,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement spawned");
    assert_ne!(
        replacement_key, owner_key,
        "SlotMap key generation must differ"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(pet7_key), Some(replacement_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Pet viewing reused dw_id after master removal must stay ConservativeUnknown"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(replacement_key), Some(pet7_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Replacement Player viewing stale Pet must stay ConservativeUnknown"
    );
}

#[test]
fn relation_late_binding_rejects_reused_owner_generation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, WorldState, WorldSyncHandler};

    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2003, 13, 1, 0, 0, [0; 5], 1002),
        2,
    );
    let pet13_listed_key = world.get_by_dw_id(2002).expect("kind 13 (2002) spawned");
    let pet13_unlisted_key = world.get_by_dw_id(2003).expect("kind 13 (2003) spawned");

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [2003, 0, 0, 0, 0], 0),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        5,
    );
    let owner1_key = world.get_by_dw_id(1001).expect("owner 1001 spawned");
    let owner2_key = world.get_by_dw_id(1002).expect("owner 1002 spawned");
    let pet7_key = world.get_by_dw_id(2001).expect("kind 7 spawned");

    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(owner1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_unlisted_key), Some(owner2_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        6,
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(owner1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        7,
    );
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1002 }),
        8,
    );

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 2001, 0, 0, 0], 0),
        9,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        10,
    );
    let replacement1_key = world.get_by_dw_id(1001).expect("replacement 1001 spawned");
    let replacement2_key = world.get_by_dw_id(1002).expect("replacement 1002 spawned");
    assert_ne!(replacement1_key, owner1_key);
    assert_ne!(replacement2_key, owner2_key);

    assert!(matches!(
        world.evaluate_relation(Some(pet13_listed_key), Some(replacement1_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(pet13_unlisted_key), Some(replacement2_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(pet7_key), Some(replacement1_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(replacement1_key), Some(pet7_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        11,
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(replacement1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
}

#[test]
fn kind4_packet_identity_reaches_relation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplate, NpcTemplateTable, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    // 1. Empty-template (provisional) 0x40 path.
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        4,
    );

    let owner_key = world.get_by_dw_id(1001).expect("owner 1001 spawned");
    let other_player_key = world.get_by_dw_id(1002).expect("player 1002 spawned");
    let pet7_key = world.get_by_dw_id(2001).expect("pet 2001 spawned");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger 4001 spawned");

    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 5,
            (128, 192),
            77,
            4,
            state_raw_with_owner(1001, [0xAA, 0xBB, 0xCC, 0xDD]),
        ),
        5,
    );
    let linked4_key = world.get_by_dw_id(3002).expect("provisional 0x40 spawned");
    let linked4 = world.get(linked4_key).expect("linked4 entity");
    assert_eq!(linked4.kind, NpcKind::Monster);
    assert_eq!(
        linked4.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(linked4.life_percent, 77);
    assert_eq!(linked4.duration_ticks, 72);
    assert_eq!(linked4.mps_pos(), WorldMpsCoord::new_2d(128, 192));

    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2))
    );

    // 2. Repeated post-substitution gates (not masked by original entities' early gates).
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3003,
            (99 << 16) | 1,
            (160, 192),
            100,
            3,
            state_raw_with_owner(4001, [0; 4]),
        ),
        6,
    );
    let linked_dialoger_key = world
        .get_by_dw_id(3003)
        .expect("dialoger-linked 0x40 spawned");
    assert_eq!(
        world.evaluate_relation(Some(linked_dialoger_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(linked_dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    world.get_mut(dialoger_key).expect("dialoger mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(linked_dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10))
    );

    // 3. Zero and missing owners stay ConservativeUnknown (without late binding).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(3004, (99 << 16) | 1, (192, 192), 100, 2, [0; 8]),
        7,
    );
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3005,
            (99 << 16) | 1,
            (224, 192),
            100,
            2,
            state_raw_with_owner(9999, [0; 4]),
        ),
        8,
    );
    let zero_owner_key = world.get_by_dw_id(3004).expect("zero-owner 0x40 spawned");
    let missing_owner_key = world
        .get_by_dw_id(3005)
        .expect("missing-owner 0x40 spawned");
    assert_eq!(
        world.get(zero_owner_key).expect("zero owner").linked,
        LinkedEntityRef {
            dw_id: 0,
            key: None
        }
    );
    assert_eq!(
        world.get(missing_owner_key).expect("missing owner").linked,
        LinkedEntityRef {
            dw_id: 9999,
            key: None,
        }
    );
    assert!(matches!(
        world.evaluate_relation(Some(zero_owner_key), Some(other_player_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_key), Some(other_player_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
        9,
    );
    let late_owner_key = world.get_by_dw_id(9999).expect("late owner spawned");
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_key), Some(late_owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 4. Duplicate known-ID 0x40 updates life/duration only and preserves link/position.
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 5,
            (999, 999),
            50,
            1,
            state_raw_with_owner(1002, [0; 4]),
        ),
        10,
    );
    let linked4_after_dup = world.get(linked4_key).expect("linked4 after duplicate");
    assert_eq!(
        linked4_after_dup.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(linked4_after_dup.mps_pos(), WorldMpsCoord::new_2d(128, 192));
    assert_eq!(linked4_after_dup.life_percent, 50);
    assert_eq!(linked4_after_dup.duration_ticks, 18);
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    // 5. Removed and reused owner dw_id stays ConservativeUnknown.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        11,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        12,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001 spawned");
    assert_ne!(replacement_key, owner_key);
    assert!(matches!(
        world.evaluate_relation(Some(linked4_key), Some(replacement_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 6. Real-template 0x40 path forces kind 4 while keeping template resources.
    let mut templates = NpcTemplateTable::empty();
    templates.insert(NpcTemplate {
        template_id: 7,
        name: "SummonTrap".to_string(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 200,
        walk_speed: 5,
        npc_res_type: "trap_res".to_string(),
        replace_res: String::new(),
    });
    let mut tmpl_world = WorldState::new(templates);
    let mut tmpl_sync = WorldSyncHandler::new();
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        2,
    );
    let tmpl_owner_key = tmpl_world.get_by_dw_id(1001).expect("tmpl owner spawned");
    let tmpl_pet7_key = tmpl_world.get_by_dw_id(2001).expect("tmpl pet7 spawned");

    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &decode_0x40_packet(
            3002,
            (7 << 16) | 3,
            (160, 224),
            90,
            2,
            state_raw_with_owner(1001, [0; 4]),
        ),
        3,
    );
    let tmpl_linked4_key = tmpl_world
        .get_by_dw_id(3002)
        .expect("template 0x40 spawned");
    let tmpl_linked4 = tmpl_world.get(tmpl_linked4_key).expect("tmpl linked4");
    assert_eq!(tmpl_linked4.kind, NpcKind::Monster);
    assert_eq!(tmpl_linked4.name, "SummonTrap");
    assert_eq!(tmpl_linked4.npc_res_type, "trap_res");
    assert_eq!(tmpl_linked4.level, 3);
    assert_eq!(tmpl_linked4.walk_speed, 5);
    assert_eq!(tmpl_linked4.series, FiveElementSeries::Fire);
    assert_eq!(
        tmpl_linked4.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(tmpl_owner_key),
        }
    );
    assert_eq!(
        tmpl_world.evaluate_relation(Some(tmpl_linked4_key), Some(tmpl_owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        tmpl_world.evaluate_relation(Some(tmpl_pet7_key), Some(tmpl_linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2))
    );
}

#[allow(clippy::too_many_arguments)]
fn decode_0x7e_packet(
    id: u32,
    mps: (u32, u32),
    life_percent: u8,
    dir: u8,
    related_id: u32,
    word_param: u16,
    byte_param1: u8,
    byte_param2: u8,
) -> jx2_protocol::dispatcher::ServerPacket {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::S2cNpcMedSync;
    use jx2_protocol::ProtocolDispatcher;

    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id,
            mps_x: mps.0,
            mps_y: mps.1,
            life_percent,
            dir,
            related_id,
            word_param,
            byte_param1,
            byte_param2,
        }))
        .expect("0x7e encode");
    dispatcher.decode_s2c(&bytes).expect("0x7e decode")
}

#[test]
fn kind14_skill_gate_matches_canonical_skills_txt() {
    use std::path::PathBuf;

    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{SkillDef, SkillTable, WorldState, WorldSyncHandler};

    let raw = concat!(
        "ID\tName\tMaxLevel\tMaxExpandLevel\tType\n",
        "1\tSkillOne\t1\t\t-1\n",
        "24\tSkillTwentyFour\t5\t7\t1\n",
        "100\tDefaultMax\t\t\t100\n",
        "0\tInvalidZeroId\t5\t5\t0\n",
        "65536\tInvalidTooLarge\t5\t5\t0\n",
        "101\tInvalidEmptyType\t5\t5\t\n",
        "102\tInvalidType51\t5\t5\t51\n",
        "103\tInvalidType151\t5\t5\t151\n",
    );
    let table = SkillTable::parse(raw.as_bytes());
    assert_eq!(table.len(), 3);
    assert_eq!(
        table.get(1).copied(),
        Some(SkillDef {
            id: 1,
            skill_type: -1,
            max_level: 1,
            max_expand_level: 1,
        })
    );
    assert_eq!(
        table.get(24).copied(),
        Some(SkillDef {
            id: 24,
            skill_type: 1,
            max_level: 5,
            max_expand_level: 7,
        })
    );
    assert_eq!(
        table.get(100).copied(),
        Some(SkillDef {
            id: 100,
            skill_type: 100,
            max_level: 20,
            max_expand_level: 20,
        })
    );
    assert!(table.is_valid_skill_level(1, 1));
    assert!(!table.is_valid_skill_level(1, 0));
    assert!(!table.is_valid_skill_level(1, 2));
    assert!(table.is_valid_skill_level(24, 7));
    assert!(!table.is_valid_skill_level(24, 8));
    assert!(table.is_valid_skill_level(100, 20));
    assert!(!table.is_valid_skill_level(100, 21));
    assert!(!table.is_valid_skill_level(0, 1));
    assert!(!table.is_valid_skill_level(101, 1));

    // TASK-11-06-42: the real `skills.txt` fixture is required, never skipped.
    // An invalid `JX2_CLIENT_DIR` override must not silently fall back to the
    // default allowed 2021 client directory.
    let client_dir = match std::env::var("JX2_CLIENT_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"),
    };
    assert!(
        client_dir.is_dir(),
        "TASK-11-06-42 requires real 2021 client assets; missing client directory: {} \
         (set JX2_CLIENT_DIR to the 2021 offline client root)",
        client_dir.display()
    );
    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    // TASK-11-06-43: both settings archives are required; fail clearly with path/error.
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let p = client_dir.join("data").join(pak_name);
        let archive = PakArchive::open(&p).unwrap_or_else(|err| {
            panic!(
                "TASK-11-06-43 requires real 2021 client archive {}: {err} \
                 (set JX2_CLIENT_DIR to the 2021 offline client root)",
                p.display()
            )
        });
        vfs.add_package(archive);
    }
    let mut world = WorldState::from_vfs(&vfs).unwrap_or_else(|err| {
        panic!(
            "TASK-11-06-43 WorldState::from_vfs with skills.txt from client root {}: {err}",
            client_dir.display()
        )
    });
    assert!(world.skills.len() > 1000, "loaded real skills.txt");
    assert!(world.skills.is_valid_skill_level(1, 1));
    assert!(!world.skills.is_valid_skill_level(1, 2));

    // Accepted skill 1/level 1 creates kind 14 through the production
    // `ProtocolDispatcher` -> `WorldSyncHandler::handle_packet` path.
    let mut sync = WorldSyncHandler::new();
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7001, (64, 64), 80, 1, 0, 1, 1, 0),
        0,
    );
    let spawned = world
        .get_by_dw_id(7001)
        .expect("real skill 1 lvl 1 accepted");
    let (accepted_pos, accepted_life, accepted_dir) = {
        let accepted = world.get(spawned).expect("spawned");
        assert_eq!(accepted.kind, NpcKind::Kind14);
        (accepted.mps_pos(), accepted.life_percent, accepted.dir)
    };

    // Rejected skill 1/level 2 creates nothing for a fresh target ID.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7002, (64, 64), 80, 1, 0, 1, 2, 0),
        1,
    );
    assert!(
        world.get_by_dw_id(7002).is_none(),
        "real skill 1 lvl 2 must be rejected without spawning"
    );

    // A rejected update against the accepted target preserves its state.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7001, (320, 416), 10, 5, 0, 1, 2, 0),
        2,
    );
    let preserved = world
        .get(spawned)
        .expect("accepted target after rejected update");
    assert_eq!(preserved.kind, NpcKind::Kind14);
    assert_eq!(
        preserved.mps_pos(),
        accepted_pos,
        "rejected 0x7e must preserve position"
    );
    assert_eq!(
        preserved.life_percent, accepted_life,
        "rejected 0x7e must preserve life"
    );
    assert_eq!(
        preserved.dir, accepted_dir,
        "rejected 0x7e must preserve direction"
    );
}

#[test]
fn kind14_packet_identity_reaches_relation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplateTable, SkillDef, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        max_level: 1,
        max_expand_level: 1,
    });
    world.skills.insert(SkillDef {
        id: 24,
        skill_type: 1,
        max_level: 5,
        max_expand_level: 5,
    });
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 0, 0, 0, [0; 5], 0),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3001, 0, 1, 0, 0, [0; 5], 0),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3003, 3, 1, 0, 0, [0; 5], 0),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        5,
    );
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 1,
            (96, 128),
            100,
            2,
            state_raw_with_owner(1001, [0; 4]),
        ),
        6,
    );

    let owner_key = world.get_by_dw_id(1001).expect("owner 1001");
    let camp0_player_key = world.get_by_dw_id(1002).expect("camp 0 player 1002");
    let monster0_key = world.get_by_dw_id(3001).expect("monster0 3001");
    let monster3_key = world.get_by_dw_id(3003).expect("monster3 3003");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger 4001");
    let linked4_key = world.get_by_dw_id(3002).expect("kind4 3002");

    // 1. Rejected skill prerequisites cannot spawn or fabricate owner relation.
    let stats_before = sync.stats;
    for bad in [
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 0, 1, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 1, 0, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 1, 2, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 9999, 1, 0),
    ] {
        sync.handle_packet(&mut world, &bad, 7);
        assert!(world.get_by_dw_id(5000).is_none());
    }
    assert_eq!(sync.stats.spawned, stats_before.spawned);
    assert_eq!(sync.stats.updated, stats_before.updated);

    // 2. Accepted 0x7e creates kind 14 with authoritative owner link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5001, (160, 224), 75, 11, 1001, 1, 1, 0),
        8,
    );
    let k14_key = world.get_by_dw_id(5001).expect("kind14 5001 spawned");
    let k14 = world.get(k14_key).expect("kind14 entity");
    assert_eq!(k14.kind, NpcKind::Kind14);
    assert_eq!(k14.life_percent, 75);
    assert_eq!(k14.dir, 11);
    assert_eq!(k14.mps_pos(), WorldMpsCoord::new_2d(160, 224));
    assert_eq!(
        k14.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4))
    );

    // 3. Zero/missing owner & rejected update on existing kind-14 stay conservative;
    //    accepted known-entity update reaches the authoritative link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (192, 224), 90, 5, 0, 24, 1, 0),
        9,
    );
    let k14_update_key = world.get_by_dw_id(5002).expect("kind14 5002 spawned");
    assert!(matches!(
        world.evaluate_relation(Some(k14_update_key), Some(owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // Rejected gate on known 5002 must leave position and linked untouched.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (320, 320), 10, 1, 1001, 1, 0, 0),
        10,
    );
    let k14_update = world.get(k14_update_key).expect("k14_update");
    assert_eq!(k14_update.mps_pos(), WorldMpsCoord::new_2d(192, 224));
    assert_eq!(
        k14_update.linked,
        LinkedEntityRef {
            dw_id: 0,
            key: None
        }
    );

    // Accepted known-entity update reaches the same authoritative owner link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (224, 256), 65, 9, 1001, 24, 5, 0),
        11,
    );
    let k14_update = world.get(k14_update_key).expect("k14_update post");
    assert_eq!(k14_update.kind, NpcKind::Kind14);
    assert_eq!(k14_update.life_percent, 65);
    assert_eq!(k14_update.dir, 9);
    assert_eq!(k14_update.mps_pos(), WorldMpsCoord::new_2d(224, 256));
    assert_eq!(
        k14_update.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_update_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    // Missing owner stays conservative and does NOT late-bind when 9999 spawns later.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5003, (256, 256), 100, 0, 9999, 1, 1, 0),
        12,
    );
    let missing_owner_k14 = world.get_by_dw_id(5003).expect("5003 spawned");
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_k14), Some(owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
        13,
    );
    let late_owner_key = world.get_by_dw_id(9999).expect("9999 spawned");
    assert_eq!(
        world.get(missing_owner_k14).expect("5003").linked,
        LinkedEntityRef {
            dw_id: 9999,
            key: None
        }
    );
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_k14), Some(late_owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 4. Target kind-14 exits independently of viewer substitution; earlier gates keep priority.
    assert_eq!(
        world.evaluate_relation(Some(monster0_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(monster3_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    assert_eq!(
        world.evaluate_relation(Some(camp0_player_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    // Viewer substitution (kind 4 -> Player 1001) still reaches target kind 14 exit 0x40000.
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    // Earlier doing 5/6 and kind-6 gates retain priority.
    assert_eq!(
        world.evaluate_relation(Some(dialoger_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    world.get_mut(k14_key).expect("k14 mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    world.get_mut(k14_key).expect("k14 mut").doing = NpcDoing::Stand;

    // 5. Post-substitution owner doing 5/6 reaches post-substitution gate (0x1).
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Corpse;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    // 6. Removed & reused owner dw_id stays conservative across generation change.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        14,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        15,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
    assert_ne!(replacement_key, owner_key);
    assert!(matches!(
        world.evaluate_relation(Some(k14_key), Some(replacement_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}

/// TASK-11-06-41: accepted `0x7e` refreshes known kind-7/13 `master`.
///
/// Canonical branch `VA 0x004e5722..0x004e5726` preserves known kind and enters
/// the shared identity writes (`VA 0x004e58fb..0x004e5955`); kind-7/13 viewers
/// and kind-7 targets consume `master` (`VA 0x00493604..0x0049381c`). Every
/// entity below is created through packet handlers; no reference field is
/// assigned manually. The minimal skill table is freshly parsed per setup;
/// real-asset enforcement stays with Task 42.
#[test]
fn known_kind7_kind13_med_sync_refreshes_master() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplateTable, SkillTable, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    fn setup_base(
        kind_raw: u8,
    ) -> (
        WorldState,
        WorldSyncHandler,
        RelationContext,
        EntityKey,
        EntityKey,
        EntityKey,
    ) {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let table = SkillTable::parse(b"ID\tType\tMaxLevel\n1\t-1\t1\n");
        assert!(table.is_valid_skill_level(1, 1));
        assert!(!table.is_valid_skill_level(1, 0));
        assert!(!table.is_valid_skill_level(1, 2));
        world.skills = table;
        let mut sync = WorldSyncHandler::new();
        let ctx = RelationContext::without_peace();

        sync.handle_packet(
            &mut world,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: 0,
                weather: 0,
                reserved: [0; 4],
            }),
            0,
        );
        // Old owner 1001 (camp 0), new owner 1002 (camp 1); both live before update.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 0, 0, 0, [0; 5], 0),
            1,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
            2,
        );
        // Kind-7 carries distinct master/linked identities on `0x24`; kind-13 only
        // carries master. Both start owned by 1001 with an empty linked slot.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(2001, kind_raw, 1, 0, 0, [0; 5], 1001),
            3,
        );

        let old_key = world.get_by_dw_id(1001).expect("old owner 1001");
        let new_key = world.get_by_dw_id(1002).expect("new owner 1002");
        let ent_key = world.get_by_dw_id(2001).expect("entity 2001");
        let expected_kind = if kind_raw == 7 {
            NpcKind::Pet
        } else {
            NpcKind::Kind13
        };
        assert_eq!(world.get(ent_key).expect("entity").kind, expected_kind);
        assert_eq!(
            world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000)),
            "kind {kind_raw} initial viewer -> old owner must be raw 0x80000"
        );
        (world, sync, ctx, old_key, new_key, ent_key)
    }

    for kind_raw in [7u8, 13u8] {
        // Row 1: accepted re-owner refreshes kind, identity, position, life, dir.
        {
            let (mut world, mut sync, ctx, old_key, new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 1002, 1, 1, 0),
                4,
            );
            let expected_kind = if kind_raw == 7 {
                NpcKind::Pet
            } else {
                NpcKind::Kind13
            };
            let ent = world.get(ent_key).expect("entity after accepted 0x7e");
            assert_eq!(ent.kind, expected_kind);
            assert_eq!(ent.life_percent, 75);
            assert_eq!(ent.dir, 11);
            assert_eq!(ent.mps_pos(), WorldMpsCoord::new_2d(160, 224));
            assert_eq!(
                ent.linked,
                LinkedEntityRef {
                    dw_id: 1002,
                    key: Some(new_key),
                }
            );
            assert_eq!(
                ent.master,
                LinkedEntityRef {
                    dw_id: 1002,
                    key: Some(new_key),
                },
                "kind {kind_raw} accepted 0x7e must refresh master alongside linked"
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(new_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000))
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x4)),
                "kind {kind_raw} viewer substitutes to camp-1 owner vs camp-0 target"
            );
            if kind_raw == 7 {
                assert_eq!(
                    world.evaluate_relation(Some(new_key), Some(ent_key), &ctx),
                    RelationOutcome::Raw(RelationRaw(0x20000)),
                    "new Player -> re-owned Pet target must be raw 0x20000"
                );
                assert_eq!(
                    world.evaluate_relation(Some(old_key), Some(ent_key), &ctx),
                    RelationOutcome::Raw(RelationRaw(0x1)),
                    "old Player -> re-owned Pet target must be raw 0x1"
                );
            }
        }

        // Row 2: rejected skill levels change nothing.
        for rejected_level in [0u8, 2u8] {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            let before = world.get(ent_key).expect("entity").clone();
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (320, 320), 10, 1, 1002, 1, rejected_level, 0),
                4,
            );
            let after = world.get(ent_key).expect("entity after rejected 0x7e");
            assert_eq!(after.kind, before.kind);
            assert_eq!(after.mps_pos(), before.mps_pos());
            assert_eq!(after.life_percent, before.life_percent);
            assert_eq!(after.dir, before.dir);
            assert_eq!(after.master, before.master);
            assert_eq!(after.linked, before.linked);
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000)),
                "kind {kind_raw} rejected level {rejected_level} must keep old owner"
            );
        }

        // Row 3: accepted zero related ID clears ownership.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 0, 1, 1, 0),
                4,
            );
            let ent = world.get(ent_key).expect("entity after zero 0x7e");
            assert_eq!(
                ent.master,
                LinkedEntityRef {
                    dw_id: 0,
                    key: None
                }
            );
            assert_eq!(
                ent.linked,
                LinkedEntityRef {
                    dw_id: 0,
                    key: None
                }
            );
            assert!(
                matches!(
                    world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                    RelationOutcome::ConservativeUnknown { .. }
                ),
                "kind {kind_raw} zero owner must clear the old direct relation"
            );
        }

        // Row 4: missing owner stays conservative; late arrival does not bind.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 9999, 1, 1, 0),
                4,
            );
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                }
            );
            assert_eq!(
                world.get(ent_key).expect("entity").linked,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                }
            );
            // 9999 arrives as a Player that does NOT list 2001: no back-patch.
            sync.handle_packet(
                &mut world,
                &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
                5,
            );
            let late_key = world.get_by_dw_id(9999).expect("late owner 9999");
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                },
                "kind {kind_raw} owner arrival alone must not bind master"
            );
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(late_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
        }

        // Rows 5-6: removed/reused owner stays stale until an accepted refresh.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
                4,
            );
            sync.handle_packet(
                &mut world,
                &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
                5,
            );
            let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
            assert_ne!(replacement_key, old_key);
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            // Rejected dependent packet must not capture the replacement.
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (320, 320), 10, 1, 1001, 1, 0, 0),
                6,
            );
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            assert_eq!(
                world.get(ent_key).expect("entity").master.key,
                Some(old_key),
                "kind {kind_raw} rejected refresh must preserve the stale generation"
            );
            // Accepted dependent refresh captures the replacement generation.
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 1001, 1, 1, 0),
                7,
            );
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 1001,
                    key: Some(replacement_key),
                }
            );
            assert_eq!(
                world.get(ent_key).expect("entity").linked,
                LinkedEntityRef {
                    dw_id: 1001,
                    key: Some(replacement_key),
                }
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000))
            );
        }
    }
}

/// TASK-11-06-40: the `0x24` owner-list back-patch is Player-only.
///
/// Canonical gate `VA 0x004e3841..0x004e3848` (kind != 5 skips
/// `VA 0x004e3a35..0x004e3aa9`). Every identity below is created through
/// `0x24` packet handlers; no reference field is assigned manually.
#[test]
fn relation_owner_backpatch_requires_player_kind() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{LinkedEntityRef, NpcTemplateTable, WorldState, WorldSyncHandler};

    fn setup_missing_master(
        dependent_master: u32,
    ) -> (
        WorldState,
        WorldSyncHandler,
        RelationContext,
        EntityKey,
        EntityKey,
    ) {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let mut sync = WorldSyncHandler::new();
        let ctx = RelationContext::without_peace();
        sync.handle_packet(
            &mut world,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: 0,
                weather: 0,
                reserved: [0; 4],
            }),
            0,
        );
        // Kind-13 dependent with a missing master, plus an unrelated kind-13 target.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], dependent_master),
            1,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1002, 13, 1, 0, 0, [0; 5], 0),
            2,
        );
        let dep_key = world.get_by_dw_id(2002).expect("dependent 2002");
        let target_key = world.get_by_dw_id(1002).expect("target 1002");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: dependent_master,
                key: None,
            }
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "missing-master dependent -> kind-13 target must start conservative"
        );
        (world, sync, ctx, dep_key, target_key)
    }

    // Row 1: kind-0 owner listing the dependent must not repair it.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 0, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("kind-0 owner 1001");
        assert_eq!(
            world.get(owner_key).expect("owner").kind,
            NpcKind::from_raw(0)
        );
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "kind-0 owner list must not back-patch the dependent master key"
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "kind-0 back-patch must stay conservative instead of raw 0x8"
        );
    }

    // Row 2: kinds 7, 13, and 14 listing the dependent must not repair it,
    // while each packet's own entity still spawns with its own kind.
    for kind_raw in [7u8, 13u8, 14u8] {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, kind_raw, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("owner 1001");
        assert_eq!(
            world.get(owner_key).expect("owner").kind,
            NpcKind::from_raw(i32::from(kind_raw)),
            "kind {kind_raw} owner packet must still apply its own kind"
        );
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "kind {kind_raw} owner list must not back-patch the dependent master key"
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "kind {kind_raw} back-patch must stay conservative"
        );
    }

    // Row 3: Player owner listing the dependent repairs it to raw 0x80000.
    {
        let (mut world, mut sync, ctx, dep_key, _target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: Some(owner_key),
            }
        );
        assert_eq!(
            world.evaluate_relation(Some(dep_key), Some(owner_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000)),
            "Player owner list must repair dependent -> owner to raw 0x80000"
        );
    }

    // Row 4a: a leading zero terminates the owner list, so no repair occurs.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [0, 2002, 0, 0, 0], 0),
            3,
        );
        world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "zero-terminated owner list must not repair a later entry"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }

    // Row 4b: a dependent naming another master is not repaired by this owner.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(9999);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 9999,
                key: None,
            },
            "owner 1001 must not repair a dependent owned by 9999"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }

    // Row 5: removed/reused Player owner re-listing the dependent stays stale.
    {
        let (mut world, mut sync, ctx, dep_key, _target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.evaluate_relation(Some(dep_key), Some(owner_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000))
        );
        sync.handle_packet(
            &mut world,
            &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
            4,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            5,
        );
        let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
        assert_ne!(replacement_key, owner_key);
        assert_eq!(
            world.get(dep_key).expect("dependent").master.key,
            Some(owner_key),
            "reused owner list must preserve the stale generation"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(replacement_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }
}

/// TASK-11-06-34: custom-camp and remaining kind routing through the
/// packet-to-relation seam.
///
/// Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`,
/// `19,681,280` bytes, SHA-256
/// `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
/// (private-server repack, not official VNG rules).
///
/// Verified branches (observed instructions, derived Rust equivalence):
/// - `0x24` `+0xc7` -> `[npc+0xb0]` (`VA 0x004e373a..0x004e3740`, 32-bit DWORD,
///   no nonzero guard);
/// - second `+0xb0` writer (`VA 0x004ed4e0..0x004ed54d`, packet `+0x5`, DWORD);
/// - ordered-pair lookup `0x005b5220` (`table 0x00a64e8c`): either key zero ->
///   literal `1`, found entry returns `[eax+0x8]`, absent ordered pair -> `1`;
/// - mutation `0x005b5290` via `0x004ed4a0` (packet `+0x1/+0x5/+0x9`):
///   existing + negative deletes, zero/nonnegative overwrites; absent +
///   positive inserts, zero/negative does nothing;
/// - custom result `4` -> target-doing gate (`VA 0x00493f35`: `0x10` if target
///   doing `5`/`6`, else `0x4`); result `8` -> conditional peace
///   (`VA 0x00493edd`, Task 36); other results continue to kind/social routing;
/// - target kind `12` -> kind-`6` gate only for a resolved `Player` viewer
///   (`VA 0x00493a48..0x00493a86` -> `0x00493fcb`; non-player viewers continue
///   to `Task-11-06-35`; see the `2026-11-14` addendum in
///   `docs/evidence/custom-camp-relation-routing.md`);
/// - `Player`-viewer vs kind `0..=4` -> conditional peace entry (Task 36);
/// - both-nonzero `Player` camps continue (no equality-based Ally/Enemy rule);
/// - local-controller/team/flag predicates (`VA 0x0049396d..0x00493a05`,
///   Task 35) own precedence when a local controller exists.
///
/// Fixture IDs/values below (`111/222/333/444`, `(111,222)=4`) are test inputs
/// exercising verified update/query semantics, not a recovered static dataset.
#[test]
fn custom_camp_relation_uses_authoritative_inputs() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );

    // 1. Packet set: deliberately different camp / current_camp / custom-camp.
    // Viewer camp 1 -> current 1; target camp 5 -> current 5; customs 111/222
    // differ from both camps and from each current_camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        2,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(5002).expect("target spawned");
    let viewer = world.get(viewer_key).expect("viewer entity");
    assert_eq!(viewer.camp, 1);
    assert_eq!(viewer.current_camp, 1);
    assert_eq!(viewer.custom_camp, Some(111));
    let target = world.get(target_key).expect("target entity");
    assert_eq!(target.camp, 5);
    assert_eq!(target.current_camp, 5);
    assert_eq!(target.custom_camp, Some(222));

    // Absent ordered pair (111,222) queries as 1, then continues past the
    // custom gates into Task-35 social routing: Monster vs Monster stays
    // ConservativeUnknown (no fabricated hostility from matching camps or
    // base-table value 8).
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "absent custom pair must continue to Task-35 routing, not fabricate a word"
    );

    // 2. Asymmetric insert: (111,222)=4, reverse (222,111) stays absent.
    world.update_custom_camp_entry(111, 222, 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "custom result 4 with standing target must return literal raw 0x4"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "reverse ordered pair (222,111) is a distinct absent entry, not 0x4"
    );

    // Custom result 4 observes the target doing gate: defeated target -> 0x10.
    // `state_byte 5` maps to `SendCommand` 8 -> `NpcDoing::Death` (raw doing 5)
    // via `INITIAL_DOING_TABLE[5]`; `state_byte 8` would map to no command.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 5, 0, [0; 5], 0, 222),
        3,
    );
    let target_key = world.get_by_dw_id(5002).expect("target re-spawned");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10)),
        "custom result 4 with target doing Death must return 0x10"
    );
    // Restore standing target for the remaining rows.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        4,
    );
    let target_key = world.get_by_dw_id(5002).expect("target restored");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. Change the packet-owned input: viewer custom 111 -> 333.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 333),
        5,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer changed");
    assert_eq!(
        world.get(viewer_key).expect("viewer entity").custom_camp,
        Some(333)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "changed pair (333,222) is absent and must not reuse the old 0x4"
    );

    // Second producer (`VA 0x004ed4e0` semantics): resolve by dw_id and store
    // packet DWORD +0x5 (here 444) to +0xb0, including observed zero.
    assert!(world.set_custom_camp_by_dw_id(5002, 444));
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(444)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "pair (333,444) is absent and must stay unknown"
    );
    assert!(!world.set_custom_camp_by_dw_id(9999, 444));

    // Restore (111,222)=4 context for mutation coverage, then exercise the
    // signed mutation semantics through the authoritative owner.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        6,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer restored");
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        7,
    );
    let target_key = world.get_by_dw_id(5002).expect("target restored");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    // Overwrite existing with zero (nonnegative overwrites).
    world.update_custom_camp_entry(111, 222, 0);
    assert_eq!(world.custom_camp_table().query(111, 222), 0);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "custom result 0 continues to Task-35 routing"
    );
    // Restore 4, then route 8 into conditional peace (Task 36 owns it).
    world.update_custom_camp_entry(111, 222, 4);
    world.update_custom_camp_entry(111, 222, 8);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "custom result 8 must enter Task-36 peace, not a numeric word"
    );
    // Signed negative deletes the existing entry; absent pair queries as 1.
    world.update_custom_camp_entry(111, 222, -1);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ),);
    // Absent entry + zero/negative does nothing; + positive inserts.
    world.update_custom_camp_entry(111, 222, 0);
    world.update_custom_camp_entry(111, 222, -5);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    world.update_custom_camp_entry(111, 222, 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 4. Reset: remote 0x29 removal drops the per-entity field with the entity.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 5001 }),
        8,
    );
    assert!(world.get_by_dw_id(5001).is_none());
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "removed viewer key is stale and must stay unknown"
    );
    // The recycled slot starts from the construction default Some(0); the new 0x24 then supplies Some(aux_c7).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        9,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer re-spawned");
    assert_eq!(
        world.get(viewer_key).expect("viewer entity").custom_camp,
        Some(111),
        "a new 0x24 supplies Some(aux_c7) again"
    );

    // 5. current_camp never replaces camp: Player viewer camp 1 (current 1)
    // vs Player target camp 0 (current 0), with current_camp values swapped to
    // prove the evaluator reads camp. Direct entities keep custom None so the
    // camp-zero gates decide before the custom lookup.
    let mut camp_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC001);
    camp_viewer.camp = 1;
    camp_viewer.current_camp = 0;
    camp_viewer.custom_camp = None;
    let mut camp_target = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC002);
    camp_target.camp = 0;
    camp_target.current_camp = 1;
    camp_target.custom_camp = None;
    assert_eq!(
        evaluate_verified_prefix(Some(&camp_viewer), Some(&camp_target), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "Player camp 1 vs camp 0 must return 0x4 even when current_camp is swapped"
    );

    // Missing custom input is not an absent pair: direct entities with None
    // stay unknown even though the shared table has no entry either.
    // Kind 0 (CombatNpc) avoids pet/master substitution so the custom gate
    // itself decides.
    let mut missing_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC003);
    missing_viewer.camp = 1;
    missing_viewer.custom_camp = None;
    let mut missing_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC004);
    missing_target.camp = 5;
    missing_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&missing_viewer), Some(&missing_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "None custom input must not be treated as zero or an absent pair"
    );

    // Zero sentinel: Some(0) in either side queries as literal 1, then
    // continues routing (here Task-35 continuation for kind-0 vs kind-0).
    let mut zero_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC005);
    zero_viewer.camp = 1;
    zero_viewer.custom_camp = Some(0);
    let mut zero_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC006);
    zero_target.camp = 5;
    zero_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&zero_viewer), Some(&zero_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "zero custom key queries as 1 and continues routing"
    );

    // Remaining kind routes: target kind 12 reaches the kind-6 gate only for
    // a resolved player viewer (VA 0x00493a48..0x00493a86 -> 0x00493fcb; see
    // the 2026-11-14 addendum in docs/evidence/custom-camp-relation-routing.md).
    // Viewer kind 0 avoids substitution but continues to the Task-35 tail.
    let mut kind12_target = test_entity(NpcKind::Other(12), NpcDoing::Stand, 0xC007);
    kind12_target.camp = 5;
    kind12_target.custom_camp = Some(222);
    let mut kind12_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC008);
    kind12_viewer.camp = 1;
    kind12_viewer.custom_camp = Some(111);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&kind12_viewer), Some(&kind12_target), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "non-player viewer with kind-12 target must continue to Task-35 tail, not 0x40"
    );
    kind12_target.doing = NpcDoing::Death;
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&kind12_viewer), Some(&kind12_target), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "defeated kind-12 target with non-player viewer must continue to Task-35 tail, not 0x10"
    );

    // Player viewer vs kind 0..=4 enters conditional peace (Task 36 owns it).
    // Target kind 0 avoids kind-4 linked substitution so the peace entry
    // itself decides.
    let mut peace_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC009);
    peace_viewer.camp = 1;
    peace_viewer.custom_camp = Some(111);
    let mut peace_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC00A);
    peace_target.camp = 5;
    peace_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&peace_viewer), Some(&peace_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Player vs kind-0 route enters Task-36 peace"
    );

    // Invalid/out-of-range kinds never clamp into a valid custom route.
    let mut invalid_viewer = test_entity(NpcKind::Unknown, NpcDoing::Stand, 0xC00B);
    invalid_viewer.custom_camp = Some(111);
    let mut invalid_target = test_entity(NpcKind::Other(255), NpcDoing::Stand, 0xC00C);
    invalid_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&invalid_viewer), Some(&invalid_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "invalid kinds must stay unknown"
    );

    // Task-35 precedence: with a local controller present, unmodeled team/flag
    // predicates could override, so even a proven (111,222)=4 pair stays
    // unknown instead of skipping those predicates.
    world.update_custom_camp_entry(111, 222, 4);
    let local_key = world.get_by_dw_id(5002).expect("local candidate");
    assert!(world.set_local_player(local_key));
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "local controller present must block numeric custom conclusions"
    );
}

#[test]
fn custom_camp_packets_reach_relation() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::{
        S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cNpcRemoveSync, S2cSyncWorld,
    };
    use jx2_protocol::{EncodePacket, PacketWriter};
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    fn decode_wire<P: EncodePacket>(
        dispatcher: &mut ProtocolDispatcher,
        packet: &P,
    ) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        dispatcher
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    let sync_world = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world, 0);

    // 1. Send 0x88 before either entity exists to rule out an entity-existence guard.
    let pre_insert = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 711,
            key2: 722,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &pre_insert, 1);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5003, 0, 1, 0, 0, [0; 5], 0, 711),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5004, 0, 5, 0, 0, [0; 5], 0, 722),
        3,
    );
    let pre_viewer = world.get_by_dw_id(5003).expect("pre_viewer spawned");
    let pre_target = world.get_by_dw_id(5004).expect("pre_target spawned");
    assert_eq!(
        world.evaluate_relation(Some(pre_viewer), Some(pre_target), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "0x88 sent before entity spawn must still take effect"
    );

    // Primary fixture pair: absent before 0x88, then asymmetric insert (111,222)=4.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        5,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(5002).expect("target spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "without 0x88 insert, forward relation must stay unknown"
    );

    let insert_111_222 = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &insert_111_222, 6);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "reverse pair (222,111) must remain absent/unknown"
    );

    // 2. Signed 0x88 mutations: 0 -> 4 -> 8 -> -1 -> absent 0/-5 -> restore 4.
    let overwrite_zero = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 0,
        },
    );
    sync.handle_packet(&mut world, &overwrite_zero, 7);
    assert_eq!(world.custom_camp_table().query(111, 222), 0);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(&mut world, &insert_111_222, 8);
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    let overwrite_eight = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 8,
        },
    );
    sync.handle_packet(&mut world, &overwrite_eight, 9);
    assert_eq!(world.custom_camp_table().query(111, 222), 8);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let delete_neg = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: -1,
        },
    );
    sync.handle_packet(&mut world, &delete_neg, 10);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let absent_neg = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: -5,
        },
    );
    sync.handle_packet(&mut world, &overwrite_zero, 11);
    sync.handle_packet(&mut world, &absent_neg, 12);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);

    sync.handle_packet(&mut world, &insert_111_222, 13);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. 0x89 changes target custom key 222 -> 333 -> 222 without altering camp/current_camp.
    let target_to_333 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 333,
        },
    );
    sync.handle_packet(&mut world, &target_to_333, 14);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    let target_entity = world.get(target_key).expect("target entity");
    assert_eq!(target_entity.camp, 5);
    assert_eq!(target_entity.current_camp, 5);
    assert!(matches!(
        world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let target_to_222 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 222,
        },
    );
    sync.handle_packet(&mut world, &target_to_222, 15);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 4. 0x89 stores observed zero (kind-0 target and standing kind-12 target).
    let target_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &target_to_zero, 16);
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(0)
    );
    sync.handle_packet(&mut world, &target_to_222, 17);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5005, 12, 5, 0, 0, [0; 5], 0, 222),
        18,
    );
    let kind12_key = world.get_by_dw_id(5005).expect("kind-12 target spawned");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(kind12_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let kind12_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5005,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &kind12_to_zero, 19);
    assert_eq!(
        world.get(kind12_key).expect("kind-12 entity").custom_camp,
        Some(0)
    );
    // The kind-0 viewer never reaches the player-only kind-12 gate
    // (VA 0x00493a48..0x00493a86; evidence addendum 2026-11-14): the
    // zero-key lookup continues to the Task-35 tail.
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(kind12_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "standing kind-12 target with custom 0 and non-player viewer must continue to Task-35 tail, not 0x40"
    );

    // 5. Unknown ID and removed/stale ID leave entities and table untouched.
    let count_before = world.entity_count();
    let unknown_id_sync = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 9999,
            custom_camp: 444,
        },
    );
    sync.handle_packet(&mut world, &unknown_id_sync, 20);
    assert_eq!(world.entity_count(), count_before);
    assert!(world.get_by_dw_id(9999).is_none());
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    let remove_kind12 = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 5005 });
    sync.handle_packet(&mut world, &remove_kind12, 21);
    assert!(world.get_by_dw_id(5005).is_none());
    let stale_id_sync = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5005,
            custom_camp: 777,
        },
    );
    sync.handle_packet(&mut world, &stale_id_sync, 22);
    assert!(world.get_by_dw_id(5005).is_none());
    assert!(world.get(kind12_key).is_none());
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 6. Local player ID: 0x89 writes value including zero without local-player exclusion;
    // Task-35 local-controller precedence still gates evaluate_relation.
    assert!(world.set_local_player(viewer_key));
    let local_to_555 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 555,
        },
    );
    sync.handle_packet(&mut world, &local_to_555, 23);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(555)
    );
    let local_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &local_to_zero, 24);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(0)
    );
    let local_to_111 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &local_to_111, 25);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(111)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "local controller present must keep Task-35 ConservativeUnknown precedence"
    );
}

#[test]
fn custom_camp_lifecycle_follows_binary() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::{
        S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cNpcMedSync, S2cNpcRemoveSync,
        S2cNpcSyncWithoutPos, S2cSyncWorld,
    };
    use jx2_protocol::{EncodePacket, PacketWriter};
    use jx2_world::{
        NpcTemplateTable, RelationRaw, SkillDef, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    fn decode_wire<P: EncodePacket>(
        dispatcher: &mut ProtocolDispatcher,
        packet: &P,
    ) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        dispatcher
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        max_level: 1,
        max_expand_level: 1,
    });
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    let sync_world_1 = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world_1, 0);

    // 1. NPC construction/reset proves zero at VA 0x0048eec5 for both fresh paths.
    let fresh_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6101,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: [0; 8],
        },
    );
    sync.handle_packet(&mut world, &fresh_0x40, 1);
    let key_0x40 = world.get_by_dw_id(6101).expect("0x40 entity spawned");
    assert_eq!(
        world.get(key_0x40).expect("0x40 entity").custom_camp,
        Some(0)
    );

    let fresh_0x7e = decode_wire(
        &mut dispatcher,
        &S2cNpcMedSync {
            id: 6102,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 55,
            dir: 12,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        },
    );
    sync.handle_packet(&mut world, &fresh_0x7e, 2);
    let key_0x7e = world.get_by_dw_id(6102).expect("0x7e entity spawned");
    assert_eq!(
        world.get(key_0x7e).expect("0x7e entity").custom_camp,
        Some(0)
    );

    // 2. Pair (111,222)=4 via 0x88; hydrate viewer (kind 0) and target (standing kind 12).
    let pair_111_222 = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &pair_111_222, 3);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6001, 0, 1, 0, 0, [0; 5], 0, 111),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 0),
        5,
    );
    let viewer_key = world.get_by_dw_id(6001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(6002).expect("target spawned");

    // Kind-4 target owner resolution precedes custom input (VA 0x00493822..0x00493883).
    // This assertion verifies the owner gate; custom-input coverage needs a separate controlled route.
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(key_0x40), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason
                    == "beyond verified prefix; camp/master/party/battlefield need downstream scope"
        ),
        "fresh 0x40 without owner must stay unknown at the owner gate, not the custom-input gate"
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(key_0x7e), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "fresh kind-14 target takes its established kind exit for a kind-0 viewer"
    );

    let set_target_222 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 6002,
            custom_camp: 222,
        },
    );
    sync.handle_packet(&mut world, &set_target_222, 6);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // Packet-backed owner gate control: a Player owner with known custom 222
    // lets a fresh kind-4 (own field zero) resolve to raw 0x4 through the
    // existing (111, 222) = 4 pair. The 0x40 linked identity is create-only
    // from state_raw (Task 38), and the Player 0x24 owner list only back-patches
    // kind-13 master slots (Task 40), so the kind-4 must be spawned after its
    // owner exists with state_raw naming that owner.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6201, 5, 1, 0, 0, [0; 5], 0, 222),
        61,
    );
    let owner_key = world.get_by_dw_id(6201).expect("player owner spawned");
    assert_eq!(
        world.get(owner_key).expect("owner entity").custom_camp,
        Some(222)
    );
    let mut linked_state_raw = [0u8; 8];
    linked_state_raw[..4].copy_from_slice(&6201u32.to_le_bytes());
    let linked_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6103,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: linked_state_raw,
        },
    );
    sync.handle_packet(&mut world, &linked_0x40, 62);
    let key_linked_0x40 = world.get_by_dw_id(6103).expect("linked 0x40 spawned");
    assert_eq!(
        world
            .get(key_linked_0x40)
            .expect("linked 0x40 entity")
            .custom_camp,
        Some(0)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(key_linked_0x40), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "owner resolution must precede custom input: zero-input kind-4 reaches raw 0x4 via its owner"
    );
    // Missing-owner counter-control: the same fresh shape without a live owner
    // cannot reach raw 0x4.
    let mut missing_state_raw = [0u8; 8];
    missing_state_raw[..4].copy_from_slice(&9999u32.to_le_bytes());
    let missing_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6104,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: missing_state_raw,
        },
    );
    sync.handle_packet(&mut world, &missing_0x40, 63);
    let key_missing_0x40 = world
        .get_by_dw_id(6104)
        .expect("missing-owner 0x40 spawned");
    assert_eq!(
        world
            .get(key_missing_0x40)
            .expect("missing-owner 0x40 entity")
            .custom_camp,
        Some(0)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(key_missing_0x40), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "kind-4 without a live owner must stay unknown and cannot prove custom-input behavior"
    );

    // Existing-entity 0x40 and 0x7e updates preserve observed custom_camp and raw 0x4.
    let update_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6002,
            npc_setting_idx: 0,
            mps_x: 100,
            mps_y: 100,
            life_percent: 75,
            duration_s: 2,
            state_raw: [0; 8],
        },
    );
    sync.handle_packet(&mut world, &update_0x40, 7);
    // Assert applied packet effects and preserved custom input after each update.
    // The 0x40 duration store is observed at VA 0x004e5629.
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .life_percent,
        75
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .duration_ticks,
        36
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let update_0x7e = decode_wire(
        &mut dispatcher,
        &S2cNpcMedSync {
            id: 6002,
            mps_x: 3000,
            mps_y: 2000,
            life_percent: 65,
            dir: 15,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        },
    );
    sync.handle_packet(&mut world, &update_0x7e, 8);
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .life_percent,
        65
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .mps_pos(),
        WorldMpsCoord::new_2d(3000, 2000)
    );
    assert_eq!(
        world.get(target_key).expect("target entity after 0x7e").dir,
        15
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. Observed zero control on standing kind-12 target -> Some(0), lookup 1.
    // The kind-0 viewer never reaches the player-only kind-12 gate
    // (VA 0x00493a48..0x00493a86; evidence addendum 2026-11-14), so the
    // zero-key lookup continues to the Task-35 tail.
    let set_target_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 6002,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &set_target_zero, 9);
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(0)
    );
    assert_eq!(world.custom_camp_table().query(111, 0), 1);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "zero-key kind-12 target with non-player viewer must continue to Task-35 tail, not 0x40"
    );

    // 4. Remote 0x29 removal and fresh generation retain shared pair entry.
    sync.handle_packet(&mut world, &set_target_222, 10);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let remove_target = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 6002 });
    sync.handle_packet(&mut world, &remove_target, 11);
    assert!(world.get(target_key).is_none());
    assert!(world.get_by_dw_id(6002).is_none());

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 333),
        12,
    );
    let respawned_key = world.get_by_dw_id(6002).expect("respawned target");
    assert_ne!(respawned_key, target_key);
    assert!(world.get(target_key).is_none());
    // Absent (111,333) pair with the kind-0 viewer continues to the Task-35
    // tail: the kind-12 gate requires a resolved player viewer
    // (evidence addendum 2026-11-14).
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(respawned_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "absent-pair kind-12 target with non-player viewer must continue to Task-35 tail, not 0x40"
    );

    sync.handle_packet(&mut world, &set_target_222, 13);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(respawned_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 5. 0x22 world transition drops entities while conservative policy retains shared table.
    let sync_world_2 = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 2,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world_2, 14);
    assert_eq!(world.entity_count(), 0);
    assert!(world.get(viewer_key).is_none());
    assert!(world.get(respawned_key).is_none());

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6001, 0, 1, 0, 0, [0; 5], 0, 111),
        15,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 222),
        16,
    );
    let viewer_2 = world.get_by_dw_id(6001).expect("viewer recreated");
    let target_2 = world.get_by_dw_id(6002).expect("target recreated");
    assert_eq!(
        world.evaluate_relation(Some(viewer_2), Some(target_2), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 6. Death/doing and local 0x29 do not reset custom_camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 5, 0, [0; 5], 0, 222),
        17,
    );
    assert_eq!(
        world.get(target_2).expect("doing=5 target").custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_2), Some(target_2), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10)),
    );

    assert!(world.set_local_player(viewer_2));
    let remove_local = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 6001 });
    sync.handle_packet(&mut world, &remove_local, 18);
    assert_eq!(
        world
            .get(viewer_2)
            .expect("local viewer preserved")
            .custom_camp,
        Some(111)
    );

    // Released NPC slots are reset before reuse (0x00494682 -> 0x0048eec5).
    // Exercise both writer-free spawn paths through the real packet seam.
    let mut tick = 19;
    for (id, spawn_packet) in [(6101, &fresh_0x40), (6102, &fresh_0x7e)] {
        sync.handle_packet(&mut world, spawn_packet, tick);
        tick += 1;
        let old_key = world.get_by_dw_id(id).expect("fresh recycling probe");
        assert_eq!(world.get(old_key).unwrap().custom_camp, Some(0));

        let hydrate = decode_wire(
            &mut dispatcher,
            &S2cNpcCustomCampSync {
                id,
                custom_camp: 777,
            },
        );
        sync.handle_packet(&mut world, &hydrate, tick);
        tick += 1;
        assert_eq!(world.get(old_key).unwrap().custom_camp, Some(777));

        let remove = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id });
        sync.handle_packet(&mut world, &remove, tick);
        tick += 1;
        assert!(world.get(old_key).is_none());
        assert!(world.get_by_dw_id(id).is_none());

        sync.handle_packet(&mut world, spawn_packet, tick);
        tick += 1;
        let new_key = world.get_by_dw_id(id).expect("recreated recycling probe");
        assert_ne!(new_key, old_key);
        assert_eq!(world.get(new_key).unwrap().custom_camp, Some(0));
    }
}

/// TASK-11-06-49: the target-kind-12 gate requires a resolved player viewer.
///
/// Canonical binary: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`,
/// `19,681,280` bytes, SHA-256
/// `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
///
/// Proves through the production caller `WorldState::evaluate_relation ->
/// evaluate_verified_prefix_with_lookup` that only resolved viewer kind 5
/// reaches the target-kind-12 gate at `VA 0x00493fcb`
/// (`VA 0x00493a48..0x00493a86`; see the `2026-11-14` addendum in
/// `docs/evidence/custom-camp-relation-routing.md`). Custom result 4 keeps its
/// earlier precedence for every viewer kind; result 8 stays in conditional
/// peace (Task-36); any other non-player fallthrough continues to the Task-35
/// tail.
#[test]
fn custom_camp_kind12_requires_player_viewer() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::S2cSyncWorld;
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    const TASK35_TAIL: &str = "beyond Task-34 scope; Task-11-06-35 owns continuation";
    const TASK36_PEACE: &str = "conditional peace block owned by Task-11-06-36";

    fn apply_0x88(
        sync: &mut WorldSyncHandler,
        world: &mut WorldState,
        dispatcher: &mut ProtocolDispatcher,
        key1: u32,
        key2: u32,
        value: i32,
        tick: u64,
    ) {
        let mut bytes = Vec::with_capacity(13);
        bytes.push(0x88);
        bytes.extend_from_slice(&key1.to_le_bytes());
        bytes.extend_from_slice(&key2.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
        let packet: ServerPacket = dispatcher
            .decode_s2c(&bytes)
            .expect("literal 0x88 frame must decode");
        sync.handle_packet(world, &packet, tick);
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();
    let mut tick = 0u64;

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        tick,
    );
    tick += 1;

    // Distinct standing viewers with raw kinds 0/5/12 and one kind-12 target.
    // All customs are known nonzero; no ordered pair is inserted yet. The
    // player viewer keeps a nonzero camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7001, 0, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7002, 5, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7003, 12, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7004, 12, 5, 0, 0, [0; 5], 0, 222),
        tick,
    );
    tick += 1;

    let viewer0_key = world.get_by_dw_id(7001).expect("kind-0 viewer spawned");
    let viewer5_key = world.get_by_dw_id(7002).expect("player viewer spawned");
    let viewer12_key = world.get_by_dw_id(7003).expect("kind-12 viewer spawned");
    let target_key = world.get_by_dw_id(7004).expect("kind-12 target spawned");
    assert_eq!(
        world.get(viewer0_key).expect("kind-0 viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(viewer5_key).expect("player viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(viewer5_key).expect("player viewer").camp,
        1,
        "player viewer keeps a nonzero camp"
    );
    assert_eq!(
        world.get(viewer12_key).expect("kind-12 viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(target_key).expect("kind-12 target").custom_camp,
        Some(222)
    );
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    // Set standing explicitly: the spawn state_byte encoding is not used to
    // infer doing states in this focused evaluator control.
    for key in [viewer0_key, viewer5_key, viewer12_key, target_key] {
        world.get_mut(key).expect("spawned entity").doing = NpcDoing::Stand;
    }

    // Absent pair (lookup 1): only the player viewer reaches the kind-12 gate.
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        let expected_player = match doing {
            NpcDoing::Stand => RelationOutcome::Raw(RelationRaw(0x40)),
            _ => RelationOutcome::Raw(RelationRaw(0x10)),
        };
        assert_eq!(
            world.evaluate_relation(Some(viewer5_key), Some(target_key), &ctx),
            expected_player,
            "absent pair: player viewer with target doing {doing:?} must reach the kind-12 gate"
        );
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer12_key, 12)] {
            assert!(
                matches!(
                    world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                    RelationOutcome::ConservativeUnknown { reason }
                        if reason == TASK35_TAIL
                ),
                "absent pair: viewer kind {raw_kind} with target doing {doing:?} must continue to Task-35 tail"
            );
        }
    }

    // Pair result 4 keeps its earlier precedence for every viewer kind, so it
    // must not move behind the kind gate.
    apply_0x88(&mut sync, &mut world, &mut dispatcher, 111, 222, 4, tick);
    tick += 1;
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        let expected = match doing {
            NpcDoing::Stand => RelationOutcome::Raw(RelationRaw(0x4)),
            _ => RelationOutcome::Raw(RelationRaw(0x10)),
        };
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer5_key, 5), (viewer12_key, 12)] {
            assert_eq!(
                world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                expected,
                "pair result 4: viewer kind {raw_kind} with target doing {doing:?} must stay before the kind gate"
            );
        }
    }

    // Pair result 8 enters conditional peace (Task-36) for every viewer kind.
    apply_0x88(&mut sync, &mut world, &mut dispatcher, 111, 222, 8, tick);
    assert_eq!(world.custom_camp_table().query(111, 222), 8);
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer5_key, 5), (viewer12_key, 12)] {
            assert!(
                matches!(
                    world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                    RelationOutcome::ConservativeUnknown { reason }
                        if reason == TASK36_PEACE
                ),
                "pair result 8: viewer kind {raw_kind} with target doing {doing:?} must enter Task-36 peace"
            );
        }
    }
}
