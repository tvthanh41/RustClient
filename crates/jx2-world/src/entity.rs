use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::player::MoneyCandidate;
use jx2_render::coords::{map_to_mps, MapCellCoord, WorldMpsCoord};
use slotmap::new_key_type;

use crate::action_duration::{
    resolve_action_duration, ActionDurationTable, DurationPreparation, ResolvedActionDuration,
    NPC_DOING_STATE_COUNT,
};
use crate::fsm::{can_change_doing, NpcCommand, NpcDoing};
use crate::movement::dir64_from_delta;
use crate::visual_action::VisualClipMetadata;

new_key_type! {
    /// Generational unique identifier for an entity in the client world simulation.
    pub struct EntityKey;
}

/// NPC category mapped from `Loại hình NPC` column and legacy `KNpc::m_Kind` (`+0x108`).
///
/// Preserves Kingsoft 16x16 relation matrix indices (0..15) as well as arbitrary raw kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcKind {
    CombatNpc,  // 0
    Kind1,      // 1
    Kind2,      // 2 (shipped in npcs.txt)
    MonsterLow, // 3
    Monster,    // 4
    Player,     // 5
    Dialoger,   // 6
    Pet,        // 7
    Guard,      // 8
    Kind9,      // 9
    Kind10,     // 10 (shipped in npcs.txt)
    Kind11,     // 11 (shipped in npcs.txt)
    Kind12,     // 12
    Kind13,     // 13
    Kind14,     // 14 (shipped in npcs.txt)
    Kind15,     // 15
    Other(u8),
    Unknown,
}

impl NpcKind {
    /// Converts a raw integer kind from `npcs.txt` or binary `m_Kind`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::CombatNpc,
            1 => Self::Kind1,
            2 => Self::Kind2,
            3 => Self::MonsterLow,
            4 => Self::Monster,
            5 => Self::Player,
            6 => Self::Dialoger,
            7 => Self::Pet,
            8 => Self::Guard,
            9 => Self::Kind9,
            10 => Self::Kind10,
            11 => Self::Kind11,
            12 => Self::Kind12,
            13 => Self::Kind13,
            14 => Self::Kind14,
            15 => Self::Kind15,
            x if (0..=255).contains(&x) => Self::Other(x as u8),
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::CombatNpc => 0,
            Self::Kind1 => 1,
            Self::Kind2 => 2,
            Self::MonsterLow => 3,
            Self::Monster => 4,
            Self::Player => 5,
            Self::Dialoger => 6,
            Self::Pet => 7,
            Self::Guard => 8,
            Self::Kind9 => 9,
            Self::Kind10 => 10,
            Self::Kind11 => 11,
            Self::Kind12 => 12,
            Self::Kind13 => 13,
            Self::Kind14 => 14,
            Self::Kind15 => 15,
            Self::Other(x) => x as i32,
            Self::Unknown => -1,
        }
    }

    /// Returns the 0..16 index for Kingsoft's `g_RelationTable[kind * 16 + target_kind]` if valid.
    pub fn relation_index(self) -> Option<usize> {
        let raw = self.to_raw();
        if (0..16).contains(&raw) {
            Some(raw as usize)
        } else {
            None
        }
    }
}

/// Five-Elements element series (Ngũ hành) mapped from `Ngũ hành phòng ngự` / `Ngũ hành tấn công`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FiveElementSeries {
    #[default]
    Metal = 0,
    Wood = 1,
    Water = 2,
    Fire = 3,
    Earth = 4,
    Unknown = 0xFF,
}

impl FiveElementSeries {
    /// Converts a raw integer series from `npcs.txt` or binary `m_Series`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::Metal,
            1 => Self::Wood,
            2 => Self::Water,
            3 => Self::Fire,
            4 => Self::Earth,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::Metal => 0,
            Self::Wood => 1,
            Self::Water => 2,
            Self::Fire => 3,
            Self::Earth => 4,
            Self::Unknown => 0xFF,
        }
    }
}

/// Template data loaded from `\settings\npcs.txt` for an NPC archetype.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcTemplate {
    pub template_id: u16,
    pub name: String,
    pub kind: NpcKind,
    /// Defensive five-element series mapped from Col 2 (`Ngũ hành phòng ngự`).
    pub series_def: FiveElementSeries,
    /// Offensive five-element series mapped from Col 3 (`Ngũ hành tấn công`), consumed in FEAT-13 combat calculations.
    pub series_atk: FiveElementSeries,
    pub life_max: u32,
    pub walk_speed: u16,
    pub npc_res_type: String,
    pub replace_res: String,
}

/// Visual equipment state for paperdoll composition (`0x24` offsets `+0x19..+0x3a`,
/// mapped in `z_unpacked.exe` `VA 0x004e32dd..0x004e352d`; item-type semantics deferred in FEAT-11-05A / FEAT-16).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntityEquipment {
    /// Raw appearance/slot words at `+0x19..+0x23` (`0x4a9820`/`0x4a9930`/`0x4a99f0`; slot-to-item mapping deferred).
    pub slots_19_21: [i16; 5],
    /// Packed word at `+0x23` (`bits 0..=10` base, `bits 11..=15` sub-index via `0x49a3c0`).
    pub packed_23: u16,
    /// Appearance parameter at `+0x25` (`0x4eeb60`).
    pub param_25: i16,
    /// Equipment byte at `+0x27` (`0x4a99f0`).
    pub equip_byte_27: u8,
    /// Equipment word at `+0x28` (`0x4e3389 movsx word ptr [eax+0x28] -> 0x4a9820(2)`).
    pub equip_word_28: i16,
    /// Equipment word at `+0x2a` (`0x4a9930(2)`).
    pub equip_word_2a: i16,
    /// Equipment word at `+0x2c` (`0x4a9820(3)`).
    pub equip_word_2c: i16,
    /// Six auxiliary appearance words at `+0x2e..+0x3a` (`0x4e34c7..0x004e352d -> 0x4a9a60`).
    pub extra_slots: [u16; 6],
    pub is_riding: bool,
}

/// Gameplay mirror of the `0x23` `S2C_PlayerNormalSync` tail (`Task-11-05-02`).
///
/// One small struct instead of nine independent public fields; the wire bytes stay owned
/// by `jx2_protocol::player::S2cPlayerNormalSync` (single source of truth) and
/// `WorldSyncHandler::apply_player_fields` copies the decoded values here. No second
/// decode path and no manual byte slicing happens in `jx2-world`.
///
/// Nothing in this struct is applied as gameplay state yet: attribute semantics are
/// unresolved (**U-1**), the money block is a candidate only (**U-6**), and the flags
/// word is global (not entity) state. Every consumer below is a planned hand-off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerNormalSyncMirror {
    /// `0x23` `+0x3f`: raw attribute-2 payload dword the client pushes onto the
    /// `player+0x200` container. Stored raw — semantics unresolved (**U-1**); never
    /// applied as life/mana/currency. `TODO(FEAT-14-ATTRS)`: FEAT-14 attribute container.
    pub attr_2_payload: u32,
    /// `0x23` `+0x43`: raw attribute-3 payload dword (same container, **U-1**).
    /// `TODO(FEAT-14-ATTRS)`: FEAT-14 attribute container.
    pub attr_3_payload: u32,
    /// `0x23` `+0xec`: seven **global** feature booleans (bits 0,1,2,4,5,6,7). This is
    /// global feature state, not `WorldEntity.entity_flags`; it is never OR-ed into the
    /// entity flag set. `TODO(FEAT-11-06A)`: FEAT-11-06 / FEAT-13 hand-off.
    pub feature_flags: u16,
    /// `0x23` `+0xee`: player state word (`[player+0x6660]`,
    /// `VA 0x004e2de9..0x004e2df3`). The client widens it with `movsx` into a
    /// signed dword, so a future consumer must reinterpret this raw `u16` as
    /// `i16 as i32` (values `>= 0x8000` are negative in `[player+0x6660]`).
    /// `TODO(FEAT-11-06A)`: FEAT-11-06 / FEAT-13 hand-off.
    pub player_word_ee: u16,
    /// `0x23` `+0xf0..+0xf9`: candidate currency/container block (`player+0x65f0`).
    /// **Candidate only (U-6)** — no money-specific reader has been proven, so no
    /// production code may present it as currency. `TODO(FEAT-14-ATTRS)`: FEAT-14
    /// currency UI only after U-6 closes.
    pub money_candidate: MoneyCandidate,
    /// `0x23` `+0xf9` stat dword (`KNpc+0x38cc`). `TODO(FEAT-11-06A)`: nameplate; FEAT-14 stat panel.
    pub stat_f9: u32,
    /// `0x23` `+0xfd`/`+0x101`: **net** value of the two sequential writes to the same
    /// slot (`KNpc+0x38d4`) — the client applies both dwords in order, so only the
    /// **later** one (`+0x101`) is observable. The raw `+0xfd` value stays in the
    /// protocol struct for byte-exact round-tripping. `TODO(FEAT-11-06A)`: nameplate;
    /// FEAT-14 stat panel.
    pub stat_d4: u32,
    /// `0x23` `+0x105`/`+0x109`: **net** value of the two sequential writes to the same
    /// slot (`KNpc+0x38d8`) — the later write (`+0x109`) wins. `TODO(FEAT-11-06A)`:
    /// nameplate; FEAT-14 stat panel.
    pub stat_d8: u32,
    /// `0x23` `+0x10d` dword (`KNpc+0x264`); the same slot `0x24` `+0x7a` fills.
    /// `TODO(FEAT-11-06A)`: nameplate tong-name consumer.
    pub tong_name_id: u32,
}

/// Generation-safe link to an owning or linked world entity (`[KNpc+0xb4/+0xb8]`
/// or `[KNpc+0x33e0/+0x33e4]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkedEntityRef {
    /// Server `dw_id` (`u32`); written by `0x24` (`master_id` / `linked_npc_ids[0]`),
    /// `0x40` (`+0x11` for kind 4), and `0x7e` (`+0x0d` for kind 14). `0` means unset.
    pub dw_id: u32,
    /// Resolved generational `EntityKey`; `None` means unresolved at the last
    /// authoritative refresh. Owner removal retains stale `Some(old_key)` so
    /// owner-list late binding cannot silently attach a replacement generation.
    pub key: Option<EntityKey>,
}

/// Client-side simulation state of a world entity (NPC, Player, Monster, Dialoger, etc.).
#[derive(Debug, Clone)]
pub struct WorldEntity {
    pub key: EntityKey,
    pub dw_id: u32,
    pub template_id: u16,
    pub level: u16,
    /// Raw `0x23` `+0x07` sex byte (`KNpc+0xa9`): wire `1 = male`, `2 = female`.
    /// Interpret through `jx2_protocol::player::RoleSex::from_wire`.
    /// `TODO(FEAT-11-06A)`: consumed by the nameplate/pronoun layer.
    pub sex: u8,
    /// Raw `0x23` `+0x08` body-figure selector (`KNpc+0xa8`, `0..3`). Out-of-range
    /// values must be clamped to `0` by the consumer, mirroring the `FUN_00495660`
    /// template-factory default at `VA 0x004956eb`.
    /// `TODO(FEAT-11-06A)`: consumed by the paperdoll/model-selection layer.
    pub figure: u8,
    pub kind: NpcKind,
    pub series: FiveElementSeries,
    pub camp: u8,
    /// `m_CurrentCamp` (`KNpc+0xab`). Written from `0x23`/`0x24` `camp` (`+0xaa`
    /// is what `KNpcSet::GetRelation` actually reads at `VA 0x00493940`/`0x00493958`;
    /// `[npc+0xab]` is never read by `GetRelation`).
    /// `TODO(FEAT-11-06-09)`: verify whether any nameplate/UI site reads `+0xab`.
    pub current_camp: u8,
    pub name: String,
    /// Player title (`KNpc+0x33f4`). **`0x23` carries no title** (review MEDIUM-2,
    /// `Task-11-05-03`): this field is filled only by `0x24` `+0x10b`
    /// (`apply_npc_normal`) and stays empty on a `0x23`-only spawn. `0x23` `+0x8c`
    /// is the *stall* name and must never be copied here.
    /// `TODO(FEAT-11-06A)`: consumed by the nameplate layer.
    pub title: String,
    pub tong_name: String,
    pub tong_title: String,
    /// Stall name (`KNpc+0x1ec`, copied length at `KNpc+0x20c`). Filled by `0x23`
    /// `+0x8c` and by `0x24` `+0xeb` (same buffer).
    /// `TODO(FEAT-11-06A)`: consumed by the Task-11-06 stall/nameplate render.
    pub stall_name: String,
    /// Secondary name (`KNpc+0x2ac` via `FUN_004abc00`). The same `KNpc+0x2ac` slot
    /// is filled by both producers: `0x23` `+0xcc` and `0x24` `+0xcb`.
    /// Client copy semantics (`z_unpacked.exe` `VA 0x004abc07..0x004abc2b`):
    /// `FUN_004abc00` early-returns on a NULL source (no clear), otherwise
    /// `strncpy(dst, src, 32)` then forces `dst[31] = 0` (`npc+0x2cb`), so at most 31
    /// encoded bytes survive; the `0x24` title uses the same idiom
    /// (`strncpy(...,0x20)` then `npc[0x3413] = 0` at `VA 0x004e323b`). Rust
    /// stores the full decoded `String` (the encoder always NUL-terminates at
    /// `field_len - 1`), which is the deliberate wire-faithful choice.
    /// No renderer consumer observed (`Task-11-05-12` L1 probe `2026-11-12`:
    /// five `FUN_004abc00` writers `0x4e2ef8` (`0x23`), `0x4e3a1e` (`0x24`),
    /// `0x4ece09`, `0x4ece71`, `0x50eb8c`; title path `FUN_004f6900` has
    /// direct call sites `0x4e3255`/`0x4edd61`/`0x4edf2f` while `+0x2ac` has no sampled
    /// overhead reader). Explicit unknown **U-7**: `TODO(FEAT-11-06A)` — planned
    /// `Task-11-06` owns the remaining reader probe and must identify a consumer
    /// or explicitly reassign the unknown before any draw claim.
    pub secondary_name: String,
    pub npc_res_type: String,
    pub walk_speed: u16,
    pub run_speed: u16,
    pub jump_speed: u16,
    /// Authoritative health value in FEAT-11: percent (0..=100).
    pub life_percent: u8,
    pub equipment: EntityEquipment,
    /// Facing direction (0..=63), filled by Task-11-03.
    pub dir: u8,
    /// Impulse displacement speed for KnockBack/forced movement.
    pub knockback_speed: u16,
    /// Ground elevation and overhead height offset, filled by Task-11-02/06.
    pub map_z: i32,
    pub stature_offset: i32,
    /// FSM fields filled by Task-11-03.
    pub doing: NpcDoing,
    pub cur_frame: u32,
    /// Frame budget of the current state in 18 TPS simulation ticks.
    ///
    /// Written by [`Self::apply_command`] from
    /// [`Self::resolve_command_duration`] (explicit wire value → prepared
    /// clip metadata → tracked 18-tick fallback). It is the **only** timing
    /// source the FSM steps against; render elapsed time never writes it
    /// (`TASK-11-06-04`).
    pub total_frames: u32,
    /// Immutable clip-derived frame budgets per `NpcDoing`, prepared from
    /// [`VisualClipMetadata`] by [`Self::prepare_action_durations`].
    ///
    /// This is the single source of resource-derived durations; it is never
    /// synchronised with a second clip table. Empty until a composition-layer
    /// preparation call runs (planned `TASK-11-07` constructor/frame
    /// ingestion, `TODO(FEAT-11-06-08)`); an unprepared entity uses the
    /// tracked fallback and counts it in [`Self::duration_fallbacks`].
    pub action_durations: ActionDurationTable,
    /// Diagnostic counter: commands resolved through the tracked
    /// [`crate::fsm::DEFAULT_UNLINKED_ACTION_FRAMES`] fallback because no explicit value
    /// and no verified clip metadata existed. Read through
    /// [`crate::WorldState::duration_fallback_count`]; it never participates
    /// in timing.
    ///
    /// It counts **duration resolution** only, so animation-only states whose
    /// budget the FSM zeroes immediately (for example `Action { doing: Walk }`
    /// from command 5) are counted too: the signal is "this action had no
    /// verified resource timing", not "the FSM stepped against 18 ticks".
    pub duration_fallbacks: u32,
    pub target_mps: Option<(i32, i32)>,
    /// Detailed spatial coordinate inside the world grid (Region, Cell, subcell Q22.10 offset).
    pub spatial: MapCellCoord,
    /// Pool slot index (`0..=14`) of the `KRegion` that currently owns this entity,
    /// or `None` while the entity is detached from every loaded region.
    pub region_slot: Option<usize>,
    pub last_active_tick: Option<u64>,
    /// Raw `KNpc` flag word at `+0x3598`.
    ///
    /// Bit `0x10` forces the `0x25` handler to snap instead of walking
    /// (`VA 0x004e4c7f push 0x10; call 0x422620`). Mirror state filled by later
    /// entity subsystems; treated as `0` until a producer exists.
    pub entity_flags: u32,
    /// `0x23` `+0x3d` bit `0x1000` mirrored from the state-flags word: the client
    /// writes `KNpc+0x3a18 = 1/0` and calls `FUN_004fc9d0(KNpc+0xe64, 1/0)`
    /// (`z_unpacked.exe` `VA 0x0050ac49..0x0050ac8b`, `Task-11-05-13`). No
    /// renderer object exists yet, so the bit is stored as a boolean here.
    ///
    /// **Caveat (`2026-11-12` fix review):** the writer proves only that the field
    /// stores the boolean the renderer receives; it does **not** prove that set
    /// (`1`) means hidden rather than visible. The field name is a hypothesis, not
    /// a measured semantic. `TODO(FEAT-11-06A)`: FEAT-11-06 must verify the polarity
    /// before consuming this field; the same hand-off owns the `0x8`/`0x10`/`0x100`
    /// refresh callbacks (`FUN_004fb1b0`, `FUN_0055bd40`, `FUN_004a0e00`).
    pub hidden_by_state_flag: bool,
    /// Attribute `0xc1` word at `+0x5f8` (read as `entity + 0x5f8`).
    ///
    /// Bit `0x8` forces the `0x25` handler to snap instead of walking
    /// (`VA 0x004e4c96 push 0xc1; ...; and eax,8`).
    pub attr_c1: u16,
    /// Attribute `0xc2` word cleared by the cmd-8 death cast
    /// (`VA 0x004a2d16`; `Task-11-05-06`).
    /// `TODO(FEAT-13-BUFFS)`: consumed by the FEAT-13 status/buff layer.
    pub attr_c2: u16,
    /// Raw `KNpc+0xf0` misc flag word (`FUN_0048ef80`; `VA 0x004a2be0` sets bit 1
    /// via `FUN_0048ef80(npc, 2, 1)`; `Task-11-05-06`).
    /// `TODO(FEAT-13-BUFFS)`: consumed by the FEAT-13 status/buff layer.
    pub misc_flags_f0: u32,
    /// Client-side lifetime in simulation ticks for transient `0x40`
    /// `S2C_NpcSyncWithoutPos` entities: `duration_s * 18`
    /// (`VA 0x004e553d imul edx,edx,0x12` -> `[npc+0x38e0]`).
    pub duration_ticks: u32,
    /// Raw `0x6d` `S2C_NpcMinSync` state flags (`life_percent`/`dir` are applied
    /// separately). `camp_raw` stays unapplied, see `TODO(FEAT-11-05D)`.
    /// Written by the `0x6d` handler; read only by tests so far.
    /// `TODO(FEAT-11-06A)`: consume the `0x6d` flag word in the relation layer.
    pub min_flags: NpcMinFlags,
    /// `m_SubWorldIndex` (`+0x50`). `0x25` skips the whole handler when negative
    /// (`VA 0x004e4903 cmp dword [entity+0x50],0`). The single-subworld
    /// [`crate::WorldState`] model keeps this at `0` for attached entities;
    /// `TODO(FEAT-11-02B)` tracks a real detached (`-1`) producer.
    pub subworld_index: i32,
    /// `0x25` stores `(flags2 >> 1) & 0xf` — the `mode_val` nibble — at `KNpc+0xf8`
    /// (`VA 0x004e4918`, stored as a WORD); wire bit 0 (`flag0`) is transient and
    /// only drives the attr `0xc1` bit `0x2` gate (`VA 0x004e49b9..0x004e49d9`); a
    /// reset path zeroes the word (`VA 0x0049bf56`).
    /// `TODO(FEAT-11-06-06)`: inferred concealment/visibility consumer. Observed
    /// callers test `0x004ae060` before `FUN_004ae130`; `0x004ae2b0` guards only
    /// its final mode-equality fallback, after earlier success returns.
    /// No direct mode read was observed in `KNpcSet::GetRelation`.
    pub mode_val: u8,
    /// `0x25` `doing_hint` (`flags1 >> 12 & 0xf`) and its `val8`
    /// (`flags1 >> 8 & 0xf`) payload. `hint == 2` sets [`Self::entity_flags`]
    /// bit `0x8000` and stores `val8` in [`Self::aux_33dc`]; `hint == 1` applies
    /// `val8` through the unresolved `0x4abb70` attribute (`TODO(FEAT-11-05D)`).
    /// `TODO(FEAT-11-06A)`: consumed by the animation/nameplate layer.
    pub doing_hint: u8,
    pub hint_value: u8,
    /// `[KNpc+0x33dc]`, written by `0x25` when `doing_hint == 2`.
    /// `TODO(FEAT-11-06A)`: consumed by the animation/nameplate layer.
    pub aux_33dc: u32,
    /// Initial `0x24` `state_byte` command id (`0` = none) and its five raw
    /// `command_params` (`+0x43..+0x57`). Kept raw because command-parameter
    /// roles are command-specific (`TODO(FEAT-11-05I)`).
    pub initial_command_id: u8,
    pub initial_command_params: [i32; 5],
    /// Last skill id/level decoded from a `0x26` attack/skill command
    /// (`+0x12` low 16 bits = id, bits `16..23` = level), retained for FEAT-13.
    /// `TODO(FEAT-11-06A)`: consumed by the combat/animation layer.
    pub last_skill_id: u16,
    pub last_skill_level: u8,
    /// `0x23` tail mirror filled by `WorldSyncHandler::apply_player_fields`
    /// (`Task-11-05-02`); `Default` (all zeros) for entities that never received a
    /// `0x23`. The tail is **replaced** on every `0x23`, never accumulated.
    pub player_normal_sync_mirror: PlayerNormalSyncMirror,
    /// Master identity (`[KNpc+0xb8]` `dw_id` + `[KNpc+0xb4]` resolved slot key),
    /// written by `0x24` (`S2cNpcNormalSync`) for `kind == 7` (`Pet`) and
    /// `kind == 13`, and refreshed by accepted `0x7e` (`S2cNpcMedSync`) for a
    /// known kind-7/13 entity (`VA 0x004e58fb..0x004e5955`). Player-only (`kind == 5`)
    /// owner-list packets may fill an unresolved kind-13 dependent's key
    /// (`VA 0x004e3841..0x004e3848`); stale keys are retained.
    pub master: LinkedEntityRef,
    /// Linked-entity identity (`[KNpc+0x33e0]` `dw_id` + `[KNpc+0x33e4]` resolved
    /// slot key), written by `0x24` (`linked_npc_ids[0]`) for `kind == 7`, `0x40`
    /// (`+0x11`) for `kind == 4`, and `0x7e` (`related_id`, `+0x0d`) for new
    /// kind-14 spawns and accepted known-entity updates (including kind 7/13,
    /// where the same reference also refreshes `master`).
    pub linked: LinkedEntityRef,
    /// Authoritative per-entity custom-camp input (`[KNpc+0xb0]`, 32-bit DWORD).
    ///
    /// Written by `0x24` `S2cNpcNormalSync::aux_c7` (`+0xc7`) for every received
    /// value including zero (`VA 0x004e373a..0x004e3740`: `mov edx,[ecx+0xc7]` /
    /// `mov [eax+0xb0],edx`, no nonzero guard), and by the second producer at
    /// `VA 0x004ed4e0..0x004ed54d` (`mov eax,[edx+0x5]` / `mov [ecx+0xb0],eax`,
    /// packet DWORD `+0x5` after entity resolution; opcode dispatch remains a
    /// next probe, see `TODO(FEAT-11-06-34)`).
    /// `None` means unobserved (fresh generation, never received `0x24`);
    /// `Some(0)` is an observed zero sentinel, which the binary lookup treats
    /// as "either key zero -> literal 1" (`VA 0x005b5220..0x005b5228`).
    /// Read by `evaluate_verified_prefix_with_lookup` for the ordered-pair
    /// custom lookup; never confused with `camp` (`+0xaa`) or `current_camp`
    /// (`+0xab`). Remote `0x29` removal drops the field with the entity; a
    /// fresh generation starts `None`. Local-player `0x29` is ignored by
    /// `remove_remote_by_dw_id` and must not clear it. Death/revive alone is
    /// not proof of a reset.
    /// `TODO(FEAT-11-06-34)`: second-producer opcode dispatch + lookup
    /// construction/clear/session lifetime + any additional `+0xb0` writers.
    pub custom_camp: Option<u32>,
}

impl WorldEntity {
    /// Returns the continuous Map Pixel Space (MPS) coordinate derived from `self.spatial`.
    #[inline]
    pub fn mps_pos(&self) -> WorldMpsCoord {
        map_to_mps(&self.spatial)
    }

    /// Prepares deterministic action durations from immutable clip metadata.
    ///
    /// This is the resource-preparation hook the composition layer calls after
    /// loading/validating an entity's real animation resources and **before**
    /// dispatching commands or stepping the FSM. It consumes only
    /// [`VisualClipMetadata`] snapshots (no renderer, no GPU, no clock) and
    /// **replaces** the previous table, so a changed resource identity can
    /// never accumulate stale budgets.
    ///
    /// The argument must be the entity's **complete** clip set: the table is a
    /// full snapshot, so a partial set deliberately leaves every other state
    /// on the tracked fallback (merging would keep budgets from a previous
    /// resource identity, which is the staleness this replacement avoids).
    ///
    /// Semantics: already-running states keep the `total_frames` they started
    /// with; only commands applied after this call use the new budget.
    pub fn prepare_action_durations(
        &mut self,
        clips: &[VisualClipMetadata],
    ) -> DurationPreparation {
        self.action_durations = ActionDurationTable::from_clips(clips);
        let prepared_states = self.action_durations.prepared_states();
        DurationPreparation {
            prepared_states,
            unresolved_states: NPC_DOING_STATE_COUNT.saturating_sub(prepared_states),
        }
    }

    /// Applies the verified duration precedence for one command.
    ///
    /// 1. Explicit u16 wire/command value (`Some`) wins verbatim, including
    ///    command 8/11 `0x36`. Full-width Hurt bypasses this helper in `apply_command`.
    /// 2. Prepared clip metadata for the command's state.
    /// 3. Tracked [`crate::fsm::DEFAULT_UNLINKED_ACTION_FRAMES`] fallback, counted in
    ///    [`Self::duration_fallbacks`] so an unprepared entity is observable
    ///    and never looks resource-derived.
    pub fn resolve_command_duration(
        &mut self,
        doing: NpcDoing,
        explicit: Option<u16>,
    ) -> ResolvedActionDuration {
        let resolved = resolve_action_duration(&self.action_durations, doing, explicit);
        if resolved.is_fallback() {
            self.duration_fallbacks = self.duration_fallbacks.saturating_add(1);
        }
        resolved
    }

    /// Applies an [`NpcCommand`] to this entity, checking [`can_change_doing`] priority guards.
    ///
    /// Returns `true` if the command was accepted, or `false` if rejected by state priority guards.
    pub fn apply_command(&mut self, cmd: NpcCommand) -> bool {
        let target_active = self.target_mps.is_some();
        if !can_change_doing(
            self.doing,
            self.cur_frame,
            self.total_frames,
            target_active,
            &cmd,
        ) {
            return false;
        }

        let cur_mps = self.mps_pos();
        match cmd {
            NpcCommand::None => {
                self.doing = NpcDoing::None;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Action { doing, frames } => {
                self.doing = doing;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                // No `.max(1)` here: an explicit `Some(0)` keeps its previous
                // meaning. Only `None` consults the duration precedence.
                let resolved = self.resolve_command_duration(doing, frames);
                self.total_frames = resolved.frames;
            }
            NpcCommand::Stand => {
                self.doing = NpcDoing::Stand;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Walk {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                } else {
                    self.doing = NpcDoing::Walk;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Run {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                } else {
                    self.doing = NpcDoing::Run;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Jump {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                } else {
                    self.doing = NpcDoing::Jump;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Attack {
                target_x,
                target_y,
                frames,
            } => {
                self.doing = NpcDoing::Attack;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.dir = dir64_from_delta(target_x - cur_mps.x, target_y - cur_mps.y);
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Cast {
                skill_id: _,
                skill_level: _,
                target_x,
                target_y,
                frames,
            } => {
                self.doing = NpcDoing::Cast;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.dir = dir64_from_delta(target_x - cur_mps.x, target_y - cur_mps.y);
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Hurt { frames } => {
                self.doing = NpcDoing::Hurt;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = frames.max(1);
            }
            NpcCommand::Death { frames } => {
                self.doing = NpcDoing::Death;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Corpse { frames } => {
                self.doing = NpcDoing::Corpse;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames;
            }
            NpcCommand::Knockdown { frames } => {
                self.doing = NpcDoing::Knockdown;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Revive { frames } => {
                self.doing = NpcDoing::Revive;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::KnockBack {
                target_mps_x,
                target_mps_y,
                speed,
            } => {
                self.doing = NpcDoing::KnockBack;
                self.target_mps = Some((target_mps_x, target_mps_y));
                self.knockback_speed = speed;
                self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                self.cur_frame = 0;
                self.total_frames = 0;
            }
        }
        true
    }
}
