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
    RequiresEntityTarget,
    DisallowedRelation,
    OutOfRange {
        distance_mps: i32,
        max_range_mps: i32,
    },
    InsufficientMana {
        required: i32,
        available: i32,
    },
    InsufficientLife {
        required: i32,
        available: i32,
    },
    InsufficientStamina {
        required: i32,
        available: i32,
    },
    ForbiddenOnHorse,
    RequiresWarhorse,
    UnarmedForbidden,
    WeaponMismatch,
    WeaponBroken,
    ForbiddenInCity,
    UnsupportedSkillStyle,
}

impl CastRejection {
    /// Returns the legacy Vietnamese system notice for user-facing pre-cast rejections.
    ///
    /// Legacy string VAs in `z_unpacked.exe`: `0x0091e2a8..0x009203a8`.
    #[must_use]
    pub fn legacy_message(self) -> Option<&'static str> {
        match self {
            Self::ForbiddenOnHorse => Some("Không thể cưỡi ngựa khi sử dụng võ công này!"),
            Self::RequiresWarhorse => {
                Some("Bạn cần phải cưỡi chiến mã đặc thù để sử dụng võ công này!")
            }
            Self::UnarmedForbidden => Some("Bạn không thể tay không sử dụng võ công này!"),
            Self::WeaponMismatch => Some("Vũ khí của bạn không phù hợp với võ công sử dụng!"),
            Self::WeaponBroken => Some("Trang bị đã hỏng, không thể sử dụng võ công này!"),
            Self::ForbiddenInCity => Some("Võ công này không thể sử dụng tại đây!"),
            Self::InsufficientMana { .. } => Some("Nội lực không đủ!"),
            Self::InsufficientLife { .. } => Some("Sinh lực còn lại không đủ!"),
            Self::InsufficientStamina { .. } => Some("Thể lực hiện tại không đủ!"),
            Self::RequiresEntityTarget => Some("Chỉ có thể sử dụng võ công này với người!"),
            Self::UnknownSkill
            | Self::InvalidLevel
            | Self::SkillNotLearned
            | Self::OnCooldown { .. }
            | Self::ActorUnavailable
            | Self::TargetNotFound
            | Self::DisallowedRelation
            | Self::OutOfRange { .. }
            | Self::UnsupportedSkillStyle => None,
        }
    }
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
    pub target_type: i32,
    pub valid_object: u32,
    pub target: CastTarget,
    pub actor_dw_id: Option<u32>,
    pub actor_mps: (i32, i32),
    pub actor_alive: bool,
    pub actor_is_riding: bool,
    pub actor_has_warhorse: bool,
    pub actor_in_city: bool,
    pub cast_in_city: bool,
    pub horse_limit: u8,
    pub weapon_limit: i32,
    pub equipped_weapon_detail_type: Option<u16>,
    pub equipped_weapon_durability: Option<i32>,
    pub actor_mana: Option<i32>,
    pub actor_life: Option<i32>,
    pub life_cost: i32,
    pub actor_stamina: Option<i32>,
    pub stamina_cost: i32,
    pub target_mps: Option<(i32, i32)>,
    pub target_alive: bool,
    pub relation_allows_attack: bool,
    pub max_range_mps: i32,
    pub mana_cost: i32,
    pub current_tick: u64,
}

impl Default for CastSnapshot {
    fn default() -> Self {
        Self {
            skill_id: 0,
            skill_level: 0,
            skill_supported: false,
            target_type: 2,
            valid_object: 0,
            target: CastTarget::GroundMps { x: 0, y: 0 },
            actor_dw_id: None,
            actor_mps: (0, 0),
            actor_alive: false,
            actor_is_riding: false,
            actor_has_warhorse: false,
            actor_in_city: false,
            cast_in_city: true,
            horse_limit: 0,
            weapon_limit: -1,
            equipped_weapon_detail_type: None,
            equipped_weapon_durability: None,
            actor_mana: None,
            actor_life: None,
            life_cost: 0,
            actor_stamina: None,
            stamina_cost: 0,
            target_mps: None,
            target_alive: false,
            relation_allows_attack: false,
            max_range_mps: 0,
            mana_cost: 0,
            current_tick: 0,
        }
    }
}

/// Integer Euclidean MPS distance matching `KSubWorld::GetDistance` (`VA 0x00494100`).
#[must_use]
pub fn mps_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = (i64::from(a.0) - i64::from(b.0)).unsigned_abs();
    let dy = (i64::from(a.1) - i64::from(b.1)).unsigned_abs();
    let dist_sq = u128::from(dx) * u128::from(dx) + u128::from(dy) * u128::from(dy);
    i32::try_from(dist_sq.isqrt()).unwrap_or(i32::MAX)
}

/// Validates a cast request against skill definitions, learned roster, cooldowns, mount/weapon/city gates, resources, target, and range.
///
/// Legacy anchors: `0x004a6e02` (`CastInCity`), `0x00596ba0` (`KSkill::CanCast`), `0x00597bef..0x00597e76` (`HorseLimit`/`WeaponLimit`),
/// `0x005958e0` (`CheckCost`), `0x005987e9` (`distance <= max_range_mps`), `0x0051af10` (cooldown).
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
    let is_active_default_normal = snap.skill_level == 1
        && snap.skill_id
            == skills.default_normal_skill_for_weapon(snap.equipped_weapon_detail_type);
    if roster.base_level(snap.skill_id).is_none() && !is_active_default_normal {
        return CastDecision::Rejected(CastRejection::SkillNotLearned);
    }
    if !snap.skill_supported {
        return CastDecision::Rejected(CastRejection::UnsupportedSkillStyle);
    }
    if snap.actor_in_city && !snap.cast_in_city {
        return CastDecision::Rejected(CastRejection::ForbiddenInCity);
    }

    let remaining_ticks = cooldowns.remaining_ticks(snap.skill_id, snap.current_tick, mutex);
    if remaining_ticks > 0 {
        return CastDecision::Rejected(CastRejection::OnCooldown { remaining_ticks });
    }

    match snap.horse_limit {
        1 if snap.actor_is_riding => {
            return CastDecision::Rejected(CastRejection::ForbiddenOnHorse);
        }
        0 if snap.actor_is_riding && !snap.actor_has_warhorse => {
            return CastDecision::Rejected(CastRejection::RequiresWarhorse);
        }
        2 if !snap.actor_is_riding || !snap.actor_has_warhorse => {
            return CastDecision::Rejected(CastRejection::RequiresWarhorse);
        }
        _ => {}
    }

    if snap.weapon_limit != -1 {
        match snap.equipped_weapon_detail_type {
            None => {
                if (snap.weapon_limit & 0x8000) == 0 {
                    return CastDecision::Rejected(CastRejection::UnarmedForbidden);
                }
            }
            Some(dt) => {
                if dt >= 31 || (snap.weapon_limit & (1i32 << dt)) == 0 {
                    return CastDecision::Rejected(CastRejection::WeaponMismatch);
                }
                if snap.equipped_weapon_durability.is_some_and(|d| d <= 0) {
                    return CastDecision::Rejected(CastRejection::WeaponBroken);
                }
            }
        }
    }

    if snap.mana_cost > 0 {
        if let Some(available) = snap.actor_mana {
            if available < snap.mana_cost {
                return CastDecision::Rejected(CastRejection::InsufficientMana {
                    required: snap.mana_cost,
                    available,
                });
            }
        }
    }
    if snap.life_cost > 0 {
        if let Some(available) = snap.actor_life {
            if available < snap.life_cost {
                return CastDecision::Rejected(CastRejection::InsufficientLife {
                    required: snap.life_cost,
                    available,
                });
            }
        }
    }
    if snap.stamina_cost > 0 {
        if let Some(available) = snap.actor_stamina {
            if available < snap.stamina_cost {
                return CastDecision::Rejected(CastRejection::InsufficientStamina {
                    required: snap.stamina_cost,
                    available,
                });
            }
        }
    }

    let mut normalized_target = snap.target;
    let mut target_mps = snap.target_mps;
    let mut target_alive = snap.target_alive;
    let mut relation_allows_attack = snap.relation_allows_attack;

    // Normalize target mode before relation/range checks (`0x0059819c..0x0059860a`).
    match snap.target_type {
        0 => match normalized_target {
            CastTarget::GroundMps { .. } => {
                if (snap.valid_object & 0x2) != 0 {
                    if let Some(self_id) = snap.actor_dw_id {
                        normalized_target = CastTarget::Entity(self_id);
                        target_mps = Some(snap.actor_mps);
                        target_alive = snap.actor_alive;
                        relation_allows_attack = true;
                    } else {
                        return CastDecision::Rejected(CastRejection::RequiresEntityTarget);
                    }
                } else {
                    return CastDecision::Rejected(CastRejection::RequiresEntityTarget);
                }
            }
            CastTarget::Entity(_) => {
                if (target_mps.is_none() || !target_alive || !relation_allows_attack)
                    && (snap.valid_object & 0x2) != 0
                {
                    if let Some(self_id) = snap.actor_dw_id {
                        normalized_target = CastTarget::Entity(self_id);
                        target_mps = Some(snap.actor_mps);
                        target_alive = snap.actor_alive;
                        relation_allows_attack = true;
                    }
                }
            }
        },
        1 => {
            if let CastTarget::Entity(_) = normalized_target {
                if target_alive {
                    if let Some((tx, ty)) = target_mps {
                        normalized_target = CastTarget::GroundMps { x: tx, y: ty };
                    }
                }
            }
        }
        2 => {
            if let CastTarget::Entity(_) = normalized_target {
                if target_mps.is_some()
                    && target_alive
                    && !relation_allows_attack
                    && (snap.valid_object & 0x2) != 0
                {
                    if let Some(self_id) = snap.actor_dw_id {
                        normalized_target = CastTarget::Entity(self_id);
                        target_mps = Some(snap.actor_mps);
                        relation_allows_attack = true;
                    }
                }
            }
        }
        _ => {}
    }

    let dest = match normalized_target {
        CastTarget::Entity(_) => {
            let Some(pos) = target_mps else {
                return CastDecision::Rejected(CastRejection::TargetNotFound);
            };
            if !target_alive {
                return CastDecision::Rejected(CastRejection::TargetNotFound);
            }
            if !relation_allows_attack {
                return CastDecision::Rejected(CastRejection::DisallowedRelation);
            }
            pos
        }
        CastTarget::GroundMps { x, y } => (x, y),
    };

    let mut distance_mps = mps_distance(snap.actor_mps, dest);
    match normalized_target {
        CastTarget::GroundMps { x, y }
            if distance_mps > snap.max_range_mps && snap.max_range_mps > 0 =>
        {
            let dx = (x - snap.actor_mps.0) as f32;
            let dy = (y - snap.actor_mps.1) as f32;
            let scale = (snap.max_range_mps as f32) / (distance_mps as f32);
            let clamped_x = snap.actor_mps.0 + (dx * scale).trunc() as i32;
            let clamped_y = snap.actor_mps.1 + (dy * scale).trunc() as i32;
            normalized_target = CastTarget::GroundMps {
                x: clamped_x,
                y: clamped_y,
            };
            distance_mps = snap.max_range_mps;
        }
        CastTarget::Entity(_) | CastTarget::GroundMps { .. }
            if distance_mps > snap.max_range_mps =>
        {
            return CastDecision::Rejected(CastRejection::OutOfRange {
                distance_mps,
                max_range_mps: snap.max_range_mps,
            });
        }
        _ => {}
    }

    CastDecision::Admitted(AdmittedCast {
        skill_id: snap.skill_id,
        skill_level: snap.skill_level,
        target: normalized_target,
        distance_mps,
    })
}
