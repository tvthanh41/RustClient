//! Evidence-based entity relations (`TASK-11-06-05`).
//!
//! Grounded in the canonical `z_unpacked.exe`
//! (`19,681,280` bytes,
//! `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`,
//! private-server repack: not proof of official VNG gameplay rules).
//!
//! Verified control flow in `KNpcSet::GetRelation` (`VA 0x00493450..0x00494100`):
//! - self (`nIdx1 == nIdx2`) returns raw `0x2` at `VA 0x00493ed3`.
//! - viewer raw `m_Doing` `5` or `6` (`IsDoing` at `VA 0x00422660`) returns raw
//!   `0x1` at `VA 0x004940ee` through the gate at `VA 0x004934d9..0x004934f5`;
//!   the same gate repeats after pet/master resolution at
//!   `VA 0x004938dd..0x004938f9` (not modelled). Raw `m_Doing` `5`/`6`: `cmd 8`
//!   -> `SetDoing(5)`, `cmd 9` -> `SetDoing(6)` (`VA 0x004a2a60`/`0x004a3f30`);
//!   naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (paint
//!   action `0xa` = `死亡` at `0.0f`/`1.0f`; server sync alive bits clear iff
//!   doing `5`/`6`). Task 11-06-29 renamed these states to `Death`/`Corpse`;
//!   its remaining duration-test migration is tracked by Task 11-06-30.
//! - either kind raw `6` reaches `VA 0x00493fcb` before any camp/party logic
//!   (`VA 0x004934ff..0x00493517` -> `0x00493fcb`); target doing `5`/`6`
//!   (`IsDoing` at `VA 0x00422660`, `[npc+0xfc] == arg`) returns raw `0x10`
//!   at `VA 0x00493fe7`, otherwise raw `0x40` at `VA 0x00493ff3`.
//! - peace bytes (`[npc+0x39a5]`; the only two loads are the viewer at
//!   `VA 0x00493ee0` and the target at `VA 0x00493eee`) are read only inside the
//!   block at `VA 0x00493edd`: either byte set returns raw `0x1`
//!   (`VA 0x00493ef9`); otherwise target raw `m_Doing` `5`/`6` returns `0x20`
//!   (`VA 0x00493f1f`) and anything else `0x8` (`VA 0x00493f2b`). That block is
//!   entered from 16 conditional jump sites (for example `VA 0x004936c5`,
//!   `0x004939fb`, `0x00493a3e`, `0x00493a70`, `0x00493e01`, `0x00493e45`,
//!   `0x00493e77`) that depend on `0x0048eee0`, the camp lookup
//!   `0x005b5220(table 0x00a64e8c, [npc+0xb0], [npc+0xb0])`, target flags
//!   `0x40000`/`0x8000000` and the `[npc+0xaa]` byte. None of these is modelled,
//!   so the prefix never turns a peace byte into a raw value.
//!   `TODO(FEAT-11-06-05)`.
//! - base kind lookup (`KNpc::GetRelation`, `VA 0x00493390`) reads
//!   `Table[kind1 * 16 + kind2]` at `VA 0x00493432`
//!   (`shl eax,6; mov eax,[eax+edx*4+0x008f8160]`, file offset `0x4f8160`).
//! - the full function also returns raw `0x4` (`VA 0x00494025`), `0x8`
//!   (`VA 0x00493f2b`/`0x00494079`), `0x100` (`VA 0x00494057`), `0x200`
//!   (`VA 0x00493f8f`), `0x400` (`VA 0x00493fc1`), `0x2000`
//!   (`VA 0x00494082`), `0x20000` (`VA 0x004940af`), `0x40000`
//!   (`VA 0x004940e0`), `0x80000` (`VA 0x004940e7`), `0x20`
//!   (`VA 0x00493f1f`), `0x1` (`VA 0x004940b8`/`0x004940d7`) and fallback
//!   `0x1` (`VA 0x004940ee`). Their gameplay naming (Ally/Enemy/Dialoger/peace-mode
//!   and battlefield/PK semantics) is **not** re-derived here and stays an
//!   explicit unknown owned downstream.
//!
//! The historical six-label summary (`SelfEntity = 0x2`, `Dead = 0x10`,
//! `Dialoger = 0x8`, `Ally = 0x20`, `Enemy = 0x4`, `Neutral = 0x1` with a fixed
//! precedence) is superseded: the alive kind-`6` path returns `0x40`, not `0x8`,
//! and other branches also return `0x8`, so numeric overlap cannot establish
//! labels or precedence. This module preserves validated raw returns separately
//! from a conservative display adapter and never invents Ally/Enemy hostility.
//!
//! U-9 (`KNpc+0xf8` mode nibble): `0x25` stores `(flags2 >> 1) & 0xf` there as a
//! WORD (`VA 0x004e4918`); the only observed readers are three WORD loads in the
//! guarded fallback at `VA 0x004ae240..0x004ae26c` inside `FUN_004ae130`
//! (early true returns at `0x4ae153/0x4ae165/0x4ae182/0x4ae19f/0x4ae222`,
//! guard `FUN_004ae2b0` at `0x4ae234`). Its gameplay meaning is unverified, so
//! `mode_val` is carried for provenance but never influences the outcome here.
//! `TODO(FEAT-11-06-05)`: trace `FUN_004ae130` callers and the `0x4ae2b0` guard
//! before any mode consumer is claimed.
//!
//! `current_camp`, pet-master (`+0xb4`/`+0xb8`/`+0x33e0`/`+0x33e4`), peace-mode
//! (`+0x39a5`), party and battlefield inputs have no verified consumer in this
//! prefix. They are carried as explicit unknowns and mapped to a conservative
//! non-hostile outcome, never fabricated into Ally/Enemy state.
//! `TODO(FEAT-11-06-05)`: verify camp/master/peace branches with caller evidence
//! or reassign to a named open downstream task before any gameplay naming.

use crate::entity::{NpcKind, WorldEntity};

/// Raw `0x2`: self (`nIdx1 == nIdx2`), `VA 0x00493ed3`.
pub const RELATION_RAW_SELF: u32 = 0x2;
/// Raw `0x1`. The word is returned at many binary sites (null pointer
/// `VA 0x004934b1..0x004934bd`, viewer raw `m_Doing` `5`/`6` `VA 0x004940ee`,
/// peace block `VA 0x00493ef9`, `VA 0x004940b8`/`0x004940d7`). The verified
/// prefix emits it only for the viewer raw `m_Doing` `5`/`6` gate.
pub const RELATION_RAW_OBSERVED_NEUTRAL: u32 = 0x1;
/// Raw `0x10` at `VA 0x00493fe7`: the kind-`6` gate result when the target raw
/// `m_Doing` is `5` or `6`. The binary returns `0x10` at other sites too
/// (`VA 0x00493f51`, `0x00494019`, `0x0049404b`). Observed numeric outcome only;
/// no gameplay name is claimed.
pub const RELATION_RAW_KIND6_TARGET_DOING_5_6: u32 = 0x10;
/// Raw `0x40` at `VA 0x00493ff3`: the kind-`6` gate result when the target raw
/// `m_Doing` is not `5`/`6`. Also reached for target kind `12` (`VA 0x00493a7d`
/// -> `0x00493fcb`, not modelled) and returned for any other raw `m_Doing`,
/// including `10` (`NpcDoing::Knockdown`). Supersedes the obsolete kind-`6 = 0x8`
/// claim.
pub const RELATION_RAW_KIND6_GATE_DEFAULT: u32 = 0x40;

/// Static 16x16 kind relation matrix at `VA 0x008f8160` (file offset `0x4f8160`).
///
/// Independently extracted with:
/// `objdump -s --start-address=0x008f8160 --stop-address=0x008f8560 <canonical exe>`
/// (`256` little-endian `u32`s, `1024` bytes). Values are only `1` (peaceful
/// base interaction) or `8` (hostile base interaction); row `6` (Dialoger) and
/// rows `8..11, 13..15` are all `1`. Rows `0..4` (monsters), `5` (player),
/// `7` (pet) and `12` (summon) share the hostile `8` columns against kinds
/// `0..4`, `5`, `7`, `8` and `12` per the dumped matrix.
pub const BASE_RELATION_TABLE: [u32; 256] = [
    // Row 0 (kind 0).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 1 (kind 1).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 2 (kind 2).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 3 (kind 3).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 4 (kind 4).
    1, 1, 1, 1, 1, 8, 1, 8, 8, 1, 1, 1, 8, 1, 1, 1, // Row 5 (player).
    8, 8, 8, 8, 8, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // Row 6 (dialoger): strictly peaceful.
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
/// Returns `None` when either kind has no `0..16` matrix index
/// (`NpcKind::Unknown`, `Other(16..=255)` or any stale/raw out-of-range kind).
/// Callers must never clamp, cast or default such kinds into a valid row.
#[must_use]
pub fn base_relation_value(viewer: NpcKind, target: NpcKind) -> Option<u32> {
    let row = viewer.relation_index()?;
    let col = target.relation_index()?;
    Some(BASE_RELATION_TABLE[row * 16 + col])
}

/// Preserved raw gameplay-relation word.
///
/// The inner value is an observed binary return (for example `0x2`, `0x1`,
/// `0x10`, `0x40`). It carries no Ally/Enemy/Dialoger/Dead gameplay name; use
/// [`display_category_for_raw`] for the conservative presentation adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelationRaw(pub u32);

/// Conservative presentation adapter over raw words returned by the verified prefix.
///
/// Variant names describe the observed *condition*, never a gameplay label: the
/// same raw word can come from several binary sites (see the constant docs).
/// `ConservativeUnknown` covers every other raw word, including raw `0x8`, and
/// every unresolved downstream branch. No variant claims combat alliance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationDisplay {
    /// Raw `0x2`: self.
    SelfEntity,
    /// Raw `0x1`: observed neutral word (see `RELATION_RAW_OBSERVED_NEUTRAL`).
    ObservedNeutral,
    /// Raw `0x40`: kind-6 gate default.
    Kind6GateDefault,
    /// Raw `0x10`: kind-6 gate with target raw `m_Doing` `5`/`6`.
    // TODO(FEAT-11-06-31): finish the specified Kind6TargetDoing5Or6 rename.
    Doing5Or6Neutralized,
    /// Any other raw word or an unresolved downstream branch.
    ConservativeUnknown,
}

/// Maps an observed raw word to the conservative display adapter.
///
/// Only the verified prefix words (`0x1`, `0x2`, `0x10`, `0x40`) have named
/// categories. Every other raw word (for example `0x4`, `0x8`, `0x20`, `0x100`,
/// `0x20000`) maps to [`RelationDisplay::ConservativeUnknown`] until its caller
/// is re-derived in a reviewed downstream scope. The base-table values `1` and
/// `8` are not raw words; read them with [`base_relation_value`].
#[must_use]
pub fn display_category_for_raw(raw: u32) -> RelationDisplay {
    match raw {
        RELATION_RAW_SELF => RelationDisplay::SelfEntity,
        RELATION_RAW_OBSERVED_NEUTRAL => RelationDisplay::ObservedNeutral,
        RELATION_RAW_KIND6_GATE_DEFAULT => RelationDisplay::Kind6GateDefault,
        RELATION_RAW_KIND6_TARGET_DOING_5_6 => RelationDisplay::Doing5Or6Neutralized,
        _ => RelationDisplay::ConservativeUnknown,
    }
}

/// Explicit relation inputs beyond the stored entity.
///
/// Peace bytes (`[npc+0x39a5]`) have no `WorldEntity` field, so they arrive as
/// `Option<bool>`: `Some(true)` proves the byte is set, `Some(false)` proves it
/// is clear and `None` means the caller did not observe it. They are carried for
/// provenance only: the binary consumes them solely inside the conditional block
/// at `VA 0x00493edd`, which this prefix does not model, so they never influence
/// the outcome (same status as the mode nibbles). `TODO(FEAT-11-06-05)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelationContext {
    /// Provenance only (peace block `VA 0x00493edd`); never consumed here.
    pub viewer_peace: Option<bool>,
    /// Provenance only (peace block `VA 0x00493edd`); never consumed here.
    pub target_peace: Option<bool>,
    /// Provenance only (U-9); never consumed here.
    pub viewer_mode: u8,
    /// Provenance only (U-9); never consumed here.
    pub target_mode: u8,
}

impl RelationContext {
    /// Context with no observed peace bytes; mode carried for provenance only.
    #[must_use]
    pub fn without_peace(viewer_mode: u8, target_mode: u8) -> Self {
        Self {
            viewer_peace: None,
            target_peace: None,
            viewer_mode,
            target_mode,
        }
    }
}

/// Verified-prefix outcome.
///
/// `Raw` carries a binary-observed return from the re-derived prefix.
/// `ConservativeUnknown` covers missing/stale inputs and every downstream
/// branch (camp/master/party/battlefield) without fabricating hostility or
/// alliance. The `reason` is a static diagnostic anchor, not a gameplay name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationOutcome {
    /// Binary-observed raw return from the verified prefix.
    Raw(RelationRaw),
    /// Unresolved input or downstream branch; must not be treated as hostile.
    ConservativeUnknown {
        /// Static diagnostic anchor for the unresolved path.
        reason: &'static str,
    },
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

/// Raw `m_Doing` value `5` as tested by `KNpc::IsDoing` (`VA 0x00422660`).
/// raw m_Doing 5/6: cmd 8 -> SetDoing(5), cmd 9 -> SetDoing(6) (VA 0x004a2a60/0x004a3f30);
/// naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (`0xa` = `死亡`);
/// FSM names were aligned by Task 11-06-29; see `NpcDoing::Death`/`Corpse`.
const RAW_DOING_5: u8 = 5;
/// Raw `m_Doing` value `6` as tested by `KNpc::IsDoing` (`VA 0x00422660`).
/// raw m_Doing 5/6: cmd 8 -> SetDoing(5), cmd 9 -> SetDoing(6) (VA 0x004a2a60/0x004a3f30);
/// naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (`0xa` = `死亡`);
/// FSM names were aligned by Task 11-06-29; see `NpcDoing::Death`/`Corpse`.
const RAW_DOING_6: u8 = 6;

/// Evaluates only the re-derived verified prefix, in binary order.
///
/// Order (see module docs for VAs):
/// 1. missing/stale viewer or target entity resolves to
///    `ConservativeUnknown` (never hostile, never allied; the binary returns
///    `0x1` for null pointers at `VA 0x004934b1..0x004934bd`, the Rust guard is
///    intentionally stricter);
/// 2. same [`EntityKey`] resolves to raw `0x2` (self);
/// 3. viewer raw `m_Doing` `5` or `6` resolves to raw `0x1`
///    (`VA 0x004934d9..0x004934f5`; duplicate after pet/master resolution at
///    `VA 0x004938dd..0x004938f9` is not modelled);
/// 4. either raw kind `6` resolves through the target doing gate: target raw
///    `m_Doing` `5` or `6` resolves to raw `0x10`, otherwise raw `0x40`;
/// 5. every other input (camp/master/party/battlefield/mode/peace, pet
///    resolution, base-table-as-final-relation) resolves to
///    `ConservativeUnknown`.
///
/// raw m_Doing 5/6: cmd 8 -> SetDoing(5), cmd 9 -> SetDoing(6) (VA 0x004a2a60/0x004a3f30);
/// naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (`0xa` = `死亡`);
/// FSM names were aligned by Task 11-06-29; see `NpcDoing::Death`/`Corpse`.
///
/// `ctx.viewer_peace`/`ctx.target_peace` are intentionally unread: the binary
/// reads the peace byte only inside the conditional block at `VA 0x00493edd`
/// (see module docs), so a peace byte can never decide the result here.
/// `TODO(FEAT-11-06-05)` owns modelling that block.
///
/// `mode_val` and `current_camp` are intentionally unread here: U-9 has only a
/// guarded fallback reader (`VA 0x004ae240..0x004ae26c` inside `FUN_004ae130`
/// behind `FUN_004ae2b0`), and no camp/master/peace consumer is re-derived in
/// this task. `TODO(FEAT-11-06-05)` owns those probes.
#[must_use]
pub fn evaluate_verified_prefix(
    viewer: Option<&WorldEntity>,
    target: Option<&WorldEntity>,
    _ctx: &RelationContext,
) -> RelationOutcome {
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

    // Viewer `IsDoing(5) || IsDoing(6)` early return: `VA 0x004934d9..0x004934f5`
    // -> `VA 0x004940ee` (`mov eax, 1`). Runs after the self check and before the
    // kind-`6` gate (`VA 0x004934ff`). Repeated after pet/master resolution at
    // `VA 0x004938dd..0x004938f9` (not modelled here).
    let viewer_doing_raw = viewer.doing.to_u8();
    if viewer_doing_raw == RAW_DOING_5 || viewer_doing_raw == RAW_DOING_6 {
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL));
    }

    let viewer_is_six = viewer.kind.to_raw() == 6;
    let target_is_six = target.kind.to_raw() == 6;
    if viewer_is_six || target_is_six {
        let doing_raw = target.doing.to_u8();
        if doing_raw == RAW_DOING_5 || doing_raw == RAW_DOING_6 {
            return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_TARGET_DOING_5_6));
        }
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT));
    }

    RelationOutcome::ConservativeUnknown {
        reason: "beyond verified prefix; camp/master/party/battlefield need downstream scope",
    }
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
