use crate::{CombatCooldowns, LocalSkillRoster, SkillMutexTable, SkillTable};

/// Distinguishes an NPC identity from a ground point in MPS coordinates. Legacy anchor: `0x00596ba0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastTarget {
    Entity(u32),
    GroundMps { x: i32, y: i32 },
}

/// Reason a cast request was rejected during pure validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastRejection {
    UnknownSkill,
    InvalidLevel,
    SkillNotLearned,
    OnCooldown {
        remaining_ticks: u64,
    },
    ActorUnavailable,
    TargetNotFound,
    DisallowedRelation,
    OutOfRange {
        distance_mps: i32,
        max_range_mps: i32,
    },
    InsufficientMana {
        required: i32,
        available: i32,
    },
    UnsupportedSkillStyle,
}

/// Validated cast parameters ready for command emission or local simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmittedCast {
    pub skill_id: u16,
    pub skill_level: u8,
    pub target: CastTarget,
    pub distance_mps: i32,
}

/// Result of pure cast validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastDecision {
    Admitted(AdmittedCast),
    Rejected(CastRejection),
}

/// Immutable snapshot of world/actor state needed to validate a cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastSnapshot {
    pub skill_id: u16,
    pub skill_level: u8,
    pub skill_supported: bool,
    pub target: CastTarget,
    pub actor_mps: (i32, i32),
    pub actor_alive: bool,
    pub actor_mana: Option<i32>,
    pub target_mps: Option<(i32, i32)>,
    pub target_alive: bool,
    pub relation_allows_attack: bool,
    pub max_range_mps: i32,
    pub mana_cost: i32,
    pub current_tick: u64,
}

/// Integer Euclidean MPS distance matching `KSubWorld::GetDistance` (`VA 0x00494100`).
#[must_use]
pub fn mps_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = (i64::from(a.0) - i64::from(b.0)).unsigned_abs();
    let dy = (i64::from(a.1) - i64::from(b.1)).unsigned_abs();
    let dist_sq = u128::from(dx) * u128::from(dx) + u128::from(dy) * u128::from(dy);
    i32::try_from(dist_sq.isqrt()).unwrap_or(i32::MAX)
}

/// Validates a cast request against skill definitions, learned roster, cooldowns, resources, target, and range.
///
/// Legacy anchors: `0x00596ba0` (`KSkill::CanCast`), `0x005987e9` (`distance <= max_range_mps`), `0x0051af10` (cooldown).
#[must_use]
pub fn validate_cast(
    skills: &SkillTable,
    roster: &LocalSkillRoster,
    cooldowns: &CombatCooldowns,
    mutex: &SkillMutexTable,
    snap: &CastSnapshot,
) -> CastDecision {
    if !snap.actor_alive {
        return CastDecision::Rejected(CastRejection::ActorUnavailable);
    }

    if skills.get(snap.skill_id).is_none() {
        return CastDecision::Rejected(CastRejection::UnknownSkill);
    }
    if !skills.is_valid_skill_level(snap.skill_id, snap.skill_level) {
        return CastDecision::Rejected(CastRejection::InvalidLevel);
    }
    if roster.base_level(snap.skill_id).is_none() {
        return CastDecision::Rejected(CastRejection::SkillNotLearned);
    }
    if !snap.skill_supported {
        return CastDecision::Rejected(CastRejection::UnsupportedSkillStyle);
    }

    let remaining_ticks = cooldowns.remaining_ticks(snap.skill_id, snap.current_tick, mutex);
    if remaining_ticks > 0 {
        return CastDecision::Rejected(CastRejection::OnCooldown { remaining_ticks });
    }

    if let Some(available) = snap.actor_mana {
        if available < snap.mana_cost {
            return CastDecision::Rejected(CastRejection::InsufficientMana {
                required: snap.mana_cost,
                available,
            });
        }
    }

    let dest = match snap.target {
        CastTarget::Entity(_) => {
            let Some(target_mps) = snap.target_mps else {
                return CastDecision::Rejected(CastRejection::TargetNotFound);
            };
            if !snap.target_alive {
                return CastDecision::Rejected(CastRejection::TargetNotFound);
            }
            if !snap.relation_allows_attack {
                return CastDecision::Rejected(CastRejection::DisallowedRelation);
            }
            target_mps
        }
        CastTarget::GroundMps { x, y } => (x, y),
    };

    let distance_mps = mps_distance(snap.actor_mps, dest);
    if distance_mps > snap.max_range_mps {
        return CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps,
            max_range_mps: snap.max_range_mps,
        });
    }

    CastDecision::Admitted(AdmittedCast {
        skill_id: snap.skill_id,
        skill_level: snap.skill_level,
        target: snap.target,
        distance_mps,
    })
}
