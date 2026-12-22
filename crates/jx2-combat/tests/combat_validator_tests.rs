use jx2_combat::{
    mps_distance, validate_cast, AdmittedCast, CastDecision, CastRejection, CastSnapshot,
    CastTarget, CombatCooldowns, LocalSkillRoster, SkillDef, SkillMutexTable, SkillTable,
};

struct TestContext {
    skills: SkillTable,
    roster: LocalSkillRoster,
    cooldowns: CombatCooldowns,
    mutex: SkillMutexTable,
}

impl TestContext {
    fn new() -> Self {
        let mut skills = SkillTable::default();
        skills.insert(SkillDef {
            id: 26,
            skill_type: 1,
            style1: 0,
            route: 0,
            max_level: 10,
            max_expand_level: 12,
        });
        skills.insert(SkillDef {
            id: 465,
            skill_type: 1,
            style1: 0,
            route: 0,
            max_level: 10,
            max_expand_level: 10,
        });

        let mut roster = LocalSkillRoster::default();
        roster.apply_learned_level(26, 5);
        roster.apply_learned_level(465, 3);

        let mutex = SkillMutexTable::parse_ini(b"[SkillCDShare]\nSkillSet0=26,465\n");

        Self {
            skills,
            roster,
            cooldowns: CombatCooldowns::default(),
            mutex,
        }
    }

    fn validate(&self, snap: &CastSnapshot) -> CastDecision {
        validate_cast(
            &self.skills,
            &self.roster,
            &self.cooldowns,
            &self.mutex,
            snap,
        )
    }
}

fn base_entity_snapshot() -> CastSnapshot {
    CastSnapshot {
        skill_id: 26,
        skill_level: 5,
        skill_supported: true,
        target: CastTarget::Entity(42),
        actor_mps: (1000, 2000),
        actor_alive: true,
        actor_mana: Some(100),
        target_mps: Some((1300, 2400)),
        target_alive: true,
        relation_allows_attack: true,
        max_range_mps: 500,
        mana_cost: 25,
        current_tick: 100,
        ..CastSnapshot::default()
    }
}

#[test]
fn admits_exact_boundary_distance_for_entity_and_ground() {
    let ctx = TestContext::new();

    // 3-4-5 triangle: delta (300, 400) => distance == 500 == max_range_mps.
    let entity_snap = base_entity_snapshot();
    assert_eq!(
        ctx.validate(&entity_snap),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Entity(42),
            distance_mps: 500,
        })
    );

    let ground_snap = CastSnapshot {
        target: CastTarget::GroundMps { x: 1300, y: 2400 },
        target_mps: None,
        target_alive: false,
        relation_allows_attack: false,
        ..entity_snap
    };
    assert_eq!(
        ctx.validate(&ground_snap),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1300, y: 2400 },
            distance_mps: 500,
        })
    );
}

#[test]
fn rejects_actor_unavailable_before_skill_and_cooldown_checks() {
    let mut ctx = TestContext::new();
    ctx.cooldowns.record_cooldown(26, 90, 0, 50, 0, 0);

    let snap = CastSnapshot {
        actor_alive: false,
        skill_id: 9999,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&snap),
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
}

#[test]
fn rejects_unknown_skill_and_invalid_level() {
    let ctx = TestContext::new();

    let unknown = CastSnapshot {
        skill_id: 9999,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&unknown),
        CastDecision::Rejected(CastRejection::UnknownSkill)
    );

    let zero_level = CastSnapshot {
        skill_level: 0,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&zero_level),
        CastDecision::Rejected(CastRejection::InvalidLevel)
    );

    let over_expand = CastSnapshot {
        skill_level: 13,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&over_expand),
        CastDecision::Rejected(CastRejection::InvalidLevel)
    );
}

#[test]
fn rejects_unlearned_and_unsupported_skill_style() {
    let mut ctx = TestContext::new();
    ctx.skills.insert(SkillDef {
        id: 77,
        skill_type: 2,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });

    let unlearned = CastSnapshot {
        skill_id: 77,
        skill_level: 1,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&unlearned),
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );

    let unsupported = CastSnapshot {
        skill_supported: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&unsupported),
        CastDecision::Rejected(CastRejection::UnsupportedSkillStyle)
    );
}

#[test]
fn admits_unlearned_active_default_normal_attack_at_level_one_only() {
    let mut ctx = TestContext::new();
    ctx.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    ctx.skills.insert(SkillDef {
        id: 77,
        skill_type: 2,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });

    assert!(ctx.roster.base_level(1).is_none());

    let default_lvl1 = CastSnapshot {
        skill_id: 1,
        skill_level: 1,
        equipped_weapon_detail_type: None,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&default_lvl1),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 1,
            skill_level: 1,
            target: CastTarget::Entity(42),
            distance_mps: 500,
        })
    );

    let default_lvl2 = CastSnapshot {
        skill_level: 2,
        ..default_lvl1
    };
    assert_eq!(
        ctx.validate(&default_lvl2),
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );

    let non_default_unlearned = CastSnapshot {
        skill_id: 77,
        skill_level: 1,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&non_default_unlearned),
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );
}

#[test]
fn rejects_direct_and_linked_cooldown_and_admits_at_deadline() {
    let mut ctx = TestContext::new();
    // Skill 465 shares cooldown with 26 via SkillMutexTable.
    ctx.cooldowns.record_cooldown(465, 90, 0, 20, 0, 0);

    let blocked_by_linked = CastSnapshot {
        current_tick: 100,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&blocked_by_linked),
        CastDecision::Rejected(CastRejection::OnCooldown {
            remaining_ticks: 10
        })
    );

    let ready_at_deadline = CastSnapshot {
        current_tick: 110,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&ready_at_deadline),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Entity(42),
            distance_mps: 500,
        })
    );
}

#[test]
fn rejects_insufficient_mana_and_admits_exact_or_none_mana() {
    let ctx = TestContext::new();

    let low_mana = CastSnapshot {
        actor_mana: Some(24),
        mana_cost: 25,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&low_mana),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: 25,
            available: 24,
        })
    );

    let exact_mana = CastSnapshot {
        actor_mana: Some(25),
        mana_cost: 25,
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&exact_mana),
        CastDecision::Admitted(_)
    ));

    let no_mana_pool = CastSnapshot {
        actor_mana: None,
        mana_cost: 999,
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&no_mana_pool),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn rejects_entity_target_not_found_and_disallowed_relation() {
    let ctx = TestContext::new();

    let missing_pos = CastSnapshot {
        target_mps: None,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&missing_pos),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );

    let dead_target = CastSnapshot {
        target_alive: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&dead_target),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );

    let friendly_target = CastSnapshot {
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&friendly_target),
        CastDecision::Rejected(CastRejection::DisallowedRelation)
    );
}

#[test]
fn rejects_out_of_range_for_entity_and_ground() {
    let ctx = TestContext::new();

    let entity_far = CastSnapshot {
        target_mps: Some((1302, 2400)),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&entity_far),
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: 501,
            max_range_mps: 500,
        })
    );

    let ground_far = CastSnapshot {
        target: CastTarget::GroundMps { x: 1302, y: 2400 },
        target_mps: None,
        target_alive: false,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&ground_far),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1301, y: 2399 },
            distance_mps: 500,
        })
    );

    let ground_axis_far = CastSnapshot {
        target: CastTarget::GroundMps { x: 1800, y: 2000 },
        target_mps: None,
        target_alive: false,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&ground_axis_far),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1500, y: 2000 },
            distance_mps: 500,
        })
    );

    let ground_zero_range = CastSnapshot {
        max_range_mps: 0,
        ..ground_axis_far
    };
    assert_eq!(
        ctx.validate(&ground_zero_range),
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: 800,
            max_range_mps: 0,
        })
    );
}

#[test]
fn normalizes_target_types_and_self_fallbacks() {
    let ctx = TestContext::new();

    // TargetType = 0 without ValidObject & 0x2 rejects GroundMps with RequiresEntityTarget.
    let entity_only_ground = CastSnapshot {
        target_type: 0,
        valid_object: 0x1c8,
        target: CastTarget::GroundMps { x: 1100, y: 2000 },
        target_mps: None,
        target_alive: false,
        relation_allows_attack: false,
        actor_dw_id: Some(77),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&entity_only_ground),
        CastDecision::Rejected(CastRejection::RequiresEntityTarget)
    );
    assert_eq!(
        CastRejection::RequiresEntityTarget.legacy_message(),
        Some("Chỉ có thể sử dụng võ công này với người!")
    );

    // TargetType = 0 with ValidObject & 0x2 rewrites GroundMps to Entity(self_id).
    let self_ground = CastSnapshot {
        valid_object: 0x2,
        ..entity_only_ground
    };
    assert_eq!(
        ctx.validate(&self_ground),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Entity(77),
            distance_mps: 0,
        })
    );

    // TargetType = 0 with ValidObject & 0x2 rewrites dead/non-hostile Entity to Entity(self_id).
    let self_dead_entity = CastSnapshot {
        target_type: 0,
        valid_object: 0x2,
        actor_dw_id: Some(77),
        target: CastTarget::Entity(99),
        target_mps: Some((9999, 9999)),
        target_alive: false,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&self_dead_entity),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Entity(77),
            distance_mps: 0,
        })
    );

    // TargetType = 1 rewrites live Entity to GroundMps, bypassing relation check and clamping range.
    let ground_only_friendly = CastSnapshot {
        target_type: 1,
        target: CastTarget::Entity(42),
        target_mps: Some((1300, 2400)),
        target_alive: true,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&ground_only_friendly),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1300, y: 2400 },
            distance_mps: 500,
        })
    );
    let ground_only_far_entity = CastSnapshot {
        target_mps: Some((1800, 2000)),
        ..ground_only_friendly
    };
    assert_eq!(
        ctx.validate(&ground_only_far_entity),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1500, y: 2000 },
            distance_mps: 500,
        })
    );
    let ground_only_dead_entity = CastSnapshot {
        target_alive: false,
        ..ground_only_friendly
    };
    assert_eq!(
        ctx.validate(&ground_only_dead_entity),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );

    // TargetType = 2 with ValidObject & 0x2 rewrites disallowed-relation Entity to Entity(self_id).
    let both_self_fallback = CastSnapshot {
        target_type: 2,
        valid_object: 0x2,
        actor_dw_id: Some(77),
        target: CastTarget::Entity(42),
        target_mps: Some((1200, 2000)),
        target_alive: true,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&both_self_fallback),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Entity(77),
            distance_mps: 0,
        })
    );
}

#[test]
fn mps_distance_handles_large_coordinates_without_overflow() {
    assert_eq!(mps_distance((0, 0), (300, 400)), 500);
    assert_eq!(
        mps_distance((-1_000_000, -1_000_000), (1_000_000, 1_000_000)),
        2_828_427
    );
    assert_eq!(mps_distance((i32::MIN, 0), (i32::MAX, 0)), i32::MAX);
}

#[test]
fn enforces_cast_in_city_gate() {
    let ctx = TestContext::new();

    let blocked = CastSnapshot {
        actor_in_city: true,
        cast_in_city: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&blocked),
        CastDecision::Rejected(CastRejection::ForbiddenInCity)
    );

    let allowed = CastSnapshot {
        actor_in_city: true,
        cast_in_city: true,
        ..base_entity_snapshot()
    };
    assert!(matches!(ctx.validate(&allowed), CastDecision::Admitted(_)));
}

#[test]
fn enforces_horse_limit_modes_and_warhorse_requirement() {
    let ctx = TestContext::new();

    // horse_limit == 1: forbidden on any horse.
    let limit1_mounted = CastSnapshot {
        horse_limit: 1,
        actor_is_riding: true,
        actor_has_warhorse: true,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&limit1_mounted),
        CastDecision::Rejected(CastRejection::ForbiddenOnHorse)
    );

    // horse_limit == 0: allowed on foot or warhorse, rejected on regular horse.
    let limit0_regular_horse = CastSnapshot {
        horse_limit: 0,
        actor_is_riding: true,
        actor_has_warhorse: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&limit0_regular_horse),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );
    let limit0_warhorse = CastSnapshot {
        horse_limit: 0,
        actor_is_riding: true,
        actor_has_warhorse: true,
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&limit0_warhorse),
        CastDecision::Admitted(_)
    ));

    // horse_limit == 2: requires riding + warhorse.
    let limit2_on_foot = CastSnapshot {
        horse_limit: 2,
        actor_is_riding: false,
        actor_has_warhorse: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&limit2_on_foot),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );
    let limit2_regular_horse = CastSnapshot {
        horse_limit: 2,
        actor_is_riding: true,
        actor_has_warhorse: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&limit2_regular_horse),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );
    let limit2_warhorse = CastSnapshot {
        horse_limit: 2,
        actor_is_riding: true,
        actor_has_warhorse: true,
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&limit2_warhorse),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn enforces_weapon_limit_and_durability() {
    let ctx = TestContext::new();

    // weapon_limit == 0x8000 (unarmed-only): admits unarmed, rejects equipped gloves.
    let unarmed_ok = CastSnapshot {
        weapon_limit: 0x8000,
        equipped_weapon_detail_type: None,
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&unarmed_ok),
        CastDecision::Admitted(_)
    ));
    let unarmed_only_with_gloves = CastSnapshot {
        weapon_limit: 0x8000,
        equipped_weapon_detail_type: Some(0),
        equipped_weapon_durability: Some(50),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&unarmed_only_with_gloves),
        CastDecision::Rejected(CastRejection::WeaponMismatch)
    );

    // weapon_limit == 1 (gloves detail_type == 0): rejects unarmed, sword, broken gloves.
    let gloves_unarmed = CastSnapshot {
        weapon_limit: 1,
        equipped_weapon_detail_type: None,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&gloves_unarmed),
        CastDecision::Rejected(CastRejection::UnarmedForbidden)
    );
    let gloves_sword = CastSnapshot {
        weapon_limit: 1,
        equipped_weapon_detail_type: Some(2),
        equipped_weapon_durability: Some(50),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&gloves_sword),
        CastDecision::Rejected(CastRejection::WeaponMismatch)
    );
    let gloves_broken = CastSnapshot {
        weapon_limit: 1,
        equipped_weapon_detail_type: Some(0),
        equipped_weapon_durability: Some(0),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&gloves_broken),
        CastDecision::Rejected(CastRejection::WeaponBroken)
    );
    let gloves_ok = CastSnapshot {
        weapon_limit: 1,
        equipped_weapon_detail_type: Some(0),
        equipped_weapon_durability: Some(1),
        ..base_entity_snapshot()
    };
    assert!(matches!(
        ctx.validate(&gloves_ok),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn enforces_life_and_stamina_costs_and_legacy_messages() {
    let ctx = TestContext::new();

    let low_life = CastSnapshot {
        actor_life: Some(19),
        life_cost: 20,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&low_life),
        CastDecision::Rejected(CastRejection::InsufficientLife {
            required: 20,
            available: 19,
        })
    );

    let low_stamina = CastSnapshot {
        actor_stamina: Some(9),
        stamina_cost: 10,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&low_stamina),
        CastDecision::Rejected(CastRejection::InsufficientStamina {
            required: 10,
            available: 9,
        })
    );

    assert_eq!(
        CastRejection::ForbiddenOnHorse.legacy_message(),
        Some("Không thể cưỡi ngựa khi sử dụng võ công này!")
    );
    assert_eq!(
        CastRejection::RequiresWarhorse.legacy_message(),
        Some("Bạn cần phải cưỡi chiến mã đặc thù để sử dụng võ công này!")
    );
    assert_eq!(
        CastRejection::UnarmedForbidden.legacy_message(),
        Some("Bạn không thể tay không sử dụng võ công này!")
    );
    assert_eq!(
        CastRejection::WeaponMismatch.legacy_message(),
        Some("Vũ khí của bạn không phù hợp với võ công sử dụng!")
    );
    assert_eq!(
        CastRejection::WeaponBroken.legacy_message(),
        Some("Trang bị đã hỏng, không thể sử dụng võ công này!")
    );
    assert_eq!(
        CastRejection::ForbiddenInCity.legacy_message(),
        Some("Võ công này không thể sử dụng tại đây!")
    );
    assert_eq!(
        CastRejection::InsufficientMana {
            required: 10,
            available: 5,
        }
        .legacy_message(),
        Some("Nội lực không đủ!")
    );
    assert_eq!(
        CastRejection::InsufficientLife {
            required: 10,
            available: 5,
        }
        .legacy_message(),
        Some("Sinh lực còn lại không đủ!")
    );
    assert_eq!(
        CastRejection::InsufficientStamina {
            required: 10,
            available: 5,
        }
        .legacy_message(),
        Some("Thể lực hiện tại không đủ!")
    );
    assert_eq!(CastRejection::TargetNotFound.legacy_message(), None);
}

#[test]
fn enforces_trap_target_type_3_and_extended_resource_and_reagent_costs() {
    use jx2_combat::{
        validate_cast_extended, ExtendedCastCosts, ExtendedCastSnapshot, ReagentRequirement,
        SkillLevelData,
    };

    let ctx = TestContext::new();

    // TargetType == 3 (Trap) rejects Entity and GroundMps targets and admits Trap(id).
    let trap_entity = CastSnapshot {
        target_type: 3,
        target: CastTarget::Entity(42),
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&trap_entity),
        CastDecision::Rejected(CastRejection::RequiresTrapTarget)
    );
    let trap_ground = CastSnapshot {
        target_type: 3,
        target: CastTarget::GroundMps { x: 1100, y: 2100 },
        target_mps: None,
        target_alive: false,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&trap_ground),
        CastDecision::Rejected(CastRejection::RequiresTrapTarget)
    );
    assert_eq!(
        CastRejection::RequiresTrapTarget.legacy_message(),
        Some("Chỉ có thể sử dụng võ công này với Bẫy!")
    );

    let trap_target = CastSnapshot {
        target_type: 3,
        target: CastTarget::Trap(7),
        target_mps: Some((1100, 2100)),
        target_alive: false,
        relation_allows_attack: false,
        ..base_entity_snapshot()
    };
    let admitted = match ctx.validate(&trap_target) {
        CastDecision::Admitted(admitted) => admitted,
        other => panic!("expected Admitted, got {other:?}"),
    };
    assert_eq!(admitted.target, CastTarget::Trap(7));

    // Extended costs extracted from SkillLevelData.
    let level_data = SkillLevelData {
        skill_id: 26,
        level: 5,
        cost_attribs: vec![
            ("cost_mana_percent".into(), 10),
            ("cost_gas_point".into(), 5),
            ("cost_spirit".into(), 15),
            ("cost_momentum".into(), 2),
            ("cost_lingli_point".into(), 20),
            ("cost_tianzi".into(), 3),
            ("cost_love_degree".into(), 4),
            ("cost_goods_id".into(), 9001),
            ("cost_goods_num".into(), 2),
            ("cost_usable_id_1".into(), (1 << 16) | 11),
            ("cost_usable_num_1".into(), 1),
        ],
        ..Default::default()
    };
    let costs = ExtendedCastCosts::from_level_data(&level_data, false);
    assert_eq!(costs.mana_percent, 10);
    assert_eq!(costs.gas_point, 5);
    assert_eq!(costs.reagents.len(), 2);

    let ok_snap = ExtendedCastSnapshot {
        base: CastSnapshot {
            actor_mana: Some(40),
            mana_cost: 20,
            ..trap_target
        },
        costs,
        actor_max_mana: Some(200), // 10% = 20 -> total mana_cost = 40
        actor_gas: Some(5),
        actor_spirit: Some(15),
        actor_momentum: Some(2),
        actor_lingli: Some(20),
        actor_tianzi: Some(3),
        actor_love_degree: Some(4),
        available_reagents: vec![(9001, 2)],
        has_thrown_weapon: Some(true),
        has_ammo: Some(true),
        ..Default::default()
    };
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &ok_snap
        ),
        CastDecision::Admitted(_)
    ));

    // Percentage mana pushes total cost above actor_mana.
    let mut low_pct_mana = ok_snap.clone();
    low_pct_mana.base.actor_mana = Some(39);
    assert_eq!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_pct_mana
        ),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: 40,
            available: 39,
        })
    );

    // Check gas, spirit, momentum, lingli, tianzi, love_degree, reagents, thrown, ammo.
    let mut low_gas = ok_snap.clone();
    low_gas.actor_gas = Some(4);
    assert_eq!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_gas
        ),
        CastDecision::Rejected(CastRejection::InsufficientGas {
            required: 5,
            available: 4,
        })
    );

    let mut low_spirit = ok_snap.clone();
    low_spirit.actor_spirit = Some(14);
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_spirit
        ),
        CastDecision::Rejected(CastRejection::InsufficientSpirit { .. })
    ));

    let mut low_momentum = ok_snap.clone();
    low_momentum.actor_momentum = Some(1);
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_momentum
        ),
        CastDecision::Rejected(CastRejection::InsufficientMomentum { .. })
    ));

    let mut low_lingli = ok_snap.clone();
    low_lingli.actor_lingli = Some(19);
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_lingli
        ),
        CastDecision::Rejected(CastRejection::InsufficientLingli { .. })
    ));

    let mut low_tianzi = ok_snap.clone();
    low_tianzi.actor_tianzi = Some(2);
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_tianzi
        ),
        CastDecision::Rejected(CastRejection::InsufficientTianzi { .. })
    ));

    let mut low_love = ok_snap.clone();
    low_love.actor_love_degree = Some(3);
    assert!(matches!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &low_love
        ),
        CastDecision::Rejected(CastRejection::InsufficientLoveDegree { .. })
    ));

    let mut missing_thrown = ok_snap.clone();
    missing_thrown.has_thrown_weapon = Some(false);
    assert_eq!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &missing_thrown
        ),
        CastDecision::Rejected(CastRejection::MissingThrownWeapon)
    );

    let mut missing_reagent = ok_snap.clone();
    missing_reagent.available_reagents = vec![(9001, 1)];
    assert_eq!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &missing_reagent
        ),
        CastDecision::Rejected(CastRejection::InsufficientReagent {
            item_id: 9001,
            required: 2,
            available: 1,
        })
    );

    let mut missing_ammo = ok_snap;
    missing_ammo.costs.reagents = vec![ReagentRequirement {
        item_id: (1 << 16) | 15,
        required: 1,
        equip_detail_type: Some(15),
    }];
    missing_ammo.has_ammo = Some(false);
    assert_eq!(
        validate_cast_extended(
            &ctx.skills,
            &ctx.roster,
            &ctx.cooldowns,
            &ctx.mutex,
            &missing_ammo
        ),
        CastDecision::Rejected(CastRejection::MissingAmmo)
    );
}

#[test]
fn pk_mode_zero_cost_mana_percent_pk_overrides_pve_mana_percent() {
    use jx2_combat::{ExtendedCastCosts, SkillLevelData};

    let data = SkillLevelData {
        skill_id: 26,
        level: 5,
        cost_attribs: vec![
            ("cost_mana_percent".to_string(), 25),
            ("cost_mana_percent_pk".to_string(), 0),
        ],
        ..SkillLevelData::default()
    };

    assert_eq!(
        ExtendedCastCosts::from_level_data(&data, false).mana_percent,
        25
    );
    assert_eq!(
        ExtendedCastCosts::from_level_data(&data, true).mana_percent,
        0
    );

    let neg_pk_data = SkillLevelData {
        skill_id: 26,
        level: 5,
        cost_attribs: vec![
            ("cost_mana_percent".to_string(), 30),
            ("cost_mana_percent_pk".to_string(), -1),
        ],
        ..SkillLevelData::default()
    };
    assert_eq!(
        ExtendedCastCosts::from_level_data(&neg_pk_data, true).mana_percent,
        30
    );
}

#[test]
fn target_type_3_trap_rejects_missing_or_out_of_range_and_admits_in_range() {
    let ctx = TestContext::new();

    let missing = CastSnapshot {
        target_type: 3,
        target: CastTarget::Trap(9),
        target_mps: None,
        max_range_mps: 300,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&missing),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );

    let out_of_range = CastSnapshot {
        target_type: 3,
        target: CastTarget::Trap(9),
        target_mps: Some((1400, 2000)),
        max_range_mps: 300,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&out_of_range),
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: 400,
            max_range_mps: 300,
        })
    );

    let in_range = CastSnapshot {
        target_type: 3,
        target: CastTarget::Trap(9),
        target_mps: Some((1300, 2000)),
        max_range_mps: 300,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&in_range),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::Trap(9),
            distance_mps: 300,
        })
    );
}

#[test]
fn target_type_1_rewrites_trap_target_to_ground_mps() {
    let ctx = TestContext::new();

    let snap = CastSnapshot {
        target_type: 1,
        target: CastTarget::Trap(9),
        target_mps: Some((1050, 2050)),
        target_alive: false,
        max_range_mps: 300,
        ..base_entity_snapshot()
    };
    assert_eq!(
        ctx.validate(&snap),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 26,
            skill_level: 5,
            target: CastTarget::GroundMps { x: 1050, y: 2050 },
            distance_mps: mps_distance((1000, 2000), (1050, 2050)),
        })
    );
}
