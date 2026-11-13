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
//!   `VA 0x004938dd..0x004938f9` (modeled by the lookup evaluator). Raw `m_Doing` `5`/`6`: `cmd 8`
//!   -> `SetDoing(5)`, `cmd 9` -> `SetDoing(6)` (`VA 0x004a2a60`/`0x004a3f30`);
//!   naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (paint
//!   action `0xa` = `死亡` at `0.0f`/`1.0f`; server sync alive bits clear iff
//!   doing `5`/`6`). Task 11-06-29 renamed these states to `Death`/`Corpse`;
//!   its duration-test migration was completed and reviewed in Task 11-06-30.
//! - either kind raw `6` reaches `VA 0x00493fcb` before any camp/party logic
//!   (`VA 0x004934ff..0x00493517` -> `0x00493fcb`); target doing `5`/`6`
//!   (`IsDoing` at `VA 0x00422660`, `[npc+0xfc] == arg`) returns raw `0x10`
//!   at `VA 0x00493fe7`, otherwise raw `0x40` at `VA 0x00493ff3`.
//! - target kind raw `7` (`Pet`) with non-player viewer (`viewer.kind != 5`)
//!   jumps at `VA 0x00493521..0x0049353e` -> `VA 0x00493ea1`, returning raw
//!   `0x10` when target raw `m_Doing` is `5`/`6` (`VA 0x00493ebd`) and raw
//!   `0x1` otherwise (`VA 0x00493ec9`), before any pet/master, camp, custom-camp
//!   or peace check. (`viewer.kind == 5` jumps at `VA 0x00493545` ->
//!   `VA 0x00494089` to check `+0xb4/+0xb8` master ownership, returning `0x20000`
//!   vs `0x1`, handled by pet/master resolution).
//! - pet/summon/partner substitution (`VA 0x0049354f..0x004938c6`) runs when
//!   viewer or target has kind in `{4, 7, 13, 14}` and reads
//!   `[npc+0xb4]`/`[npc+0xb8]` (`master`: `0x24 +0x72` `master_id`) and
//!   `[npc+0x33e0]`/`[npc+0x33e4]` (`linked`: kind-4 `0x40 +0x11`, kind-14
//!   `0x7e +0x0d`; the `0x24` kind-7 producer also writes these slots),
//!   followed by repeated `self`, `viewer.doing in {5, 6}`, and `kind == 6`
//!   checks (`VA 0x004938cb..0x00493924`) before `Player`-vs-`Player` `camp == 0`.
//!   Kind-4 (`0x40 +0x11`) and kind-14 (`0x7e +0x0d`, skill-gated) are wired.
//! - when both entities are `NpcKind::Player` (`5`), master substitution cannot
//!   alter either kind, so control reaches `VA 0x00493925` directly and reads
//!   `[npc+0xaa]` (`camp`, signed `i8` via `movsx`; `[npc+0xab]` `current_camp`
//!   is never read by `GetRelation`): `viewer.camp == 0` jumps to `0x00493ea1`
//!   (`0x10` if target doing `5`/`6`, else `0x1`), and `viewer.camp != 0 &&
//!   target.camp == 0` jumps to `0x00493f35` (`0x10` if target doing `5`/`6` at
//!   `0x00493f51`, else `0x4` at `0x00493f5d`).
//! - peace bytes (`[npc+0x39a5]`; the direct displacement reads observed are
//!   at `VA 0x00493ee0` and `VA 0x00493eee`; observed direct writes are
//!   zero-initializations at `VA 0x0049bb35`/`0x0049bed9`,
//!   with no direct writes observed in `0x23`/`0x24`/`0x25`/`0x6d`) are consumed solely inside
//!   the conditional block at `VA 0x00493edd`: either byte non-zero returns
//!   raw `0x1` (`VA 0x00493ef9`); otherwise target raw `m_Doing` `5`/`6`
//!   returns `0x20` (`VA 0x00493f1f`) and anything else `0x8` (`VA 0x00493f2b`).
//!   All `32` `jmp 0x493edd` instructions in `GetRelation` sit downstream of
//!   pet/master (`+0xb4/+0xb8/+0x33e0/+0x33e4`), local player
//!   (`0x0048eee0` -> `0x00409ec0`), team (`[pPlayer1+0x5d78]`), custom camp
//!   lookup `0x005b5220(table 0x00a64e8c, [npc+0xb0], [npc+0xb0])` (fed by
//!   `0x004ed4a0`/`0x004ed4e0` and `0x24 +0xc7` `aux_c7`), target
//!   flags `0x40000`/`0x8000000`, PK/duel (`+0x5da0`, `+0x210..+0x212`), or tong
//!   (`+0x264`). `TASK-11-06-34` implements the custom-camp input, the ordered
//!   lookup, result-`4` target-doing gate, target kind-`12` gate, and the
//!   `Player`-viewer vs kind-`0..=4` peace entry as `ConservativeUnknown`;
//!   team/flag/PK/duel/tong continuations stay owned by Task 35
//!   (`TODO(FEAT-11-06-35)`) and conditional peace by Task 36
//!   (`TODO(FEAT-11-06-36)`). Task 05 owns only the completed verified prefix.
//! - base kind lookup (`KNpc::GetRelation`, `VA 0x00493390`) reads
//!   `Table[kind1 * 16 + kind2]` at `VA 0x00493432`
//!   (`shl eax,6; mov eax,[eax+edx*4+0x008f8160]`, file offset `0x4f8160`).
//! - the full function also returns raw `0x4` (`VA 0x00493f5d`/`0x00494025`), `0x8`
//!   (`VA 0x00493f2b`/`0x00494079`), `0x100` (`VA 0x00494057`), `0x200`
//!   (`VA 0x00493f8f`), `0x400` (`VA 0x00493fc1`), `0x2000`
//!   (`VA 0x00494082`), `0x20000` (`VA 0x004940af`), `0x40000`
//!   (`VA 0x004940e0`), `0x80000` (`VA 0x004940e7`), `0x20`
//!   (`VA 0x00493f1f`), `0x1` (`VA 0x00493ec9`/`0x004940b8`/`0x004940d7`) and
//!   fallback `0x1` (`VA 0x004940ee`). Their gameplay naming (Ally/Enemy/Dialoger/peace-mode
//!   and battlefield/PK semantics) is **not** re-derived here and stays an
//!   explicit unknown owned downstream (`TODO(FEAT-11-06-34)`, `TODO(FEAT-11-06-35)`, `TODO(FEAT-11-06-36)`).
//!
//! The historical six-label summary (`SelfEntity = 0x2`, `Dead = 0x10`,
//! `Dialoger = 0x8`, `Ally = 0x20`, `Enemy = 0x4`, `Neutral = 0x1` with a fixed
//! precedence) is superseded: the alive kind-`6` path returns `0x40`, not `0x8`,
//! and other branches also return `0x8`, so numeric overlap cannot establish
//! labels or precedence. This module preserves validated raw returns separately
//! from a conservative display adapter and never invents Ally/Enemy hostility.
//!
//! U-9 (`KNpc+0xf8` mode nibble): `0x25` stores `(flags2 >> 1) & 0xf` there as a
//! WORD (`VA 0x004e4918`). Static disassembly proves `KNpcSet::GetRelation`
//! never reads `[npc+0xf8]` and never calls `0x004ae130`/`0x004ae280`/`0x004ae2b0`.
//! Instead, observed callers first test `0x004ae060` (inferred concealment
//! predicate), then use `0x004ae130` to filter visibility/render/pick/minimap
//! candidates (`0x4efcec`, `0x50fc92`, `0x510a78`, `0x510cf7`, `0x596cbf` via
//! `0x4ae280`, `0x5dd0c0`). `0x004ae2b0` guards only its final mode-equality
//! fallback, after several earlier success returns. U-9 transfers to visibility
//! in `TASK-11-06-06` and omitted from [`RelationContext`].
//!
//! Unmodeled post-prefix inputs (team `+0x5d78`, PK/duel `+0x5da0`/`+0x210..+0x212`,
//! tong `+0x264`, target flags `0x40000`/`0x8000000`, and peace `[+0x39a5]`) map to
//! [`RelationOutcome::ConservativeUnknown`], never fabricated into Ally/Enemy
//! state (`TODO(FEAT-11-06-35)`, `TODO(FEAT-11-06-36)`). Custom-camp per-entity
//! input (`+0xb0`) and the shared ordered-pair lookup are implemented by
//! `TASK-11-06-34`; missing per-entity input stays `ConservativeUnknown` and is
//! never treated as an absent pair.
//! `WorldEntity.current_camp` (`[npc+0xab]`) is never read by `GetRelation`
//! (`TODO(FEAT-11-06-09)` audits any remaining UI consumer).

use std::collections::HashMap;

use crate::entity::{EntityKey, LinkedEntityRef, NpcKind, WorldEntity};

/// Raw `0x2`: self (`nIdx1 == nIdx2`), `VA 0x00493ed3`.
pub const RELATION_RAW_SELF: u32 = 0x2;
/// Raw `0x1`. The word is returned at many binary sites (null pointer
/// `VA 0x004934b1..0x004934bd`, viewer raw `m_Doing` `5`/`6` `VA 0x004940ee`,
/// non-player viewer vs `kind == 7` target `VA 0x00493ec9`, `Player` vs `Player`
/// with `viewer.camp == 0` `VA 0x00493ec9`, peace block `VA 0x00493ef9`,
/// `VA 0x004940b8`/`0x004940d7`). The verified prefix emits it for viewer
/// raw `m_Doing` `5`/`6`, non-player vs alive `kind == 7`, and `Player` vs
/// alive `Player` when `viewer.camp == 0`.
pub const RELATION_RAW_OBSERVED_NEUTRAL: u32 = 0x1;
/// Raw `0x4` at `VA 0x00493f5d` (reached via `VA 0x00493955..0x00493968 ->
/// 0x00493f35` when both are `NpcKind::Player`, `viewer.camp != 0`,
/// `target.camp == 0`, and target raw `m_Doing` is not `5`/`6`). Also returned
/// at `VA 0x00494025`; observed numeric outcome only.
pub const RELATION_RAW_PLAYER_CAMP_ZERO: u32 = 0x4;
/// Raw `0x10`: target raw `m_Doing` `5`/`6` gate. Returned when the target raw
/// `doing` is `5` or `6` at three verified sites: `VA 0x00493fe7`
/// (either-kind-`6` gate at `VA 0x00493fcb`), `VA 0x00493ebd` (non-player
/// viewer vs `Pet`, or viewer-camp-zero Player pair, via `VA 0x00493ea1`), and `VA 0x00493f51`
/// (`Player`-vs-`Player` camp-zero via `VA 0x00493f35`). The binary also
/// returns `0x10` at `VA 0x00494019` and `VA 0x0049404b` (downstream branches,
/// not modelled). Observed numeric outcome only; no gameplay name is claimed.
pub const RELATION_RAW_TARGET_DOING_5_6: u32 = 0x10;
/// Raw `0x40` at `VA 0x00493ff3`: the kind-`6` gate result when the target raw
/// `m_Doing` is not `5`/`6`. Also reached for target kind `12` (`VA 0x00493a7d`
/// -> `0x00493fcb`, not modelled) and returned for any other raw `m_Doing`,
/// including `10` (`NpcDoing::Knockdown`). Supersedes the obsolete kind-`6 = 0x8`
/// claim.
pub const RELATION_RAW_KIND6_GATE_DEFAULT: u32 = 0x40;
/// Raw `0x8` at `VA 0x00494079` (target kind `13` when resolved viewer kind is in `0..=4`).
pub const RELATION_RAW_KIND13_MONSTER_VIEWER: u32 = 0x8;
/// Raw `0x2000` at `VA 0x00494082` (target kind `13` when resolved viewer kind is outside `0..=4`).
pub const RELATION_RAW_KIND13_OTHER_VIEWER: u32 = 0x2000;
/// Raw `0x20000` at `VA 0x004940af` (player/substituted-master viewer vs owned `kind == 7` pet).
pub const RELATION_RAW_PET_OWNER_VIEWER: u32 = 0x20000;
/// Raw `0x40000` at `VA 0x004940e0` (target kind `14` when resolved viewer kind is outside `0..=4`).
pub const RELATION_RAW_KIND14_OTHER_VIEWER: u32 = 0x40000;
/// Raw `0x80000` at `VA 0x004940e7` (kind `4`/`7`/`13`/`14` viewer vs its owning `Player` target).
pub const RELATION_RAW_PET_VIEWING_OWNER: u32 = 0x80000;

/// Authoritative mutable ordered-pair custom-camp lookup (`TASK-11-06-34`).
///
/// Models the binary container behind `table 0x00a64e8c` as observed through
/// `0x005b5220` (query), `0x005b5290` (mutation), `0x004ed4a0` (packet update),
/// `0x00472280` (ordered two-DWORD key construction), and `0x005709d0` /
/// `0x00570a60` (find/end checks):
/// - query builds an ordered key from two 32-bit `[npc+0xb0]` values;
///   either key zero returns literal `1` (`VA 0x005b5229..0x005b523a`);
///   a found entry returns its DWORD at payload `+0x8`
///   (`VA 0x005b527d`: `mov eax,[eax+0x8]`), an absent entry returns literal `1`
///   (`VA 0x005b5284`);
/// - mutation takes `(key1, key2, value: i32)`; an existing entry with signed
///   negative `value` deletes (`VA 0x005b52d2..0x005b52f8` via `0x487c80`),
///   zero/nonnegative overwrites (`VA 0x005b52fa..0x005b5305`); an absent entry
///   with positive `value` inserts (`VA 0x005b530a..0x005b532c` via `0x4871c0`),
///   zero/negative does nothing (`VA 0x005b530a` / `0x005b530e` guards).
///
/// Ordered pairs are asymmetric: `(A,B)` and `(B,A)` are distinct entries.
/// A Rust-absent table entry is distinct from a binary-verified absent pair
/// (which queries as `1`); an unobserved per-entity input (`None`) must never
/// be treated as an absent pair.
///
/// This is the single shared owner: `WorldState` owns one instance, the
/// evaluator borrows it, and packet/world writers mutate it. Never cache pair
/// results on each entity.
#[derive(Debug, Clone, Default)]
pub struct CustomCampTable {
    entries: HashMap<(u32, u32), u32>,
}

impl CustomCampTable {
    /// Empty lookup with no verified entries.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of verified entries (diagnostics only, never a relation outcome).
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no verified entries exist.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Binary-faithful query: either key zero returns `1`; found entry returns
    /// its stored DWORD; absent ordered pair returns `1`.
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

    /// Binary-faithful mutation with signed `value` semantics.
    pub fn update(&mut self, key1: u32, key2: u32, value: i32) {
        use std::collections::hash_map::Entry;
        match self.entries.entry((key1, key2)) {
            Entry::Occupied(mut e) => {
                if value < 0 {
                    e.remove();
                } else {
                    // `value >= 0`: `value as u32` preserves `0..=i32::MAX`.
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

/// Static 16x16 kind relation matrix at `VA 0x008f8160` (file offset `0x4f8160`).
///
/// Independently extracted with:
/// `objdump -s --start-address=0x008f8160 --stop-address=0x008f8560 <canonical exe>`
/// (`256` little-endian `u32`s, `1024` bytes). Values are only `1` (peaceful
/// base interaction) or `8` (hostile base interaction); row `6` (Dialoger) and
/// rows `8..11, 13..15` are all `1`. Rows `0..4` contain `8` only at columns
/// `5`, `7`, `8` and `12`; rows `5`, `7` and `12` contain `8` only at columns
/// `0..4`. All remaining entries are `1`.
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
    /// Raw `0x4`: `Player` viewer (`camp != 0`) vs `Player` target (`camp == 0`), target not doing `5`/`6` (see constant docs for `0x00494025`).
    PlayerTargetCampZero,
    /// Raw `0x40`: kind-6 gate default.
    Kind6GateDefault,
    /// Raw `0x10`: target raw `m_Doing` `5`/`6` gate (`VA 0x00493ebd` via
    /// `0x00493ea1`, `VA 0x00493f51` via `0x00493f35`, `VA 0x00493fe7` via
    /// `0x00493fcb`; see constant docs).
    TargetDoing5Or6,
    /// Any other raw word or an unresolved downstream branch.
    ConservativeUnknown,
}

/// Maps an observed raw word to the conservative display adapter.
///
/// Only the verified prefix words (`0x1`, `0x2`, `0x4`, `0x10`, `0x40`) have named
/// categories. Every other raw word (for example `0x8`, `0x20`, `0x100`,
/// `0x20000`) maps to [`RelationDisplay::ConservativeUnknown`] until its caller
/// is re-derived in a reviewed downstream scope. The base-table values `1` and
/// `8` are not raw words; read them with [`base_relation_value`].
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

/// Explicit relation inputs beyond the stored entity.
///
/// Peace bytes (`[npc+0x39a5]`) have no `WorldEntity` field (and `z_unpacked.exe`
/// has observed direct zero-initializations of `+0x39a5` at `VA 0x0049bb35`/`0x0049bed9`, with zero sync
/// writes in `0x23`/`0x24`/`0x25`/`0x6d`), so they arrive as `Option<bool>`:
/// `Some(true)` proves the byte is set, `Some(false)` proves it is clear, and
/// `None` means unobserved. They are carried for provenance only: `GetRelation`
/// consumes them solely inside `VA 0x00493edd`, whose callers all sit downstream
/// of unmodeled pet-master/custom-camp/team/PK gates (`TODO(FEAT-11-06-36)`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RelationContext {
    /// Provenance only (peace block `VA 0x00493edd`); never consumed here.
    pub viewer_peace: Option<bool>,
    /// Provenance only (peace block `VA 0x00493edd`); never consumed here.
    pub target_peace: Option<bool>,
}

impl RelationContext {
    /// Context with no observed peace bytes.
    #[must_use]
    pub fn without_peace() -> Self {
        Self::default()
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

/// Evaluates the verified prefix with only the supplied viewer and target.
///
/// Use [`crate::world::WorldState::evaluate_relation`] for world-backed master
/// substitution. This wrapper supplies no third-entity lookup: direct identity
/// comparisons and kind-13/14 target exits can still resolve, but a branch that
/// requires looking up a master returns `ConservativeUnknown`.
///
/// Shared evaluator order (see module docs for VAs):
/// 1. missing/stale viewer or target entity resolves to
///    `ConservativeUnknown` (never hostile, never allied; the binary returns
///    `0x1` for null pointers at `VA 0x004934b1..0x004934bd`, the Rust guard is
///    intentionally stricter);
/// 2. same [`EntityKey`] resolves to raw `0x2` (self);
/// 3. viewer raw `m_Doing` `5` or `6` resolves to raw `0x1`
///    (`VA 0x004934d9..0x004934f5`; repeated after successful substitution at
///    `VA 0x004938dd..0x004938f9`);
/// 4. either raw kind `6` resolves through the target doing gate: target raw
///    `m_Doing` `5` or `6` resolves to raw `0x10`, otherwise raw `0x40`;
/// 5. `target.kind == 7` (`NpcKind::Pet`) with non-player viewer (`viewer.kind
///    != 5`) resolves to raw `0x10` (target doing `5`/`6`) or raw `0x1`
///    (`VA 0x00493521..0x0049353e` -> `0x00493ea1`);
/// 6. viewer/target identity resolution, kind-7/13/14 exits, and repeated self,
///    viewer-doing and kind-6 gates run before the player camp checks;
/// 7. both resolved entities `NpcKind::Player` (`5`) with `viewer.camp == 0` (`[+0xaa]`)
///    resolves to raw `0x10` (target doing `5`/`6`) or raw `0x1`
///    (`VA 0x0049393d..0x00493950` -> `0x00493ea1`); with `viewer.camp != 0` and
///    `target.camp == 0` resolves to raw `0x10` (target doing `5`/`6`) or raw
///    `0x4` (`VA 0x00493955..0x00493968` -> `0x00493f35`);
/// 8. `TASK-11-06-34` custom-camp and remaining kind routing (see module docs
///    for VAs):
///    - when a local controller exists, `Task-11-06-35` team/flag predicates at
///      `VA 0x0049396d..0x00493a05` could override; without their inputs the
///      evaluator stays `ConservativeUnknown` instead of skipping them;
///    - target kind `12` resolves through the kind-`6` target-doing gate
///      (`VA 0x00493a7d` -> `0x00493fcb`): target doing `5`/`6` resolves to raw
///      `0x10`, otherwise raw `0x40`;
///    - ordered custom lookup over resolved `custom_camp` inputs
///      (`VA 0x00493a05..0x00493a23`, `0x005b5220`): either `None` resolves to
///      `ConservativeUnknown` (missing is not zero and not an absent pair);
///      `Some(0)` in either side queries as literal `1`; an absent verified
///      pair queries as `1`; result `4` enters the target-doing gate
///      (`VA 0x00493f35`: `0x10` if target doing `5`/`6`, else `0x4`);
///      result `8` enters conditional peace (`VA 0x00493edd`, owned by Task 36);
///      result `1` and other values continue to Task-35 social routing;
///    - `Player`-viewer vs kind `0..=4` target enters conditional peace
///      (`VA 0x00493a58..0x00493a75` -> `0x00493edd`, owned by Task 36);
///    - both-nonzero `Player` camps and all other continuations stay
///      `ConservativeUnknown` for Task 35 (`TODO(FEAT-11-06-35)`) and Task 36
///      (`TODO(FEAT-11-06-36)`). No same-camp/different-camp equality rule was
///      observed (`+0xaa` reads test zero/nonzero only).
///
/// raw m_Doing 5/6: cmd 8 -> SetDoing(5), cmd 9 -> SetDoing(6) (VA 0x004a2a60/0x004a3f30);
/// naming: confirmed Death (`5`) / post-death corpse-or-revive (`6`) (`0xa` = `死亡`);
/// FSM names were aligned by Task 11-06-29; see `NpcDoing::Death`/`Corpse`.
///
/// `ctx.viewer_peace`/`ctx.target_peace` are intentionally unread: the binary
/// reads `[npc+0x39a5]` only inside `VA 0x00493edd` after unmodeled gates
/// (see module docs), so a peace byte can never decide the result here
/// (`TODO(FEAT-11-06-36)`).
///
/// `current_camp` (`[npc+0xab]`) is never read by `KNpcSet::GetRelation` (it
/// reads `camp` `[npc+0xaa]`, applied above for `Player`-vs-`Player` camp-zero
/// gates). Custom-camp branches are implemented by `TASK-11-06-34`; remaining
/// team/PK/peace branches stay conservative unknown (`TODO(FEAT-11-06-35)`,
/// `TODO(FEAT-11-06-36)`).
#[must_use]
pub fn evaluate_verified_prefix(
    viewer: Option<&WorldEntity>,
    target: Option<&WorldEntity>,
    ctx: &RelationContext,
) -> RelationOutcome {
    let empty_table = CustomCampTable::new();
    evaluate_verified_prefix_with_lookup(viewer, target, ctx, |_| None, &empty_table, false)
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

/// Evaluates the verified `KNpcSet::GetRelation` prefix including generation-safe
/// pet/master and linked-entity identity resolution via `lookup`, plus the
/// `TASK-11-06-34` custom-camp and remaining kind routes.
///
/// `custom_table` is the single shared ordered-pair owner; `has_local_controller`
/// preserves `Task-11-06-35` precedence: when `true`, the unmodeled team/flag
/// predicates at `VA 0x0049396d..0x00493a05` could override, so numeric custom
/// conclusions stay `ConservativeUnknown` instead of skipping those predicates.
#[must_use]
pub fn evaluate_verified_prefix_with_lookup<'a, F>(
    viewer: Option<&'a WorldEntity>,
    target: Option<&'a WorldEntity>,
    _ctx: &RelationContext,
    lookup: F,
    custom_table: &CustomCampTable,
    has_local_controller: bool,
) -> RelationOutcome
where
    F: Fn(EntityKey) -> Option<&'a WorldEntity>,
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

    // Viewer `IsDoing(5) || IsDoing(6)` early return: `VA 0x004934d9..0x004934f5`
    // -> `VA 0x004940ee` (`mov eax, 1`). Runs after the self check and before the
    // kind-`6` gate (`VA 0x004934ff`).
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

    // `VA 0x00493521..0x0049353e` -> `VA 0x00493ea1`: `target.kind == 7` (`Pet`)
    // with `viewer.kind != 5` (`Player`) returns `0x10` (target doing 5/6) or `0x1`.
    if target_kind_raw == 7 && viewer_kind_raw != 5 {
        return RelationOutcome::Raw(RelationRaw(if target_doing_5_or_6 {
            RELATION_RAW_TARGET_DOING_5_6
        } else {
            RELATION_RAW_OBSERVED_NEUTRAL
        }));
    }

    // Viewer-side pet/master/linked-entity substitution (`VA 0x0049354f..0x0049381e`).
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
                // `VA 0x004936bd..0x00493760` routes `target == master`, `0..=4`,
                // and `Player` with `camp != 0` to `0x00493edd` / player PK gates.
                if target.key == master.key
                    || (0..=4).contains(&target_kind_raw)
                    || (target_kind_raw == 5 && target.camp != 0)
                {
                    return RelationOutcome::ConservativeUnknown {
                        reason: "beyond verified prefix; camp/master/party/battlefield need downstream scope",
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

    // Target-side substitution and kind 7/13/14 exits (`VA 0x0049381f..0x004938ca`).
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
            // `VA 0x00493885..0x0049389c` -> `VA 0x004940bf`.
            return RelationOutcome::Raw(RelationRaw(
                if (0..=4).contains(&resolved_viewer_kind_raw) {
                    RELATION_RAW_OBSERVED_NEUTRAL
                } else {
                    RELATION_RAW_KIND14_OTHER_VIEWER
                },
            ));
        }
        13 => {
            // `VA 0x0049389d..0x004938b4` -> `VA 0x00494061`.
            return RelationOutcome::Raw(RelationRaw(
                if (0..=4).contains(&resolved_viewer_kind_raw) {
                    RELATION_RAW_KIND13_MONSTER_VIEWER
                } else {
                    RELATION_RAW_KIND13_OTHER_VIEWER
                },
            ));
        }
        7 => {
            // `VA 0x004938b5..0x004938ca` -> `VA 0x00494089`: requires a valid
            // resolved master identity (`+0xb4/+0xb8`). Unresolvable or stale
            // master identities stay `ConservativeUnknown`.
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

    // Post-substitution repeated gates (`VA 0x004938cb..0x00493924`).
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

    // `VA 0x00493925..0x00493968`: `Player` (`5`) vs `Player` (`5`) camp-zero
    // checks using `[npc+0xaa]` (`camp`, signed `i8`), never `[npc+0xab]`.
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

    // `TASK-11-06-34`: preserve `Task-11-06-35` precedence. The team/flag
    // predicates at `VA 0x0049396d..0x00493a05` run before the custom lookup
    // and can route to `0x00493f35` or `0x00493edd`. Without their inputs, a
    // present local controller blocks numeric custom conclusions.
    if has_local_controller {
        return RelationOutcome::ConservativeUnknown {
            reason: "task35 team/flag predicates own precedence when local controller exists",
        };
    }

    // Ordered custom-camp lookup (`VA 0x00493a05..0x00493a23`, `0x005b5220`
    // with `table 0x00a64e8c`). Missing per-entity input is not zero and not
    // an absent pair: `None` stays unknown. `Some(0)` and verified-absent pairs
    // query as literal `1` inside `CustomCampTable::query`.
    let (Some(viewer_custom), Some(target_custom)) =
        (resolved_viewer.custom_camp, resolved_target.custom_camp)
    else {
        return RelationOutcome::ConservativeUnknown {
            reason: "unobserved custom-camp; missing is not zero or an absent pair",
        };
    };
    let lookup_result = custom_table.query(viewer_custom, target_custom);
    // Custom result `4` enters the target-doing gate (`VA 0x00493a26..0x00493a31`
    // -> `0x00493f35`): `0x10` when target doing `5`/`6` (`VA 0x00493f51`),
    // otherwise `0x4` (`VA 0x00493f5d`).
    if lookup_result == 4 {
        return RelationOutcome::Raw(RelationRaw(if resolved_target_doing_5_or_6 {
            RELATION_RAW_TARGET_DOING_5_6
        } else {
            RELATION_RAW_PLAYER_CAMP_ZERO
        }));
    }
    // Custom result `8` enters conditional peace (`VA 0x00493a38..0x00493a43` ->
    // `0x00493edd`), owned by Task 36.
    if lookup_result == 8 {
        return RelationOutcome::ConservativeUnknown {
            reason: "conditional peace block owned by Task-11-06-36",
        };
    }

    // Remaining kind routing after the custom lookup (`VA 0x00493a48..`).
    // Target kind `12` reaches the kind-`6` gate (`VA 0x00493a7d` -> `0x00493fcb`).
    if resolved_target_kind_raw == 12 {
        if resolved_target_doing_5_or_6 {
            return RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6));
        }
        return RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT));
    }
    // `Player`-viewer vs kind `0..=4` target enters conditional peace
    // (`VA 0x00493a58..0x00493a75` -> `0x00493edd`), owned by Task 36.
    if resolved_viewer_kind_raw == 5 && (0..=4).contains(&resolved_target_kind_raw) {
        return RelationOutcome::ConservativeUnknown {
            reason: "conditional peace entry owned by Task-11-06-36",
        };
    }

    RelationOutcome::ConservativeUnknown {
        reason: "beyond Task-34 scope; Task-11-06-35 owns continuation",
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
