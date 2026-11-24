//! Entity visibility eligibility policy (`0x004efc87..0x004efe39`, `0x004ae060`, `0x004ae130`).
//!
//! Public library API for downstream consumers `TASK-11-06-07` (`nameplate.rs`) and
//! `TASK-11-06-08` (`render_bridge.rs`). Does not duplicate entity state.

use crate::entity::{EntityKey, NpcKind, WorldEntity};
use crate::fsm::NpcDoing;
use crate::team::{CounterpartLookup, TeamMembership};
use crate::world::WorldState;

/// Per-output paint eligibility derived from `CoreDrawGameObj` NPC dispatch (`0x004efc87..0x004efe39`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityVisibility {
    /// Model draw pass (`0x004f7000`, pass flag `0x2`).
    pub model: bool,
    /// Overhead/nameplate pass (`0x004f7680`, pass flag `0x4`).
    pub overhead: bool,
}

impl EntityVisibility {
    pub const HIDDEN: Self = Self {
        model: false,
        overhead: false,
    };
    pub const BOTH: Self = Self {
        model: true,
        overhead: true,
    };
}

/// Outcome of evaluating concealment access (`0x004ae130`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcealmentAccess {
    Visible,
    Hidden,
    Unavailable { reason: &'static str },
}

/// Outcome of evaluating model and overhead paint eligibility (`0x004efc87..0x004efe39`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilityOutcome {
    Decided(EntityVisibility),
    ConservativeUnknown { reason: &'static str },
}

/// Evaluates `KNpc::IsConcealed` (`VA 0x004ae060..0x004ae12e`).
///
/// Recursively follows a live validated master (`[+0xb4]` / `[+0xb8]`), returns `false` on
/// `doing` 5/6 (`0x00497560`), and checks `attr_c1 & 0x2`, `(attr_c1 & 0xc000) == 0x4000`,
/// and `attr_c2 & 0x1`.
#[must_use]
pub fn is_entity_concealed(world: &WorldState, target_key: EntityKey) -> bool {
    let mut current_key = target_key;
    for _ in 0..8 {
        let Some(entity) = world.get(current_key) else {
            return false;
        };
        if let Some(master_key) = entity.master.key {
            if master_key != current_key
                && entity.master.dw_id != 0
                && world
                    .get(master_key)
                    .is_some_and(|m| m.dw_id == entity.master.dw_id)
            {
                current_key = master_key;
                continue;
            }
        }
        return entity_self_concealed(entity);
    }
    world.get(current_key).is_some_and(entity_self_concealed)
}

fn entity_self_concealed(entity: &WorldEntity) -> bool {
    if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
        return false;
    }
    (entity.attr_c1 & 0x0002) != 0
        || (entity.attr_c1 & 0xC000) == 0x4000
        || (entity.attr_c2 & 0x0001) != 0
}

/// Guard helper `VA 0x004ae2b0..0x004ae328`: permits nonzero `mode_val` equality fallback.
#[must_use]
pub fn mode_fallback_allowed(target: &WorldEntity) -> bool {
    (target.attr_c1 & 0x0002) == 0
        && (target.attr_c2 & 0x0001) == 0
        && (target.attr_c1 & 0xC000) == 0x4000
}

/// Evaluates `KNpc::CanSeeHidden` (`VA 0x004ae130..0x004ae26f`) for `(viewer_key, target_key)`.
///
/// Order: null check -> target slot 1 -> self -> target.master == viewer -> viewer.master == target
/// -> target-first team lookup (`0x004ae1a9..0x004ae231`) -> `0x004ae2b0`-guarded nonzero `mode_val`
/// equality (`0x004ae231..0x004ae26a`).
#[must_use]
pub fn can_see_concealed(
    world: &WorldState,
    viewer_key: EntityKey,
    target_key: EntityKey,
) -> ConcealmentAccess {
    let (Some(viewer), Some(target)) = (world.get(viewer_key), world.get(target_key)) else {
        return ConcealmentAccess::Hidden;
    };
    if matches!(world.counterpart_for(target_key), CounterpartLookup::Bound(cp) if cp.slot_index == 1)
    {
        return ConcealmentAccess::Visible;
    }
    if target_key == viewer_key
        || target.master.dw_id == viewer.dw_id
        || viewer.master.dw_id == target.dw_id
    {
        return ConcealmentAccess::Visible;
    }

    // Target-first team lookup (0x004ae1a9..0x004ae231). A resolved target counterpart shadows
    // viewer's counterpart; `Unavailable` cannot prove absence without remote counterpart support.
    let mut team_unavailable: Option<&'static str> = None;
    match world.counterpart_for(target_key) {
        CounterpartLookup::Bound(_) => {
            team_unavailable = Some("non-local target counterpart team roster unavailable");
        }
        CounterpartLookup::Unavailable => {
            team_unavailable = Some(
                "unverified target counterpart provenance for team lookup (TODO(FEAT-11-06-51))",
            );
        }
        CounterpartLookup::VerifiedAbsent => match world.counterpart_for(viewer_key) {
            CounterpartLookup::Bound(cp) if cp.slot_index == 1 => {
                match world.local_team_membership(target.dw_id) {
                    TeamMembership::Member => return ConcealmentAccess::Visible,
                    TeamMembership::NotMember => {}
                    TeamMembership::Unavailable => {
                        team_unavailable = Some("local team roster authority unavailable");
                    }
                }
            }
            CounterpartLookup::Bound(_) => {
                team_unavailable = Some("non-local viewer counterpart team roster unavailable");
            }
            CounterpartLookup::VerifiedAbsent => {}
            CounterpartLookup::Unavailable => {
                team_unavailable =
                    Some("unverified viewer counterpart provenance for team lookup (TODO(FEAT-11-06-51))");
            }
        },
    }

    if mode_fallback_allowed(target) && target.mode_val != 0 && viewer.mode_val == target.mode_val {
        return ConcealmentAccess::Visible;
    }
    if let Some(reason) = team_unavailable {
        ConcealmentAccess::Unavailable { reason }
    } else {
        ConcealmentAccess::Hidden
    }
}

/// Evaluates model and overhead paint eligibility (`VA 0x004efc87..0x004efe39`).
///
/// `0x23` mask `0x1000` (`hidden_by_state_flag`), `min_flags`, `doing_hint`, and `aux_33dc`
/// do not suppress eligibility (claims 10, 17, 20).
#[must_use]
pub fn evaluate_entity_visibility(
    world: &WorldState,
    viewer_key: Option<EntityKey>,
    target_key: EntityKey,
) -> VisibilityOutcome {
    let (Some(viewer_key), Some(target)) = (viewer_key, world.get(target_key)) else {
        return VisibilityOutcome::Decided(EntityVisibility::HIDDEN);
    };
    if world.get(viewer_key).is_none() {
        return VisibilityOutcome::Decided(EntityVisibility::HIDDEN);
    }
    if is_entity_concealed(world, target_key) {
        match can_see_concealed(world, viewer_key, target_key) {
            ConcealmentAccess::Visible => {}
            ConcealmentAccess::Hidden => {
                return VisibilityOutcome::Decided(EntityVisibility::HIDDEN);
            }
            ConcealmentAccess::Unavailable { reason } => {
                return VisibilityOutcome::ConservativeUnknown { reason };
            }
        }
    }
    // Unconditional `attr_c2 & 1` split (VA 0x004efcfa..0x004efd36): local slot 1 emits overhead
    // only (`0x004f7680`); non-local suppresses both passes.
    if (target.attr_c2 & 0x0001) != 0 {
        return match world.counterpart_for(target_key) {
            CounterpartLookup::Bound(cp) if cp.slot_index == 1 => {
                VisibilityOutcome::Decided(EntityVisibility {
                    model: false,
                    overhead: true,
                })
            }
            CounterpartLookup::Bound(_) | CounterpartLookup::VerifiedAbsent => {
                VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
            }
            CounterpartLookup::Unavailable => VisibilityOutcome::ConservativeUnknown {
                reason: "unverified target counterpart for attr_c2 & 1 local-only overhead gate",
            },
        };
    }
    // Normal passes: `0x004efd41` skips overhead (`0x004f7680`) for kind 11 (`0xb`).
    VisibilityOutcome::Decided(EntityVisibility {
        model: true,
        overhead: target.kind != NpcKind::Kind11,
    })
}
