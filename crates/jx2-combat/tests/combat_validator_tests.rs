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
            max_level: 10,
            max_expand_level: 12,
        });
        skills.insert(SkillDef {
            id: 465,
            skill_type: 1,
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
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: 501,
            max_range_mps: 500,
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
