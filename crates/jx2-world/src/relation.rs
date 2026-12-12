//! Entity relation evaluation (`KNpcSet::GetRelation`).
//!
//! Evaluates relation outcomes between world entities based on identity,
//! alive/death state, pet/master relationships, camp rules, custom-camp tables,
//! and the base relation matrix.

use std::collections::HashMap;

use crate::entity::{EntityKey, LinkedEntityRef, NpcKind, WorldEntity};
use crate::pk::LocalPkRelationView;
use crate::team::TeamMembership;

/// Raw `0x2`: self relation.
pub const RELATION_RAW_SELF: u32 = 0x2;
/// Raw `0x1`: neutral relation.
pub const RELATION_RAW_OBSERVED_NEUTRAL: u32 = 0x1;
/// Raw `0x4`: player viewer (`camp != 0`) vs player target (`camp == 0`).
pub const RELATION_RAW_PLAYER_CAMP_ZERO: u32 = 0x4;
/// Raw `0x10`: target in death or corpse state (doing 5/6).
pub const RELATION_RAW_TARGET_DOING_5_6: u32 = 0x10;
/// Raw `0x40`: kind-6 (dialoger/neutral) default gate result.
pub const RELATION_RAW_KIND6_GATE_DEFAULT: u32 = 0x40;
/// Raw `0x100`: kind-8 gate default (VA 0x0049402f).
pub const RELATION_RAW_KIND8_GATE_DEFAULT: u32 = 0x100;
/// Raw `0x200`: mode-block gate default (VA `0x00493f67`).
pub const RELATION_RAW_MODE_GATE_200: u32 = 0x200;
/// Raw `0x400`: mode-block gate default (VA `0x00493f99`).
pub const RELATION_RAW_MODE_GATE_400: u32 = 0x400;
/// Raw `0x8`: target kind 13 with monster/NPC viewer.
pub const RELATION_RAW_KIND13_MONSTER_VIEWER: u32 = 0x8;
/// Raw `0x2000`: target kind 13 with other viewer kind.
pub const RELATION_RAW_KIND13_OTHER_VIEWER: u32 = 0x2000;
/// Raw `0x20000`: owner viewer vs owned pet.
pub const RELATION_RAW_PET_OWNER_VIEWER: u32 = 0x20000;
/// Raw `0x40000`: target kind 14 with other viewer kind.
pub const RELATION_RAW_KIND14_OTHER_VIEWER: u32 = 0x40000;
/// Raw `0x80000`: pet/summon viewer vs its owner target.
pub const RELATION_RAW_PET_VIEWING_OWNER: u32 = 0x80000;

/// Mutable ordered-pair custom-camp lookup table.
///
/// Ordered pairs `(A, B)` and `(B, A)` are distinct asymmetric entries.
/// Missing pairs or queries with zero keys default to `1`.
#[derive(Debug, Clone, Default)]
pub struct CustomCampTable {
    entries: HashMap<(u32, u32), u32>,
}

impl CustomCampTable {
    /// Creates an empty custom camp table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of entries in the table.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the table contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Queries the custom camp relation for `(viewer_custom, target_custom)`.
    /// Returns 1 if either key is 0 or the entry is not found.
    #[must_use]
    pub fn query(&self, viewer_custom: u32, target_custom: u32) -> u32 {
        if viewer_custom == 0 || target_custom == 0 {
            return 1;
        }
        self.entries
            .get(&(viewer_custom, target_custom))
            .copied()
            .unwrap_or(1)
    }

    /// Updates custom camp entry. Negative `value` removes the entry,
    /// non-negative updates existing, positive inserts new.
    pub fn update(&mut self, key1: u32, key2: u32, value: i32) {
        use std::collections::hash_map::Entry;
        match self.entries.entry((key1, key2)) {
            Entry::Occupied(mut e) => {
                if value < 0 {
                    e.remove();
                } else {
                    e.insert(value as u32);
                }
            }
            Entry::Vacant(e) => {
                if value > 0 {
                    e.insert(value as u32);
                }
            }
        }
    }
}

/// Static 16x16 base kind relation matrix (1 = peaceful, 8 = hostile).
pub const BASE_RELATION_TABLE: [u32; 256] = [
    // Row 0 (kind 0).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 1 (kind 1).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 2 (kind 2).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 3 (kind 3).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 4 (kind 4).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 5 (player).
    8, 8, 8, 8, 8, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 6 (dialoger).
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 7 (pet).
    8, 8, 8, 8, 8, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 8 (guard).
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 9.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 10.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 11.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 12 (summon).
    8, 8, 8, 8, 8, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 13.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 14.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 15.
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
];

/// Base kind lookup: `Table[viewer * 16 + target]`.
///
/// Returns `None` when either kind has no valid 0..16 matrix index.
#[must_use]
pub fn base_relation_value(viewer: NpcKind, target: NpcKind) -> Option<u32> {
    let row = viewer.relation_index()?;
    let col = target.relation_index()?;
    Some(BASE_RELATION_TABLE[row * 16 + col])
}

/// Preserved raw gameplay-relation value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelationRaw(pub u32);

/// Presentation category for relation outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationDisplay {
    /// Raw `0x2`: self.
    SelfEntity,
    /// Raw `0x1`: observed neutral.
    ObservedNeutral,
    /// Raw `0x4`: player viewer (`camp != 0`) vs player target (`camp == 0`).
    PlayerTargetCampZero,
    /// Raw `0x40`: kind-6 gate default.
    Kind6GateDefault,
    /// Raw `0x10`: target doing 5 or 6 (death or corpse).
    TargetDoing5Or6,
    /// Any other raw word or unresolved branch.
    ConservativeUnknown,
}

/// Maps an observed raw relation value to a display category.
#[must_use]
pub fn display_category_for_raw(raw: u32) -> RelationDisplay {
    match raw {
        RELATION_RAW_SELF => RelationDisplay::SelfEntity,
        RELATION_RAW_OBSERVED_NEUTRAL => RelationDisplay::ObservedNeutral,
        RELATION_RAW_PLAYER_CAMP_ZERO => RelationDisplay::PlayerTargetCampZero,
        RELATION_RAW_KIND6_GATE_DEFAULT => RelationDisplay::Kind6GateDefault,
        RELATION_RAW_TARGET_DOING_5_6 => RelationDisplay::TargetDoing5Or6,
        _ => RelationDisplay::ConservativeUnknown,
    }
}

/// Optional relation context inputs.
///
/// Peace bytes (`viewer_peace`, `target_peace`) are consumed by
/// `evaluate_conditional_peace` (`VA 0x00493edd..0x00493f35`) on verified
/// conditional-peace entries (`TASK-11-06-36`, row 5 `TASK-11-06-52`, row 9
/// `TASK-11-06-60`, and rows 10–11 `TASK-11-06-53`). Absent inputs (`None`) stay
/// conservatively `ConservativeUnknown` (client `KNpc+0x39a5` has no nonzero
/// writer in `z_unpacked.exe`; see `docs/evidence/task-36-peace-byte-writer-trace.md`).
/// `team_shortcut` carries caller `arg3` for the row-3 pre-lookup team shortcut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RelationContext {
    pub viewer_peace: Option<bool>,
    pub target_peace: Option<bool>,
    pub team_shortcut: Option<bool>,
}

impl RelationContext {
    /// Context with no observed peace bytes or `team_shortcut`.
    #[must_use]
    pub fn without_peace() -> Self {
        Self::default()
    }

    /// Sets explicit caller `team_shortcut` (`arg3`) on this context.
    #[must_use]
    pub fn with_team_shortcut(mut self, enabled: bool) -> Self {
        self.team_shortcut = Some(enabled);
        self
    }
}

/// Resolved viewer counterpart and roster membership view (`0x0048eee0` + `0x0055ad90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerCounterpartView {
    Bound {
        slot_index: u32,
        target_membership: TeamMembership,
    },
    VerifiedAbsent,
    Unavailable,
}

/// Result of relation evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationOutcome {
    /// Binary-observed raw return.
    Raw(RelationRaw),
    /// Unresolved input or downstream branch.
    ConservativeUnknown { reason: &'static str },
}

impl RelationOutcome {
    /// Returns the raw word for `Raw`, or `None` for unresolved inputs.
    #[must_use]
    pub fn raw_value(self) -> Option<u32> {
        match self {
            Self::Raw(raw) => Some(raw.0),
            Self::ConservativeUnknown { .. } => None,
        }
    }
}

/// Raw doing value 5 (Death).
const RAW_DOING_5: u8 = 5;
/// Raw doing value 6 (Corpse).
const RAW_DOING_6: u8 = 6;

/// Evaluates the observed conditional peace inputs for `VA 0x00493edd..0x00493f35`.
///
/// Early kind-13 routes (`0x004936c5`, `0x004936e7`) pass original `target_doing_5_or_6`;
/// post-substitution routes (`0x004939fb`, `0x00493a3e`, `0x00493a70`, `0x00493b84`,
/// `0x00493c2d`, `0x00493c68`, `0x00493c8d`, `0x00493cd9`, `0x00493d33`, `0x00493d62`,
/// `0x00493e01`, `0x00493e45`, `0x00493e77`) pass `resolved_target_doing_5_or_6`. Absent
/// inputs stay conservatively unknown.
fn evaluate_conditional_peace(
    viewer_peace: Option<bool>,
    target_peace: Option<bool>,
    target_doing_5_or_6: bool,
) -> RelationOutcome {
    let (Some(viewer_peace), Some(target_peace)) = (viewer_peace, target_peace) else {
        return RelationOutcome::ConservativeUnknown {
            reason: "unobserved conditional peace input",
        };
    };
    RelationOutcome::Raw(RelationRaw(if viewer_peace || target_peace {
        RELATION_RAW_OBSERVED_NEUTRAL
    } else if target_doing_5_or_6 {
        0x20
    } else {
        0x8
    }))
}

/// Evaluates relation between viewer and target entities without world lookup.
///
/// Assumes no player counterpart (`ViewerCounterpartView::VerifiedAbsent`) and
/// unavailable local PK state (`LocalPkRelationView::Unavailable`).
/// Note: `current_camp` is not read by `KNpcSet::GetRelation` (it evaluates `camp`).
/// Verified conditional-peace entries use `evaluate_conditional_peace`; rows
/// 10–12 mode/DWORD routes evaluate `relation_byte_210`, `relation_mode_211`,
/// `relation_submode_212`, and `tong_name_id` conservatively when `None`; early
/// kind-13 player PK branches remain conservative unknown pending `U-50-1`.
#[must_use]
pub fn evaluate_verified_prefix(
    viewer: Option<&WorldEntity>,
    target: Option<&WorldEntity>,
    ctx: &RelationContext,
) -> RelationOutcome {
    let empty_table = CustomCampTable::new();
    evaluate_verified_prefix_with_lookup(
        viewer,
        target,
        ctx,
        |_| None,
        &empty_table,
        |_, _| ViewerCounterpartView::VerifiedAbsent,
        LocalPkRelationView::Unavailable,
    )
}

#[inline]
fn matches_linked_ref(link: LinkedEntityRef, candidate: &WorldEntity) -> bool {
    link.dw_id != 0 && link.dw_id == candidate.dw_id && link.key == Some(candidate.key)
}

#[inline]
fn resolve_linked_ref<'a, F>(link: LinkedEntityRef, lookup: &F) -> Option<&'a WorldEntity>
where
    F: Fn(EntityKey) -> Option<&'a WorldEntity>,
{
    let key = link.key?;
    if link.dw_id == 0 {
        return None;
    }
    let resolved = lookup(key)?;
    (resolved.dw_id == link.dw_id).then_some(resolved)
}

/// Evaluates relation between viewer and target entities, resolving
/// pet/master links, viewer counterpart/team provenance (rows 3–5 and 8),
/// custom camp rules, Row-9 PK predicates (`0x00493aea..0x00493c37`),
/// rows 10–12 ordered mode/DWORD predicates (`0x00493c37..0x00493db9`), and
/// verified conditional-peace entries (`0x00493edd..0x00493f35`).
///
/// Row 3 requires `ctx.team_shortcut == Some(true)`, resolved kinds 5 vs 5, and a
/// bound viewer counterpart (`ViewerCounterpartView::Bound`, any `slot_index`)
/// whose roster hits `resolved_target.dw_id`. Rows 4–5 gate on any
/// `ViewerCounterpartView::Bound` across all resolved kinds and bound slot indices:
/// row 4 (`resolved_target.entity_flags & 0x0004_0000 != 0`) returns `0x4` or `0x10`
/// (`resolved_target_doing_5_or_6`), then row 5 (`0x0800_0000 != 0`) calls
/// `evaluate_conditional_peace` with `resolved_target_doing_5_or_6`;
/// `VerifiedAbsent` or both bits clear falls through to custom-camp. Row 8
/// (post-custom-camp PvP) requires `slot_index == 1` and a verified hit on that
/// counterpart's roster. Row 9 evaluates PK Block A (`viewer` slot `1`, else PK
/// Block B for `target` slot `1`) against `local_pk` and opposite `0x0800_0000`.
/// Rows 10–12 evaluate `relation_mode_211` (`mv`/`mt`), signed `relation_byte_210`
/// (`tt >= 4`), `relation_submode_212` (`sv`/`st`), and `tong_name_id` (`gv`/`gt`)
/// lazily in binary order, returning `ConservativeUnknown` if any required `Option`
/// is `None`. Verified conditional-peace entries call `evaluate_conditional_peace`
/// with original `target_doing_5_or_6` (`0x004936c5`, `0x004936e7`) or
/// `resolved_target_doing_5_or_6` (`0x004939fb`, `0x00493a3e`, `0x00493a70`,
/// `0x00493b84`, `0x00493c2d`, `0x00493c68`, `0x00493c8d`, `0x00493cd9`,
/// `0x00493d33`, `0x00493d62`, `0x00493e01`, `0x00493e45`, `0x00493e77`).
/// Early kind-13 player PK routes remain conservative unknown pending `U-50-1`.
#[must_use]
pub fn evaluate_verified_prefix_with_lookup<'a, F, C>(
    viewer: Option<&'a WorldEntity>,
    target: Option<&'a WorldEntity>,
    ctx: &RelationContext,
    lookup: F,
    custom_table: &CustomCampTable,
    counterpart_view: C,
    local_pk: LocalPkRelationView,
) -> RelationOutcome
where
    F: Fn(EntityKey) -> Option<&'a WorldEntity>,
    C: Fn(&WorldEntity, &WorldEntity) -> ViewerCounterpartView,
{
    let (viewer, target) = match (viewer, target) {
        (Some(viewer), Some(target)) => (viewer, target),
        _ => {
            return RelationOutcome::ConservativeUnknown {
                reason: "missing or stale viewer/target; no hostility fabricated",
            };
        }
    };

    if viewer.key == target.key {
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF));
    }

    // Viewer in death or corpse state returns neutral.
    let viewer_doing_raw = viewer.doing.to_u8();
    if viewer_doing_raw == RAW_DOING_5 || viewer_doing_raw == RAW_DOING_6 {
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL));
    }

    let viewer_kind_raw = viewer.kind.to_raw();
    let target_kind_raw = target.kind.to_raw();
    let target_doing_raw = target.doing.to_u8();
    let target_doing_5_or_6 = target_doing_raw == RAW_DOING_5 || target_doing_raw == RAW_DOING_6;

    if viewer_kind_raw == 6 || target_kind_raw == 6 {
        if target_doing_5_or_6 {
            return RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6));
        }
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT));
    }

    // Non-player viewer vs pet target.
    if target_kind_raw == 7 && viewer_kind_raw != 5 {
        return RelationOutcome::Raw(RelationRaw(if target_doing_5_or_6 {
            RELATION_RAW_TARGET_DOING_5_6
        } else {
            RELATION_RAW_OBSERVED_NEUTRAL
        }));
    }

    // Viewer-side pet/master/linked-entity substitution.
    let mut resolved_viewer = viewer;
    match viewer_kind_raw {
        4 | 14 => {
            if target_kind_raw == 5 && matches_linked_ref(viewer.linked, target) {
                return RelationOutcome::Raw(RelationRaw(RELATION_RAW_PET_VIEWING_OWNER));
            }
            let Some(master) = resolve_linked_ref(viewer.linked, &lookup) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: if viewer.linked.dw_id == 0 {
                        "beyond verified prefix; camp/master/party/battlefield need downstream scope"
                    } else {
                        "missing or stale linked master; no hostility fabricated"
                    },
                };
            };
            resolved_viewer = master;
        }
        13 => {
            let has_flag_40000000 = (viewer.entity_flags & 0x4000_0000) != 0;
            if target_kind_raw == 5
                && !has_flag_40000000
                && matches_linked_ref(viewer.master, target)
            {
                return RelationOutcome::Raw(RelationRaw(RELATION_RAW_PET_VIEWING_OWNER));
            }
            let Some(master) = resolve_linked_ref(viewer.master, &lookup) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: if viewer.master.dw_id == 0 {
                        "beyond verified prefix; camp/master/party/battlefield need downstream scope"
                    } else {
                        "missing or stale pet master; no hostility fabricated"
                    },
                };
            };
            if has_flag_40000000 {
                // Early kind-13 peace routes (VA 0x004936c5, 0x004936e7) run before
                // viewer/target substitution and use original `target_doing_5_or_6`.
                if target.key == master.key || (0..=4).contains(&target_kind_raw) {
                    return evaluate_conditional_peace(
                        ctx.viewer_peace,
                        ctx.target_peace,
                        target_doing_5_or_6,
                    );
                }
                // VA 0x0049375b requires `0x0048eee0` counterparts on both `master` and `target`
                // (`TODO(FEAT-11-06-51)`) plus `0x0053c4b0` primary PK mode (`U-50-1`).
                if target.kind == NpcKind::Unknown || (target_kind_raw == 5 && target.camp != 0) {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "early kind-13 player PK peace route requires PK/counterpart provenance (U-50-1 / U-36-2)",
                    };
                }
            }
            resolved_viewer = master;
        }
        7 => {
            if target_kind_raw == 5 && matches_linked_ref(viewer.master, target) {
                return RelationOutcome::Raw(RelationRaw(RELATION_RAW_PET_VIEWING_OWNER));
            }
            let Some(master) = resolve_linked_ref(viewer.master, &lookup) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: if viewer.master.dw_id == 0 {
                        "beyond verified prefix; camp/master/party/battlefield need downstream scope"
                    } else {
                        "missing or stale pet master; no hostility fabricated"
                    },
                };
            };
            resolved_viewer = master;
        }
        _ => {}
    }

    // Target-side substitution and kind 7/13/14 exits.
    let mut resolved_target = target;
    let resolved_viewer_kind_raw = resolved_viewer.kind.to_raw();
    match target_kind_raw {
        4 => {
            let Some(master) = resolve_linked_ref(target.linked, &lookup) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: if target.linked.dw_id == 0 {
                        "beyond verified prefix; camp/master/party/battlefield need downstream scope"
                    } else {
                        "missing or stale target linked master; no hostility fabricated"
                    },
                };
            };
            resolved_target = master;
        }
        14 => {
            return RelationOutcome::Raw(RelationRaw(
                if (0..=4).contains(&resolved_viewer_kind_raw) {
                    RELATION_RAW_OBSERVED_NEUTRAL
                } else {
                    RELATION_RAW_KIND14_OTHER_VIEWER
                },
            ));
        }
        13 => {
            return RelationOutcome::Raw(RelationRaw(
                if (0..=4).contains(&resolved_viewer_kind_raw) {
                    RELATION_RAW_KIND13_MONSTER_VIEWER
                } else {
                    RELATION_RAW_KIND13_OTHER_VIEWER
                },
            ));
        }
        7 => {
            let Some(_master) = resolve_linked_ref(target.master, &lookup) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: if target.master.dw_id == 0 {
                        "beyond verified prefix; camp/master/party/battlefield need downstream scope"
                    } else {
                        "missing or stale pet master; no hostility fabricated"
                    },
                };
            };
            return RelationOutcome::Raw(RelationRaw(
                if matches_linked_ref(target.master, resolved_viewer) {
                    RELATION_RAW_PET_OWNER_VIEWER
                } else {
                    RELATION_RAW_OBSERVED_NEUTRAL
                },
            ));
        }
        _ => {}
    }

    // Post-substitution repeated gates.
    if resolved_viewer.key == resolved_target.key {
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF));
    }

    let resolved_viewer_doing_raw = resolved_viewer.doing.to_u8();
    if resolved_viewer_doing_raw == RAW_DOING_5 || resolved_viewer_doing_raw == RAW_DOING_6 {
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL));
    }

    let resolved_target_kind_raw = resolved_target.kind.to_raw();
    let resolved_target_doing_raw = resolved_target.doing.to_u8();
    let resolved_target_doing_5_or_6 =
        resolved_target_doing_raw == RAW_DOING_5 || resolved_target_doing_raw == RAW_DOING_6;

    if resolved_viewer_kind_raw == 6 || resolved_target_kind_raw == 6 {
        if resolved_target_doing_5_or_6 {
            return RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6));
        }
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT));
    }

    // Player vs Player camp-zero checks.
    if resolved_viewer_kind_raw == 5 && resolved_target_kind_raw == 5 {
        if resolved_viewer.camp == 0 {
            return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                RELATION_RAW_TARGET_DOING_5_6
            } else {
                RELATION_RAW_OBSERVED_NEUTRAL
            }));
        }
        if resolved_target.camp == 0 {
            return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                RELATION_RAW_TARGET_DOING_5_6
            } else {
                RELATION_RAW_PLAYER_CAMP_ZERO
            }));
        }
    }

    let viewer_counterpart = counterpart_view(resolved_viewer, resolved_target);

    // Row 3 (VA 0x0049396d..0x004939c7 -> 0x00493f35): pre-lookup team shortcut.
    // Requires caller arg3 (`team_shortcut == Some(true)`), resolved kinds 5 vs 5, and a verified
    // viewer counterpart (any slot). Known miss falls through; unavailable arg3/roster stays conservative.
    if resolved_viewer_kind_raw == 5 && resolved_target_kind_raw == 5 {
        match viewer_counterpart {
            ViewerCounterpartView::Bound {
                target_membership, ..
            } => match ctx.team_shortcut {
                Some(true) => match target_membership {
                    TeamMembership::Member => {
                        return RelationOutcome::Raw(RelationRaw(
                            if resolved_target_doing_5_or_6 {
                                RELATION_RAW_TARGET_DOING_5_6
                            } else {
                                RELATION_RAW_PLAYER_CAMP_ZERO
                            },
                        ));
                    }
                    TeamMembership::NotMember => {}
                    TeamMembership::Unavailable => {
                        return RelationOutcome::ConservativeUnknown {
                            reason: "viewer team roster unavailable for row-3 team shortcut",
                        };
                    }
                },
                Some(false) => {}
                None => match target_membership {
                    TeamMembership::NotMember => {}
                    TeamMembership::Member | TeamMembership::Unavailable => {
                        return RelationOutcome::ConservativeUnknown {
                            reason:
                                "caller team_shortcut (arg3) unavailable for row-3 team shortcut",
                        };
                    }
                },
            },
            ViewerCounterpartView::VerifiedAbsent => {}
            ViewerCounterpartView::Unavailable => {
                return RelationOutcome::ConservativeUnknown {
                    reason: "viewer counterpart provenance unavailable before rows 3-5",
                };
            }
        }
    } else if matches!(viewer_counterpart, ViewerCounterpartView::Unavailable) {
        return RelationOutcome::ConservativeUnknown {
            reason: "viewer counterpart provenance unavailable before rows 4-5",
        };
    }

    // Rows 4-5 (VA 0x004939c7..0x00493a05): pre-lookup target flags 0x40000 / 0x8000000.
    // Gated on any verified viewer counterpart (`0x0048eee0 != 0`), across all resolved kinds
    // and bound slot indices. Row 4 (`0x004939de -> 0x00493f35`) takes precedence over
    // row 5 (`0x004939fb -> 0x00493edd`); both bits start verified clear at init (`0x0049c054`)
    // and are written only for non-local targets by `0x25`/`0x6d` (`0x004e498d..0x004e499e`,
    // `0x004e43a9..0x004e43ba`).
    if matches!(viewer_counterpart, ViewerCounterpartView::Bound { .. }) {
        if (resolved_target.entity_flags & 0x0004_0000) != 0 {
            return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                RELATION_RAW_TARGET_DOING_5_6
            } else {
                RELATION_RAW_PLAYER_CAMP_ZERO
            }));
        }
        if (resolved_target.entity_flags & 0x0800_0000) != 0 {
            return evaluate_conditional_peace(
                ctx.viewer_peace,
                ctx.target_peace,
                resolved_target_doing_5_or_6,
            );
        }
    }

    // Ordered custom-camp lookup.
    let (Some(viewer_custom), Some(target_custom)) =
        (resolved_viewer.custom_camp, resolved_target.custom_camp)
    else {
        return RelationOutcome::ConservativeUnknown {
            reason: "unobserved custom-camp; missing is not zero or an absent pair",
        };
    };
    let lookup_result = custom_table.query(viewer_custom, target_custom);
    // VA 0x00493a26 -> 0x00493f35: custom result 4 uses target doing 5/6.
    if lookup_result == 4 {
        return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
            RELATION_RAW_TARGET_DOING_5_6
        } else {
            RELATION_RAW_PLAYER_CAMP_ZERO
        }));
    }
    // Custom result 8 enters conditional peace (VA 0x00493a3e -> 0x00493edd).
    if lookup_result == 8 {
        return evaluate_conditional_peace(
            ctx.viewer_peace,
            ctx.target_peace,
            resolved_target_doing_5_or_6,
        );
    }

    // VA 0x00493a48..0x00493a86: only resolved viewer kind 5 reaches
    // the target-kind-12 gate at 0x00493fcb; other viewers continue the tail.
    if resolved_viewer_kind_raw == 5 && resolved_target_kind_raw == 12 {
        if resolved_target_doing_5_or_6 {
            return RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6));
        }
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT));
    }
    // Player viewer vs monster/NPC target enters conditional peace (VA 0x00493a70 -> 0x00493edd).
    if resolved_viewer_kind_raw == 5 && (0..=4).contains(&resolved_target_kind_raw) {
        return evaluate_conditional_peace(
            ctx.viewer_peace,
            ctx.target_peace,
            resolved_target_doing_5_or_6,
        );
    }

    // Preserve the Rust unknown-kind sentinel before applying the binary's tail gates.
    if resolved_viewer.kind == NpcKind::Unknown || resolved_target.kind == NpcKind::Unknown {
        return RelationOutcome::ConservativeUnknown {
            reason: "unobserved resolved kind; non-player tail requires known kinds",
        };
    }

    // Row 8 (VA 0x00493a90..0x00493aea -> 0x00493ffd): PvP team shortcut (nonzero camps).
    // No arg3 test; requires viewer counterpart in local slot 1 (`[viewer+0xf4] == 1`) and a
    // verified hit on that same counterpart's roster.
    if resolved_viewer_kind_raw == 5 && resolved_target_kind_raw == 5 {
        if let ViewerCounterpartView::Bound {
            slot_index: 1,
            target_membership,
        } = viewer_counterpart
        {
            match target_membership {
                TeamMembership::Member => {
                    return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                        RELATION_RAW_TARGET_DOING_5_6
                    } else {
                        RELATION_RAW_PLAYER_CAMP_ZERO
                    }));
                }
                TeamMembership::NotMember => {}
                TeamMembership::Unavailable => {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "local viewer team roster unavailable for row-8 PvP team check",
                    };
                }
            }
        }
        // Row 9 (VA 0x00493aea..0x00493c37): PK Block A (viewer slot 1) else PK Block B (target slot 1).
        // `0x00493b8e` jumps directly to `0x00493c37` after Block A misses (never enters Block B).
        let viewer_is_slot_1 = matches!(
            viewer_counterpart,
            ViewerCounterpartView::Bound { slot_index: 1, .. }
        );
        if viewer_is_slot_1 {
            let LocalPkRelationView::Authoritative {
                enmity_state,
                enmity_target_id,
                exercise_active,
            } = local_pk
            else {
                return RelationOutcome::ConservativeUnknown {
                    reason: "local PK state unavailable for row-9 block A",
                };
            };
            let pk_id_match = (enmity_state == 2 && enmity_target_id == resolved_target.dw_id)
                || (exercise_active && enmity_target_id == resolved_target.dw_id);
            if pk_id_match || (resolved_target.entity_flags & 0x0800_0000) != 0 {
                return evaluate_conditional_peace(
                    ctx.viewer_peace,
                    ctx.target_peace,
                    resolved_target_doing_5_or_6,
                );
            }
        } else {
            let target_counterpart = counterpart_view(resolved_target, resolved_viewer);
            match target_counterpart {
                ViewerCounterpartView::Unavailable => {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "target counterpart provenance unavailable for row-9 block B",
                    };
                }
                ViewerCounterpartView::Bound { slot_index: 1, .. } => {
                    let LocalPkRelationView::Authoritative {
                        enmity_state,
                        enmity_target_id,
                        exercise_active,
                    } = local_pk
                    else {
                        return RelationOutcome::ConservativeUnknown {
                            reason: "local PK state unavailable for row-9 block B",
                        };
                    };
                    let pk_id_match = (enmity_state == 2
                        && enmity_target_id == resolved_viewer.dw_id)
                        || (exercise_active && enmity_target_id == resolved_viewer.dw_id);
                    if pk_id_match || (resolved_viewer.entity_flags & 0x0800_0000) != 0 {
                        return evaluate_conditional_peace(
                            ctx.viewer_peace,
                            ctx.target_peace,
                            resolved_target_doing_5_or_6,
                        );
                    }
                }
                ViewerCounterpartView::VerifiedAbsent | ViewerCounterpartView::Bound { .. } => {}
            }
        }
        // Rows 10-12 (VA 0x00493c37..0x00493db9): ordered mode/DWORD block on resolved kind-5 pair.
        // Every arm reads `mv` (`+0x211`); remaining fields are checked lazily only when the
        // binary branch actually reads them, so unobserved `None` never fabricates zero.
        let gate_or_doing = |default_raw: u32| {
            RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                RELATION_RAW_TARGET_DOING_5_6
            } else {
                default_raw
            }))
        };
        let peace = || {
            evaluate_conditional_peace(
                ctx.viewer_peace,
                ctx.target_peace,
                resolved_target_doing_5_or_6,
            )
        };
        let Some(mv) = resolved_viewer.relation_mode_211 else {
            return RelationOutcome::ConservativeUnknown {
                reason: "unobserved viewer mode byte (+0x211) for rows 10-12",
            };
        };
        if mv == 1 {
            let (Some(tt), Some(mt)) = (
                resolved_target.relation_byte_210,
                resolved_target.relation_mode_211,
            ) else {
                return RelationOutcome::ConservativeUnknown {
                    reason: "unobserved target +0x210 or +0x211 for row-10 mv==1",
                };
            };
            if tt >= 4 && mt != 1 {
                return peace(); // VA 0x00493c68 (signed tt >= 4)
            }
            if mt == 3 {
                let Some(gv) = resolved_viewer.tong_name_id else {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "unobserved viewer +0x264 for row-10 mv==1, mt==3",
                    };
                };
                return if gv == 0 {
                    peace()
                } else {
                    gate_or_doing(RELATION_RAW_MODE_GATE_200)
                };
            }
            if mt == 2 {
                return peace();
            }
            if mt == 1 {
                let (Some(sv), Some(st)) = (
                    resolved_viewer.relation_submode_212,
                    resolved_target.relation_submode_212,
                ) else {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "unobserved +0x212 submode bytes for row-10 mv==1, mt==1",
                    };
                };
                return if sv != st {
                    peace()
                } else {
                    gate_or_doing(RELATION_RAW_MODE_GATE_400)
                };
            }
            return gate_or_doing(RELATION_RAW_MODE_GATE_200);
        }
        if mv == 2 {
            return peace();
        }
        if mv == 3 {
            let (Some(gv), Some(gt)) = (resolved_viewer.tong_name_id, resolved_target.tong_name_id)
            else {
                return RelationOutcome::ConservativeUnknown {
                    reason: "unobserved +0x264 DWORDs for row-11 mv==3",
                };
            };
            return if gv == gt {
                gate_or_doing(RELATION_RAW_PLAYER_CAMP_ZERO)
            } else {
                peace()
            };
        }
        // Row 12 final arm (VA 0x00493d78..0x00493db9): `mt in {1, 2, 3}` -> 0x1, else -> 0x200.
        let Some(mt) = resolved_target.relation_mode_211 else {
            return RelationOutcome::ConservativeUnknown {
                reason: "unobserved target mode byte (+0x211) for row-12 final arm",
            };
        };
        return gate_or_doing(if matches!(mt, 1..=3) {
            RELATION_RAW_OBSERVED_NEUTRAL
        } else {
            RELATION_RAW_MODE_GATE_200
        });
    }
    // VA 0x00493ddd..0x00493ea1 / 0x0049402f: non-player tail block on resolved kinds.
    match resolved_viewer_kind_raw {
        7 | 12 if (0..=4).contains(&resolved_target_kind_raw) => {
            return evaluate_conditional_peace(
                ctx.viewer_peace,
                ctx.target_peace,
                resolved_target_doing_5_or_6,
            );
        }
        0..=4 if !(0..=4).contains(&resolved_target_kind_raw) => {
            return evaluate_conditional_peace(
                ctx.viewer_peace,
                ctx.target_peace,
                resolved_target_doing_5_or_6,
            );
        }
        7 | 12 | 0..=4 => {}
        _ if resolved_viewer_kind_raw == 8 || resolved_target_kind_raw == 8 => {
            return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
                RELATION_RAW_TARGET_DOING_5_6
            } else {
                RELATION_RAW_KIND8_GATE_DEFAULT
            }));
        }
        _ => {}
    }
    // VA 0x00493ea1: ordinary tail gate (target doing 5/6 -> 0x10, else 0x1).
    RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
        RELATION_RAW_TARGET_DOING_5_6
    } else {
        RELATION_RAW_OBSERVED_NEUTRAL
    }))
}

/// Pairwise missile-collision relation when `viewer` lacks a `ViewerCounterpartView`
/// (`S2C 0x7e`/`0x40`/direct spawn or unbound local player) (`0x005e8cf0..0x005e9484`).
#[must_use]
pub(crate) fn evaluate_missile_pairwise_relation<'a>(
    launcher: Option<&'a WorldEntity>,
    candidate: &'a WorldEntity,
    ctx: &RelationContext,
    resolve_entity: impl Fn(EntityKey) -> Option<&'a WorldEntity>,
    custom_table: &CustomCampTable,
    local_pk_view: LocalPkRelationView,
) -> RelationOutcome {
    evaluate_verified_prefix_with_lookup(
        launcher,
        Some(candidate),
        ctx,
        resolve_entity,
        custom_table,
        |_, _| ViewerCounterpartView::VerifiedAbsent,
        local_pk_view,
    )
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn base_table_has_only_observed_values() {
        assert_eq!(BASE_RELATION_TABLE.len(), 256);
        for value in BASE_RELATION_TABLE {
            assert!(
                value == 1 || value == 8,
                "base table carries only observed 1/8, got {value}"
            );
        }
        let hostile = BASE_RELATION_TABLE.iter().filter(|v| **v == 8).count();
        assert_eq!(hostile, 35, "independently extracted hostile count");
    }

    #[test]
    fn invalid_kinds_have_no_matrix_index() {
        assert_eq!(NpcKind::Unknown.relation_index(), None);
        assert_eq!(NpcKind::Other(16).relation_index(), None);
        assert_eq!(NpcKind::Other(255).relation_index(), None);
        assert_eq!(base_relation_value(NpcKind::Unknown, NpcKind::Player), None);
        assert_eq!(
            base_relation_value(NpcKind::Player, NpcKind::Other(200)),
            None
        );
    }
}
