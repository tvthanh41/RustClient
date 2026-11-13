//! World entity network synchronization (`0x22..0x2a`, `0x40`, `0x6d`, `0x7e`).
//!
//! Consumes the typed [`ServerPacket`]s decoded by `jx2-protocol` (Task-11-04) and
//! mutates [`WorldState`]/`KSubWorld`. Every behaviour below is grounded in the
//! Kingsoft 2021 client handlers (`z_unpacked.exe`) and the server packers
//! (`SO2GameSvrD_unpacked.bin`); the evidence is collected in
//! `docs/tasks/FEAT-11/RE-FINDINGS.md` §3 and summarized per handler here.
//!
//! Deliberate deviations from the original client are marked with `Deviation:`.

use std::collections::HashMap;

use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    initial_doing_from_state_byte, C2sNpcRequest, NpcMinFlags, NpcNormalEquipRaw,
    S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos, S2cSyncWorld,
};
use jx2_protocol::player::{RoleSex, S2cPlayerNormalSync};
use jx2_render::coords::{mps_to_map, WorldMpsCoord};

use crate::entity::{
    EntityEquipment, EntityKey, FiveElementSeries, LinkedEntityRef, NpcKind,
    PlayerNormalSyncMirror, WorldEntity,
};
use crate::error::WorldError;
use crate::fsm::{NpcCommand, NpcDoing};
use crate::movement::dir64_from_delta;
use crate::world::WorldState;

/// Design cooldown between two unknown-entity recovery requests for the same ID.
///
/// TODO(FEAT-11-05D): the client throttles through a timestamp cache
/// (`0xA64E4C` / `[+0x36d2d0]`), not through a proven `18`-tick interval; this constant is a
/// deliberate design approximation.
pub const REQUEST_COOLDOWN_TICKS: u64 = 18;

/// Maximum local entity count at which the client still issues `0x26` sub-opcode `0`
/// recovery requests (`cmp eax, 0xfe` at `VA 0x004e5011`).
pub const MAX_REQUESTED_ENTITY_COUNT: usize = 254;

/// Simulation ticks per second used by `0x40` `duration_s * 18`
/// (`VA 0x004e553d imul edx,edx,0x12`).
pub const TICKS_PER_SECOND: u32 = 18;

/// Buff ids removed by the cmd-8 death cast when `level > 0`
/// (`VA 0x004a2d51..0x004a2e72`). FEAT-13 owns the buff container.
/// `TODO(FEAT-13-BUFFS)`: consume in the FEAT-13 status/buff layer.
pub const DEATH_PURGE_BUFF_ID_RANGES: [(u16, u16); 2] = [(0x96, 0x9a), (0x9b, 0xa3)];

/// `m_CurrentCamp` lookup indexed by `m_Camp` (`FUN_00495fc0` at `VA 0x00495fc0`,
/// table at `VA 0x00873134`, 33 bytes, out-of-range camp -> `0`).
const CURRENT_CAMP_TABLE: [u8; 33] = [
    0x00, 0x01, 0x01, 0x01, 0x01, 0x05, 0x05, 0x03, 0x03, 0x03, 0x04, 0x04, 0x04, 0x02, 0x02, 0x02,
    0x06, 0x06, 0x06, 0x07, 0x07, 0x07, 0x08, 0x08, 0x09, 0x09, 0x09, 0x09, 0x0a, 0x0a, 0x0a, 0x05,
    0x08,
];

/// Maps `m_Camp` to `m_CurrentCamp`; values outside `0..=0x20` map to `0`.
#[must_use]
pub fn current_camp_from_camp(camp: u8) -> u8 {
    CURRENT_CAMP_TABLE
        .get(usize::from(camp))
        .copied()
        .unwrap_or(0)
}

/// Maps a `SendCommand` command id to the `NpcDoing` state its dispatch handler sets.
///
/// Verified against the dispatcher `switch` at `VA 0x0049f6b0` and each handler's
/// `FUN_0049d090(n)` (SetDoing) call:
/// - `1` -> `0` (`FUN_004a25f0`), `2`/`0x12`/`0x18` -> `1` (`FUN_004a2650`),
/// - `3`/`0x19` -> `7` (`FUN_004a2f00`), `5` -> `2`, `6` -> `3`, `7` -> `4`
///   (`FUN_004a5720`/`0x4a5790`/`0x4a57e0`),
/// - `8` -> `5` (`FUN_004a2a60`), `9` -> `6` (`FUN_004a3f30`), `10` -> `9`
///   (`FUN_004a3ff0`), `11` -> `10` (`FUN_004a4040`), `14` -> `13`
///   (`FUN_004a40f0`),
/// - `15` -> `17` (`FUN_004a4840`), `17` -> `19` (`FUN_004a4e30`),
///   `19`/`0x13` -> `20` (`FUN_004a4f50`), `20` -> `21` (`FUN_004a5610`),
///   `21` -> `22` (`FUN_004a53a0`), `22` -> `23` (`FUN_004a53d0`),
///   `23` -> `24` (`FUN_004a54b0`), `26` -> `25` (`FUN_004a4990`),
///   `27` -> `28` (`FUN_004a4d20`), `29` -> `26` (`FUN_004a48e0`),
///   `30` -> `27` (`FUN_004acdd0`).
/// - `4` sets no doing; `0x0c`/`0x0d`/`0x10`/`0x1c` reach the default `1` handler.
///
/// `SendCommand` ids are **not** `NpcDoing` discriminants (`TODO(FEAT-11-05I)`).
#[must_use]
pub fn doing_from_command_id(command_id: u32) -> Option<NpcDoing> {
    let doing = match command_id {
        1 => NpcDoing::None,
        2 | 0x12 | 0x18 => NpcDoing::Stand,
        3 | 0x19 => NpcDoing::Attack,
        5 => NpcDoing::Walk,
        6 => NpcDoing::Run,
        7 => NpcDoing::Jump,
        8 => NpcDoing::Death,
        9 => NpcDoing::Corpse,
        10 => NpcDoing::Hurt,
        11 => NpcDoing::Knockdown,
        0x0e => NpcDoing::SpecialSkill,
        0x0f => NpcDoing::RunAttack,
        0x11 => NpcDoing::JumpAttack,
        0x13 => NpcDoing::Revive,
        0x14 => NpcDoing::Stall,
        0x15 => NpcDoing::MovePos,
        0x16 => NpcDoing::KnockBack,
        0x17 => NpcDoing::Drag,
        0x1a => NpcDoing::Special4,
        0x1b => NpcDoing::Pet,
        0x1d => NpcDoing::None2,
        0x1e => NpcDoing::RunAttackMagic,
        // Dispatch default (`FUN_004a25f0`) -> SetDoing(0).
        0x0c | 0x0d | 0x10 | 0x1c => NpcDoing::None,
        _ => return None,
    };
    Some(doing)
}

/// Sets or clears `mask` in a raw entity flag word (mirrors `FUN_0049bc70(mask, value)`).
fn set_flag(bits: &mut u32, mask: u32, enabled: bool) {
    if enabled {
        *bits |= mask;
    } else {
        *bits &= !mask;
    }
}

/// Applies the three entity flags shared by `0x25` and `0x6d`:
/// `0x0020_0000`, `0x0800_0000`, `0x0004_0000`.
///
/// `0x25` sources them from `flags1` bits 6/5/7
/// (`VA 0x004e48a6..0x004e48da`, applied at `VA 0x004e4970..0x004e4996`);
/// `0x6d` sources them from `NpcMinFlags.flag2` (non-zero), `bit29`, `bit30`
/// (`VA 0x004e438c..0x004e43b2`). `FUN_0049bc70` is boolean: a zero value
/// clears the mask, a non-zero value sets it.
fn apply_pos_min_flag_trio(
    entity: &mut WorldEntity,
    flag_200000: bool,
    flag_8000000: bool,
    flag_40000: bool,
) {
    set_flag(&mut entity.entity_flags, 0x0020_0000, flag_200000);
    set_flag(&mut entity.entity_flags, 0x0800_0000, flag_8000000);
    set_flag(&mut entity.entity_flags, 0x0004_0000, flag_40000);
}

/// Resets an entity to the client's `OnStand` (`FUN_004a25f0`) direct state.
///
/// The client calls `OnStand` directly (not through `SendCommand`), so this
/// bypasses the [`NpcCommand`] priority guards on purpose. Used by the cmd-8
/// detached entry gate (`VA 0x004a2a75..0x004a2a88`).
fn reset_to_on_stand(entity: &mut WorldEntity) {
    entity.doing = NpcDoing::None;
    entity.target_mps = None;
    entity.knockback_speed = 0;
    entity.cur_frame = 0;
    entity.total_frames = 0;
}

/// Shared cmd-8 death-cast body for `0x26` id `8` and `0x2a` (`Task-11-05-06`).
///
/// Models `FUN_004a2a60` (`VA 0x004a2a60..0x004a2ef2`):
/// `life = 1`, `attr_c1 = 0`, `attr_c2 = 0` (`VA 0x004a2d16`),
/// `map_z = 0` (`VA 0x004a2cda`, `[KNpc+0x64]`),
/// `[KNpc+0xf0] |= 2` (`VA 0x004a2be0`), `entity_flags |= 0x80`
/// (`VA 0x004a2beb`), doing `Skill`, frames `0x36` (`VA 0x004a2e77..0x004a2e87`).
/// `dir` is preserved. Deferred (tracked, not invented): the buff purge
/// (`DEATH_PURGE_BUFF_ID_RANGES`, `TODO(FEAT-13-BUFFS)`), the misc clears
/// (`+0xbb4..+0xc20`, `memset(+0xc24)`, `TODO(FEAT-13-BUFFS)`), the helpers
/// `0x53a9a0`/`0x4aa8a0`/`0x4aa660` (`TODO(FEAT-11-05-06)` for U-5) and the
/// kind-4 hook `0x4ac030` (`TODO(FEAT-13-BUFFS)`).
fn apply_cmd8_death_cast(entity: &mut WorldEntity) {
    entity.life_percent = 1;
    entity.attr_c1 = 0;
    entity.attr_c2 = 0;
    entity.map_z = 0;
    entity.misc_flags_f0 |= 2;
    entity.entity_flags |= 0x80;
}

/// The `0x26` handler only forwards these command ids for the local player
/// (`VA 0x004e5118..0x004e51db`); every other id is ignored for `IsLocalPlayer()`.
#[must_use]
pub fn local_player_accepts_command(command_id: u8) -> bool {
    matches!(
        command_id,
        0x01 | 0x05
            | 0x06
            | 0x07
            | 0x0a
            | 0x0b
            | 0x0e
            | 0x11
            | 0x12
            | 0x15
            | 0x16
            | 0x17
            | 0x18
            | 0x19
    )
}

/// Counters describing how many entity-sync packets were applied.
#[derive(Debug, Default, Clone, Copy)]
pub struct SyncStats {
    pub spawned: u64,
    pub removed: u64,
    pub updated: u64,
    pub unknown_requests: u64,
    pub dropped_unknown_requests: u64,
    /// `0x26` command ids the client ignores for `IsLocalPlayer()`.
    pub filtered_local_commands: u64,
    /// `0x26`/`0x27`/`0x40` sub-values that are decoded but intentionally not applied.
    pub unhandled_subcommands: u64,
    /// `0x25` packets for player-kind entities whose `flags1` bit 3 was left
    /// unapplied (`VA 0x004e4858..0x004e486c`, consumed at
    /// `VA 0x004e4f3a..0x004e4ff0`). Counts every player-kind `0x25` (set and
    /// clear alike) as packet-level diagnostics while U-8 is open; no
    /// transition is tracked.
    /// `TODO(FEAT-11-06A)`: Task-11-06 owns the U-8 probe and state consumer.
    pub unapplied_player_state_bit3: u64,
    /// `0x6d` packets for player-kind entities whose `bit28` was left
    /// unapplied (`VA 0x004e4328..0x004e4334`, consumed at
    /// `VA 0x004e4626..0x004e46dc`). Counts every player-kind `0x6d` (set and
    /// clear alike, local players included) as packet-level diagnostics while
    /// U-8 is open; no transition is tracked. Shares the reporting policy with
    /// `unapplied_player_state_bit3` (`0x25` bit 3): one counter per opcode so
    /// the interleaved seam test can attribute each path separately.
    /// `TODO(FEAT-11-05-18)`: implemented here; `TODO(FEAT-11-06A)`: Task-11-06
    /// owns the U-8 probe and state consumer.
    pub unapplied_player_state_bit28: u64,
    /// `0x23` packets whose `+0x07` sex byte is neither `0` nor a wire value
    /// (`1`/`2`; `RoleSex::from_wire` returns `None`). Counted once per packet
    /// at the top of `on_player_normal_sync`, so the first (spawn) and later
    /// (update) packets behave identically (Task-11-05-08 F1).
    pub anomalous_sex: u64,
}

/// Applies decoded S2C entity-sync packets to a [`WorldState`].
pub struct WorldSyncHandler {
    pending_requests: Vec<C2sNpcRequest>,
    request_cooldowns: HashMap<u32, u64>,
    pub stats: SyncStats,
}

impl Default for WorldSyncHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldSyncHandler {
    #[must_use]
    pub fn new() -> Self {
        Self {
            pending_requests: Vec::new(),
            request_cooldowns: HashMap::new(),
            stats: SyncStats::default(),
        }
    }

    /// Applies one decoded server packet. `current_tick` is the world simulation tick used for
    /// the per-ID recovery-request cooldown.
    pub fn handle_packet(
        &mut self,
        world: &mut WorldState,
        packet: &ServerPacket,
        current_tick: u64,
    ) {
        match packet {
            ServerPacket::SyncWorld(p) => self.on_sync_world(world, p),
            ServerPacket::PlayerNormalSync(p) => self.on_player_normal_sync(world, p),
            ServerPacket::NpcNormalSync(p) => self.on_npc_normal_sync(world, p),
            ServerPacket::NpcPosMinSync(p) => self.on_npc_pos_min_sync(world, p, current_tick),
            ServerPacket::NpcMinSync(p) => self.on_npc_min_sync(world, p, current_tick),
            ServerPacket::NpcMedSync(p) => self.on_npc_med_sync(world, p),
            ServerPacket::NpcSyncWithoutPos(p) => self.on_npc_sync_without_pos(world, p),
            ServerPacket::NpcSecondarySync(p) => self.on_npc_secondary_sync(world, p),
            ServerPacket::NpcCommandSync(p) => self.on_npc_command_sync(world, p),
            ServerPacket::NpcRemoveSync(p) => self.on_npc_remove_sync(world, p),
            ServerPacket::NpcDeathSync(p) => self.on_npc_death_sync(world, p),
            _ => {}
        }
    }

    /// Returns and clears the queued `C2S 0x26` sub-opcode `0` recovery requests.
    pub fn drain_outbound_requests(&mut self) -> Vec<C2sNpcRequest> {
        std::mem::take(&mut self.pending_requests)
    }

    /// `0x22` `S2C_SyncWorld` (`VA 0x004e2830`): `FUN_00494430` removes every NPC first,
    /// then `LoadMap` (`0x005541f0`) switches the map, then the weather is stored.
    fn on_sync_world(&mut self, world: &mut WorldState, p: &S2cSyncWorld) {
        world.sync_world(p.subworld_id, p.region_id, p.weather);
    }

    /// `0x23` `S2C_PlayerNormalSync` (`VA 0x004e2a90`): creates/binds the singleton local
    /// `Player` and applies the login position. When **both** `+0x35`/`+0x39` dwords are
    /// non-negative the client calls `FUN_0050f6f0` with the `method` from the manager
    /// vtable (`VA 0x004e2e70..0x004e2eb1`): the gate selects the applier — a matching
    /// `method == [npc+0x4c]` teleports via `FUN_0050f2e0` (`SetMpsPos`,
    /// `VA 0x0050f7c8..0x0050f7de`), otherwise the `0x50f805..0x50fafc` walk branch
    /// positions through the same `FUN_00553840` conversion — so **both branches
    /// position the entity** (`Task-11-05-14` L-1). The Rust handler teleports
    /// unconditionally through `WorldState::set_entity_mps_pos` (`Task-11-05-04`);
    /// `FUN_00553840` converts with `x >> 9` / `y >> 10`, so they are **MPS pixel
    /// coordinates**, not cell indices. A negative axis skips the position write
    /// entirely (client `jl` per axis): a fresh spawn stays at the default
    /// `MapCellCoord`, while a duplicate keeps its previous position
    /// (`player_normal_sync_negative_update_keeps_previous_position`).
    ///
    /// The identity header carries three distinct bytes (`sex`/`figure`/`level`); **no
    /// five-element series is transmitted by `0x23`**, so `series` is never derived here
    /// (review HIGH-1): it stays `Unknown` on a `0x23`-only spawn and keeps whatever value
    /// an earlier `0x24` packet set.
    ///
    /// The string blocks are `+0x8c` **stall name** (`KNpc+0x1ec`), `+0xac` display
    /// name (`KNpc+0x84`) and `+0xcc` **secondary name** (`KNpc+0x2ac`); `0x23`
    /// carries **no title**, so the fresh-spawn literal leaves `title` empty and only
    /// `0x24` `+0x10b` may fill it (review MEDIUM-2, `Task-11-05-03`).
    ///
    /// The `+0x3d` word is the one-hot player **state-flags** word (not a subworld
    /// selector): it is expanded into `entity_flags`, the sex byte and
    /// `hidden_by_state_flag` through [`apply_player_state_flags`]
    /// (`Task-11-05-13`), on all three handler paths.
    /// Counts one anomalous `0x23` `+0x07` sex byte without rejecting the packet.
    /// `sex = 0` is non-anomalous (no count, no log); valid `1`/`2` are not
    /// anomalous either. Called once at the top of `on_player_normal_sync` so the
    /// fresh-spawn and update paths share a single anomaly path (Task-11-05-08 F1).
    fn note_anomalous_sex(&mut self, player_id: u32, sex: u8) {
        if sex != 0 && RoleSex::from_wire(sex).is_none() {
            self.stats.anomalous_sex += 1;
            tracing::debug!(player_id, sex, "0x23 anomalous sex byte");
        }
    }

    fn on_player_normal_sync(&mut self, world: &mut WorldState, p: &S2cPlayerNormalSync) {
        self.note_anomalous_sex(p.player_id, p.sex);
        if let Some(key) = world.local_player {
            if let Some(entity) = world.get_mut(key) {
                apply_player_fields(entity, p);
                self.stats.updated += 1;
                self.apply_login_position(world, key, p);
                return;
            }
            world.local_player = None;
        }

        if let Some(key) = world.get_by_dw_id(p.player_id) {
            // A remote player entity may already exist from `0x24`; bind it and refresh the
            // singleton `Player` fields instead of spawning a duplicate.
            if world.set_local_player(key) {
                if let Some(entity) = world.get_mut(key) {
                    apply_player_fields(entity, p);
                }
                self.stats.updated += 1;
                self.apply_login_position(world, key, p);
            }
            return;
        }

        let mut entity = WorldEntity {
            key: EntityKey::default(),
            dw_id: p.player_id,
            template_id: 0,
            level: u16::from(p.level),
            sex: p.sex,
            figure: p.figure,
            kind: NpcKind::Player,
            // `0x23` never transmits the five-element series (review HIGH-1): keep it
            // `Unknown` on spawn; only `0x24` may set it (U-4 still open on `+0x18`).
            series: FiveElementSeries::Unknown,
            camp: p.camp,
            current_camp: current_camp_from_camp(p.camp),
            // Deviation (`Task-11-05-12` L3): the client `strcpy`s the `0x23`
            // display name unconditionally on both the fresh-spawn and update
            // paths (`VA 0x004e2ba2`: `push npc+0x84` / `call strcpy`, no empty
            // test), while Rust copies unconditionally here on fresh spawn but
            // guards the update path in `apply_player_fields`. The asymmetry is
            // a deliberate Rust robustness deviation; behaviour is otherwise
            // unchanged.
            name: p.name.clone(),
            // `0x23` carries no title (review MEDIUM-2, `Task-11-05-03`): the title
            // slot belongs to `0x24` `+0x10b` only. A `0x23`-only spawn stays empty
            // and a title set earlier by `0x24` is never overwritten from `0x23`.
            title: String::new(),
            tong_name: p.tong_name.clone(),
            tong_title: p.tong_title.clone(),
            // `+0x8c` is the stall name (`KNpc+0x1ec`) and `+0xcc` the secondary name
            // (`KNpc+0x2ac`); the client copies both unconditionally (`strcpy` /
            // `FUN_004abc00`), so the Rust side copies them unconditionally too.
            stall_name: p.stall_name.clone(),
            secondary_name: p.secondary_name.clone(),
            npc_res_type: String::new(),
            walk_speed: world.templates.player_walk_speed,
            run_speed: world.templates.player_run_speed,
            jump_speed: 20,
            life_percent: player_life_percent(p),
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // Clip-derived durations are prepared by the composition layer once real
            // animation resources exist (`TASK-11-06-04`, `TODO(FEAT-11-06-08)`).
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: Default::default(),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // `+0x3d` bit `0x1000` render state is applied below through the same
            // shared helper as the update paths (starts clear, like `entity_flags`).
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            // Fresh-spawn path: the `+0x3d` state word and the tail mirror are filled
            // from the same `0x23` packet through the single shared mapping helpers
            // (`apply_player_fields` handles the update paths).
            player_normal_sync_mirror: player_normal_sync_mirror_from(p),
            master: LinkedEntityRef::default(),
            linked: LinkedEntityRef::default(),
            custom_camp: None,
        };
        // `+0x3d` state-flags word (Task-11-05-13): same helper as the update paths,
        // applied after the literal's `sex: p.sex` so bit `0x1` wins the sex byte.
        apply_player_state_flags(&mut entity, p.state_flags);

        match world.spawn_entity(entity) {
            Ok(key) => {
                world.set_local_player(key);
                self.stats.spawned += 1;
                self.apply_login_position(world, key, p);
            }
            Err(error) => {
                tracing::warn!(player_id = p.player_id, %error, "0x23 local player spawn failed");
            }
        }
    }

    /// Applies the `0x23` login position (`+0x35`/`+0x39`, **MPS pixel coordinates**)
    /// to the local player (`Task-11-05-04`; wording corrected by `Task-11-05-14`).
    ///
    /// The client skips the write when **either** axis is negative (`cmp …,0x0` + `jl`
    /// per axis, `VA 0x004e2e70..0x004e2eb1`) and otherwise forwards the pair through
    /// `FUN_0050f6f0`. The gate selects the applier: a matching `method == [npc+0x4c]`
    /// teleports via `FUN_0050f2e0` (`VA 0x0050f7c8..0x0050f7de`); the non-matching
    /// branch walks via `0x50f805..0x50fafc`. **Both branches position the entity**;
    /// the earlier "only when the gate matches" wording was wrong.
    /// `FUN_00553840` converts with `x >> 9` / `y >> 10`, which is exactly the canonical
    /// `jx2_render::coords::mps_to_map` used inside [`WorldState::set_entity_mps_pos`]
    /// (single source of truth — no second conversion here).
    ///
    /// Client side effects not modelled here (shared `SetMpsPos` debt, also present
    /// on the `0x25` snap path): both branches set entity flag `0x1000000` and call
    /// `FUN_0049d170(npc, 0xd, …)` (`VA 0x0050f606..0x0050f62f`); the walk branch
    /// additionally sets `0x800000` and binds `KNpc+0x50/+0x4c/+0x58`
    /// (`VA 0x50f931..0x50fa90`).
    /// TODO(FEAT-11-05-14): decide teleport-vs-walk fidelity and model these side
    /// effects (U-2 owns the first-login `FUN_00494f90` `+0x4c` probe).
    ///
    /// The local-player window is recentered around the destination inside
    /// `set_entity_mps_pos` (the client assumes the `0x22` window; `FUN_0050f6f0`
    /// does not `LoadMap`), and `mps_to_map` keeps every i32 pair in-grid, so there
    /// is no window-not-ready/out-of-range failure path to document here; the only
    /// error is a stale `EntityKey`, which cannot occur for the just-spawned/bound
    /// local player and is logged without dropping the entity.
    fn apply_login_position(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cPlayerNormalSync,
    ) {
        // TODO(FEAT-11-05-14): the client selects the 0x23 applier on
        // `method == [npc+0x4c]` (VA 0x0050f7c8, U-2): matching teleports via
        // FUN_0050f2e0, non-matching walks via 0x50f805..0x50fafc; both branches
        // position the entity and share the 0x1000000/0xd side effects (walk adds
        // 0x800000 + KNpc+0x50/+0x4c/+0x58). The method tag is not modelled;
        // applying unconditionally is a documented deviation.
        if p.map_x < 0 || p.map_y < 0 {
            return;
        }
        let mps = WorldMpsCoord::new_2d(p.map_x, p.map_y);
        if let Err(error) = world.set_entity_mps_pos(key, mps) {
            tracing::warn!(player_id = p.player_id, %error, "0x23 login position update failed");
        }
    }

    /// `0x24` `S2C_NpcNormalSync` (`VA 0x004e3050`): resolves `npc_setting_idx` and applies the
    /// full spawn header (position, appearance, state, guild/stall strings).
    fn on_npc_normal_sync(&mut self, world: &mut WorldState, p: &S2cNpcNormalSync) {
        let mps = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            // Deviation: the client never searches for an existing dw_id; it unconditionally
            // calls KNpcSet::Add (0x004955b0) and would create a second NPC. Updating the
            // existing entity is a deliberate Rust-side robustness choice.
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x24 duplicate position update failed");
            }
            self.stats.updated += 1;
            key
        } else {
            match world.spawn_from_setting_idx(p.id, p.npc_setting_idx, Some((mps.x, mps.y))) {
                Ok(key) => {
                    self.stats.spawned += 1;
                    key
                }
                Err(WorldError::TemplateNotFound(template_id)) => {
                    tracing::warn!(
                        id = p.id,
                        template_id,
                        "0x24 unknown npc template; spawning provisional entity"
                    );
                    match self.spawn_provisional(
                        world,
                        p.id,
                        p.npc_setting_idx,
                        mps,
                        NpcKind::Unknown,
                    ) {
                        Some(key) => {
                            self.stats.spawned += 1;
                            key
                        }
                        None => return,
                    }
                }
                Err(error) => {
                    tracing::warn!(id = p.id, %error, "0x24 npc spawn failed");
                    return;
                }
            }
        };

        self.apply_npc_normal(world, key, p);
    }

    /// Applies the fields shared by the `0x24` spawn and duplicate-update paths.
    fn apply_npc_normal(&mut self, world: &mut WorldState, key: EntityKey, p: &S2cNpcNormalSync) {
        // Resolve `master_id` (`+0x72`) and `linked_npc_ids[0]` (`+0x5e`) before
        // borrowing `world.get_mut(key)` (`VA 0x004e3ab0..0x004e3c47`).
        let resolved_master_key = (p.master_id != 0)
            .then(|| world.get_by_dw_id(p.master_id))
            .flatten();
        let resolved_linked_key = (p.linked_npc_ids[0] != 0)
            .then(|| world.get_by_dw_id(p.linked_npc_ids[0]))
            .flatten();

        let Some(entity) = world.get_mut(key) else {
            return;
        };

        entity.kind = NpcKind::from_raw(i32::from(p.kind));
        entity.series = FiveElementSeries::from_raw(i32::from(p.series));
        entity.camp = p.camp;
        entity.current_camp = current_camp_from_camp(p.camp);
        // `TASK-11-06-34`: `0x24` packet DWORD `+0xc7` (`aux_c7`) writes NPC
        // DWORD `+0xb0` (`VA 0x004e373a..0x004e3740`: `mov edx,[ecx+0xc7]` /
        // `mov [eax+0xb0],edx`, no nonzero guard). Every received value,
        // including zero, is stored as `Some`; `None` means never received.
        entity.custom_camp = Some(p.aux_c7);
        // NOTE: `0x24` extracts only `mps_x`/`mps_y`/`dir` from the packed position; the
        // client never calls attribute 2 (life) from this handler, so `life_percent` stays
        // untouched here (MEDIUM-6).
        entity.dir = p.position.dir & 0x3F;
        // Matches the client's non-empty guard: `VA 0x004e31c6..0x004e31cf`
        // tests packet+0x12b before `strcpy(npc+0x84, packet+0x12b)` at
        // `VA 0x004e31e5`. An empty wire name preserves the existing name.
        if !p.name.is_empty() {
            entity.name.clone_from(&p.name);
        }
        // `0x24` `+0x10b` -> `KNpc+0x33f4` (`m_szTitle`): the client copies the title only
        // when the wire field is non-empty (`movsx byte [packet+0x10b]; test; je skip`,
        // `VA 0x004e320e..0x004e3217`; `strncpy(dst, src, 32)` at `VA 0x004e322f`), so an
        // empty field never clears an existing title and never re-applies the renderer
        // (`VA 0x004e3255`). A non-empty title still replaces the previous one.
        // `0x23` carries no title slot (`Task-11-05-03`), so this is the sole producer.
        if !p.title.is_empty() {
            entity.title.clone_from(&p.title);
        }
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
        entity.stall_name.clone_from(&p.stall_name);
        // `0x24` `+0xcb` fills the same `KNpc+0x2ac` slot as `0x23` `+0xcc`
        // (review MEDIUM-2, `Task-11-05-03`): both producers write the one
        // `secondary_name` entity field.
        entity.secondary_name.clone_from(&p.secondary_name);
        // The client applies the `+0x19..+0x3a` paperdoll block only for `m_Kind == 5`
        // (Player) at `VA 0x004e32d0`; kind 13 only latches one flag (`+0x57 & 1`).
        if p.kind == 5 {
            entity.equipment = equipment_from_raw(&p.equipment);
        } else {
            // The `+0x19..+0x2c` paperdoll block is Player-only, but the `+0x2e..+0x3a`
            // extra-slot loop runs for every kind (`VA 0x004e34c7..0x004e352d`).
            entity.equipment.extra_slots = p.equipment.extra_slots;
        }
        if p.kind == 13 {
            set_flag(
                &mut entity.entity_flags,
                0x4000_0000,
                p.aux_flags_57_5d[0] & 1 != 0,
            );
            // `VA 0x004e3ab0..0x004e3b21`: `kind == 13` stores `master_id` (`+0x72`)
            // and resolves `master.key` via `SearchID`.
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
        } else if p.kind == 7 {
            // `VA 0x004e3bc7..0x004e3c47`: `kind == 7` stores `master_id` (`+0x72`)
            // in `[+0xb8]`/`[+0xb4]` and `linked_npc_ids[0]` (`+0x5e`) in `[+0x33e0]`.
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
            entity.linked = LinkedEntityRef {
                dw_id: p.linked_npc_ids[0],
                key: resolved_linked_key,
            };
        }

        // `+0x3c` indexes the 29-entry table at `0x00875200`. Its values are `SendCommand`
        // command ids, not `NpcDoing` discriminants: the client forwards
        // `table[state_byte]` plus `command_params[0..4]` to `SendCommand` (flag = 1) at
        // `VA 0x004e3662..0x004e36f7`. `TODO(FEAT-11-05I)` tracks the remaining
        // command-parameter -> movement/skill translation.
        entity.initial_command_id = 0;
        entity.initial_command_params = p.command_params;
        if let Some(command_id) = initial_doing_from_state_byte(p.state_byte) {
            entity.initial_command_id = command_id as u8;
            match doing_from_command_id(command_id) {
                Some(doing) => {
                    entity.doing = doing;
                    entity.target_mps = None;
                    entity.cur_frame = 0;
                    // The client dispatches this initial command through the same
                    // `SendCommand` handler that owns `[+0x38f4]`, so the budget must come
                    // from the shared precedence, not a `0` placeholder that ends the state
                    // after one tick (`TASK-11-06-04` AC-3). Command-specific budgets are
                    // preserved exactly (`TASK-11-06-24`):
                    // - 8 (`FUN_004a2a60`) and 11 (`FUN_004a4040`) store the literal `0x36`
                    //   (`VA 0x004a2e7d`, `VA 0x004a4058`);
                    // - 10 (`FUN_004a3ff0`) copies the full `param_y` dword
                    //   (`VA 0x004a400b..0x004a4011`), so no `u16` narrowing, floored at one
                    //   tick like the `NpcCommand::Hurt` path;
                    // - other commands use the Rust metadata/fallback policy (legacy
                    //   duration sources vary; see Task-11-06-04 section 1.2).
                    entity.total_frames = match command_id {
                        0x08 | 0x0b => 0x36,
                        0x0a => u32::try_from(p.command_params[1]).unwrap_or(1).max(1),
                        _ => entity.resolve_command_duration(doing, None).frames,
                    };
                }
                None => {
                    self.stats.unhandled_subcommands += 1;
                    tracing::debug!(
                        id = p.id,
                        command_id,
                        "0x24 initial command id has no verified doing mapping"
                    );
                }
            }
        }

        // Canonical owner-list back-patch is Player-only (`VA 0x004e3841..0x004e3848`:
        // kind != 5 jumps to `0x004e3ab0`, skipping `VA 0x004e3a35..0x004e3aa9`).
        // Rust safety policy: only fill `None`; retain stale `Some(old_key)` until
        // an authoritative dependent-side `0x24` or accepted `0x7e` refreshes it.
        // Kind-7 `linked_npc_ids[0]` keeps its separate linked/roster meaning and
        // never repairs a kind-13 dependent here.
        if p.kind == 5 {
            for &linked_dw_id in &p.linked_npc_ids {
                if linked_dw_id == 0 {
                    break;
                }
                if let Some(pet_key) = world.get_by_dw_id(linked_dw_id) {
                    if let Some(pet) = world.get_mut(pet_key) {
                        if pet.kind.to_raw() == 13
                            && pet.master.dw_id == p.id
                            && pet.master.key.is_none()
                        {
                            pet.master.key = Some(key);
                        }
                    }
                }
            }
        }
    }

    /// `0x25` `S2C_NpcPosMinSync` (`VA 0x004e47b0`): position/interpolation +
    /// life/dir/flag-trio/camp for non-local entities (attr-1 = 100 baseline is
    /// implicit in the percent life model; see `TODO(FEAT-11-05-05)`), plus
    /// deviation reporting for the
    /// unapplied player-only `flags1` bit 3 state (`VA 0x004e4858..0x004e486c`,
    /// consumed at `VA 0x004e4f3a..0x004e4ff0`; U-8, `TODO(FEAT-11-06A)`).
    fn on_npc_pos_min_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcPosMinSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            self.queue_request(world, p.id, current_tick);
            return;
        };

        let is_local = world.local_player == Some(key);
        {
            let Some(entity) = world.get(key) else {
                return;
            };
            // `+0x50` m_SubWorldIndex < 0 makes the client skip the whole handler (no life,
            // movement, snap or camp) at `VA 0x004e4903..0x004e490c`.
            if entity.subworld_index < 0 {
                return;
            }
        }

        // Bit 30 of `dw2` sets the snap gate (entity flag 0x10) *before* the gate check, so
        // it forces a snap on this same packet (`VA 0x004e4c0f..0x004e4c24` then
        // `0x004e4c74..0x004e4c86`). The snap path consumes and clears it.
        if p.position.flag_bit30 {
            if let Some(entity) = world.get_mut(key) {
                entity.entity_flags |= 0x10;
            }
        }

        let Some(entity) = world.get(key) else {
            return;
        };
        let current_mps = entity.mps_pos();
        let doing = entity.doing;
        // `+0x58` m_RegionIndex is `-1` when the entity is not linked into a region; our
        // `region_slot == None` is the same observable state.
        let region_gate = entity.region_slot.is_none();
        let flag_gate = entity.entity_flags & 0x10 != 0;
        let attr_gate = entity.attr_c1 & 0x8 != 0;

        let target = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        // `mode_val` nibble `(flags2 >> 1) & 0xf` is stored at `+0xf8` for every
        // entity (`VA 0x004e4911..0x004e4918`, stored as a WORD); wire bit 0
        // (`flag0`) is transient and drives only the attr `0xc1` bit `0x2` gate.
        // TODO(FEAT-11-06A): resolve the U-9 reader probe before consuming this mirror.
        if let Some(entity) = world.get_mut(key) {
            entity.mode_val = ((p.flags2 >> 1) & 0xf) as u8;
        }

        // life/dir/flag-trio are applied only to non-local entities; `dir` additionally
        // requires m_Doing != Death(5) and != Corpse(6) (`0x004e4be2..0x004e4c0f`).
        // The flag trio is `flags1` bits 6/5/7 -> `0x200000`/`0x8000000`/`0x40000`
        // (`VA 0x004e48a6..0x004e48da`, applied at `VA 0x004e4970..0x004e4996` via
        // `FUN_0049bc70`); a zero bit clears the flag, a non-zero bit sets it.
        // TODO(FEAT-11-06A): the trio bits have no production reader yet; the
        // planned relation/nameplate bridge (Task-11-06) owns their consumption
        // (Task-11-05-16 L4).
        if !is_local {
            if let Some(entity) = world.get_mut(key) {
                entity.life_percent = p.position.life_percent;
                // TODO(FEAT-11-05-05): the client forces attr 1 = 100 for non-local
                // entities (`VA 0x004e4946..0x004e4955`). `WorldEntity` stores life as
                // a percent, so the baseline is implicit; add an explicit attribute
                // field only when the generic attribute container lands (FEAT-14).
                if !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
                    entity.dir = p.position.dir & 0x3F;
                }
                apply_pos_min_flag_trio(
                    entity,
                    (p.flags1 >> 6) & 1 != 0,
                    (p.flags1 >> 5) & 1 != 0,
                    (p.flags1 >> 7) & 1 != 0,
                );
                // Attribute 0xc1: bit 0x2 follows `flags2 & 1`, bit 0x4000 follows
                // `mode_val > 0` (`VA 0x004e49a3..0x004e4a24`). The snap gate bit
                // 0x8 is preserved.
                let mut attr = entity.attr_c1;
                if p.flags2 & 1 != 0 {
                    attr |= 0x2;
                } else {
                    attr &= !0x2;
                }
                if (p.flags2 >> 1) & 0xf > 0 {
                    attr |= 0x4000;
                } else {
                    attr &= !0x4000;
                }
                entity.attr_c1 = attr;
            }
            self.stats.updated += 1;
        }

        // `doing_hint` (`flags1 >> 12`) and its `val8` (`flags1 >> 8 & 0xf`):
        // hint 1 applies `val8` through the unresolved 0x4abb70 attribute, hint 2 sets
        // entity flag 0x8000 and `[+0x33dc]` (`VA 0x004e4aa4..0x004e4bda`).
        let hint = ((p.flags1 >> 12) & 0xf) as u8;
        let val8 = ((p.flags1 >> 8) & 0xf) as u8;
        if let Some(entity) = world.get_mut(key) {
            entity.doing_hint = hint;
            entity.hint_value = val8;
            if hint == 2 {
                entity.entity_flags |= 0x8000;
                entity.aux_33dc = u32::from(val8);
            }
        }
        if hint == 1 {
            // TODO(FEAT-11-05D): 0x4abb70's target attribute is unconfirmed.
            self.stats.unhandled_subcommands += 1;
        }

        let delta = (target.x - current_mps.x)
            .abs()
            .max((target.y - current_mps.y).abs());
        let snap_threshold = if is_local { 400 } else { 200 };
        let snap = delta > snap_threshold || region_gate || flag_gate || attr_gate;

        if snap {
            if let Err(error) = world.set_entity_mps_pos(key, target) {
                tracing::warn!(id = p.id, %error, "0x25 position snap rejected");
            }
            // The primed gate is consumed by the snap path (`VA 0x004e4cf4`/`0x004e4e03`);
            // non-snap packets leave it set for the next `0x25`.
            if let Some(entity) = world.get_mut(key) {
                entity.entity_flags &= !0x10;
            }
        } else if !is_local && delta > 50 && doing == NpcDoing::None {
            // The client never issues Run from `0x25`; direct Run sync stays deferred
            // (TODO(FEAT-11-05F)).
            self.send(
                world,
                key,
                NpcCommand::Walk {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                },
            );
        }

        // Alive-state correction: `local_alive = !(m_Doing == 5 || 6)` (`Death | Corpse`).
        // Verified from `SO2GameSvrD_unpacked.bin` (`VA 0x0064a47e..0x0064a4c3`) and
        // `z_unpacked.exe` (`VA 0x004e4ecc`). The client issues `SendCommand(8)` (`Death`) or
        // `SendCommand(9)` (`Corpse`) when `is_alive_wire != local_alive`; discrepancy is counted
        // without mutating state until subcommand resync lands (`TODO(FEAT-11-05D)`).
        let is_alive_wire = p.flags1 & (1 << 4) != 0;
        let local_alive = !matches!(doing, NpcDoing::Death | NpcDoing::Corpse);
        if is_alive_wire != local_alive {
            self.stats.unhandled_subcommands += 1;
        }

        // Camp (`flags1 & 0x7` -> attribute 0x9b) is applied after the movement block
        // (`0x004e4e9d..0x004e4eb8`).
        if let Some(entity) = world.get_mut(key) {
            entity.camp = (p.flags1 & 0x7) as u8;
        }

        // `flags1` bit 3 is a player-only state bit, extracted at
        // `VA 0x004e4858..0x004e486c` (`[ebp-0x8] = (flags1 >> 3) & 1`) and
        // consumed at `VA 0x004e4f3a..0x004e4ff0` only when `IsPlayer()`
        // (`FUN_00409ec0`: `KNpc+0xf0 & 0x200 != 0`, set by the player factory
        // at `VA 0x004957e2..0x004957f4` with `+0xf0 |= 0x200`, `+0x108 = 5`).
        // The consumer reads `FUN_00422b70(player, 4)` (generic bit test on
        // `KPlayer+0x668c`: `(*(u32*)(ecx + 0x668c) & mask) != 0`), toggles the
        // `KNpcRes(+0xe64)` mode `0x3a60102` through `FUN_0054f780` (enter) /
        // `FUN_00550000` (leave) with the idempotence guard, refreshes the
        // scene via `FUN_004eed00`, and stores the bit through
        // `FUN_0048a0d0(player, 4, bit3)` on the same `+0x668c` word.
        //
        // U-8 (`Task-11-05-15`): the gameplay meaning of `0x3a60102` and of
        // `KPlayer+0x668c` bit `0x4` is not yet resolved. A mask-4 reader is
        // observed at `VA 0x004117e8..0x00411807`; Task-11-06 must trace its
        // enclosing dispatch case before naming a behaviour. Per the task
        // §2.1 step 2, no `WorldEntity` field is added: the `KNpcRes` toggle is
        // renderer state (`TODO(FEAT-11-06A)`), and the bit is never OR-ed
        // into `entity_flags` (`KNpc+0x3598` is a different container from
        // `KPlayer+0x668c`). The deviation is counted in
        // `SyncStats::unapplied_player_state_bit3` so the gap stays observable.
        // `TODO(FEAT-11-06A)`: probe the `FUN_00422b70(player, 4)` readers and
        // `FUN_0054f780`/`FUN_00550000` on `KNpcRes+0xe64`, then model with a
        // named reader. This block runs after movement/`doing` and never moves
        // the entity, changes `doing`, or consumes the snap gate.
        let is_player_kind = world
            .get(key)
            .is_some_and(|entity| entity.kind == NpcKind::Player);
        if is_player_kind {
            self.stats.unapplied_player_state_bit3 += 1;
        }
    }

    /// `0x6d` `S2C_NpcMinSync` (`VA 0x004e4270`): state-only, never touches position.
    /// Shares `apply_pos_min_flag_trio` with `0x25` for the `0x200000`/`0x8000000`/`0x40000`
    /// flags (`VA 0x004e438c..0x004e43b2`).
    ///
    /// Assembly-verified gates: life/flags/attr 1 are non-local only (`VA 0x004e4355`);
    /// `dir` additionally requires `m_Doing != 5/6` and `m_Kind != 6` (`VA 0x004e453d`);
    /// bit 14 primes entity flag `0x10`; `value3` (bits `16..18`) is written to attribute
    /// `0x9b`; `camp_raw` (bits `20..27`) still goes through the unresolved `0x4abb70`.
    /// `bit28` is the `0x6d` analogue of the `0x25` `flags1` bit-3 player-state
    /// bit: extracted at `VA 0x004e4328..0x004e4334`
    /// (`[ebp-0x4] = (word >> 28) & 1`) and consumed at
    /// `VA 0x004e4626..0x004e46dc` only when `IsPlayer()`
    /// (`FUN_00409ec0`: `KNpc+0xf0 & 0x200 != 0`) through the same
    /// `FUN_00422b70(player, 4)` bit test on `KPlayer+0x668c` and the same
    /// `KNpcRes(+0xe64)` mode `0x3a60102` toggle (`FUN_0054f780` enter /
    /// `FUN_00550000` leave) plus `FUN_0048a0d0(player, 4, bit28)` store.
    /// U-8 (`Task-11-05-15`/`Task-11-05-18`) is still open, so Rust records the
    /// deviation in `SyncStats::unapplied_player_state_bit28`
    /// (`TODO(FEAT-11-05-18)`) and applies nothing: no `WorldEntity` field, no
    /// `entity_flags` (`KNpc+0x3598`) touch, no position/`doing` effect. The
    /// `KNpcRes` toggle is renderer state (`TODO(FEAT-11-06A)`). The gate is
    /// kind-based (`NpcKind::Player`, local and remote players alike);
    /// monsters and `Dialoger`s never touch the counter.
    fn on_npc_min_sync(&mut self, world: &mut WorldState, p: &S2cNpcMinSync, current_tick: u64) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            self.queue_request(world, p.id, current_tick);
            return;
        };
        let is_local = world.local_player == Some(key);

        if let Some(entity) = world.get_mut(key) {
            if !is_local {
                entity.life_percent = p.life_percent;
                if !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && entity.kind != NpcKind::Dialoger
                {
                    entity.dir = p.dir & 0x3F;
                }
                // `FUN_0049bc70(mask, value)` sets the mask when `value != 0`; `flag2` is
                // the full 2-bit value (bits 19..20), not just bit 0. Shares
                // `apply_pos_min_flag_trio` with `0x25` (single source of truth).
                apply_pos_min_flag_trio(entity, p.flags.flag2 != 0, p.flags.bit29, p.flags.bit30);
            }
            // Attribute 0x9b receives `value3` (bits 16..18) for every entity.
            entity.camp = p.flags.value3;
            if p.flags.bit14 {
                entity.entity_flags |= 0x10;
            }
            // TODO(FEAT-11-05D): `camp_raw` is deliberately not written to `WorldEntity.camp`.
            // The client applies it through 0x4abb50/0x4abb70, but the target attribute is not
            // confirmed to be KNpc::m_Camp; this is a documented deviation, not a client gap.
            entity.min_flags = p.flags;
        }

        // Alive-state correction is non-local only (`VA 0x004e4402`); `flags.bit15` carries
        // `!(m_Doing == 5 || 6)` (`SO2GameSvrD` `VA 0x0064a9cf..0x0064aa11`).
        let is_alive_wire = p.flags.bit15;
        let local_alive = !matches!(
            world.get(key).map(|entity| entity.doing),
            Some(NpcDoing::Death | NpcDoing::Corpse)
        );
        if !is_local && is_alive_wire != local_alive {
            self.stats.unhandled_subcommands += 1;
        }
        // `bit28` player-state deviation (`TODO(FEAT-11-05-18)`): kind-gated
        // packet count only; the `min_flags` mirror above stays raw and no
        // player-state transition is modelled. Runs after movement/`doing`
        // code and never moves the entity, changes `doing`, or touches
        // `entity_flags`.
        let is_player_kind = world
            .get(key)
            .is_some_and(|entity| entity.kind == NpcKind::Player);
        if is_player_kind {
            self.stats.unapplied_player_state_bit28 += 1;
        }
        self.stats.updated += 1;
    }

    /// `0x7e` `S2C_NpcMedSync` (`VA 0x004e5640`): skill-gated kind-14 spawn/update with
    /// linked owner (`related_id`, `+0x0d`), position, life, and dir. Accepted
    /// packets also refresh `master` when the existing entity kind is 7 (`Pet`)
    /// or 13 (`VA 0x004e58fb..0x004e5955` writes both legacy owner pairs).
    /// `TODO(FEAT-11-05C)`: `byte_param2` (`0x400` bit) and cast/timer tail (`+0x33e8..+0x33f0`).
    fn on_npc_med_sync(&mut self, world: &mut WorldState, p: &S2cNpcMedSync) {
        if !world
            .skills
            .is_valid_skill_level(p.word_param, p.byte_param1)
        {
            return;
        }
        let linked = LinkedEntityRef {
            dw_id: p.related_id,
            key: (p.related_id != 0)
                .then(|| world.get_by_dw_id(p.related_id))
                .flatten(),
        };
        let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x7e position update rejected");
            }
            key
        } else {
            let Some(key) = self.spawn_provisional(world, p.id, 0, mps, NpcKind::Kind14) else {
                return;
            };
            self.stats.spawned += 1;
            key
        };

        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.dir = p.dir & 0x3F;
            entity.linked = linked;
            // Canonical known-ID branch writes both legacy owner pairs
            // (`VA 0x004e58fb..0x004e5955`); kind-7/13 relation consumers read
            // `master` (`VA 0x00493604..0x0049381c`), so the same authoritative
            // reference refreshes `master` here. Kind-7 `0x24` packets keep
            // distinct `master`/`linked` identities; no global alias is created.
            if matches!(entity.kind, NpcKind::Pet | NpcKind::Kind13) {
                entity.master = linked;
            }
        }
        self.stats.updated += 1;
    }

    /// `0x40` `S2C_NpcSyncWithoutPos` (`VA 0x004e54f0`): creates kind-4 linked entity or updates life/duration.
    fn on_npc_sync_without_pos(&mut self, world: &mut WorldState, p: &S2cNpcSyncWithoutPos) {
        let duration_ticks = u32::from(p.duration_s) * TICKS_PER_SECOND;

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            key
        } else {
            let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
            let key = match world.spawn_from_setting_idx_with_kind(
                p.id,
                p.npc_setting_idx,
                Some((mps.x, mps.y)),
                Some(NpcKind::Monster),
            ) {
                Ok(key) => {
                    self.stats.spawned += 1;
                    key
                }
                Err(WorldError::TemplateNotFound(template_id)) => {
                    tracing::warn!(
                        id = p.id,
                        template_id,
                        "0x40 unknown npc template; spawning provisional entity"
                    );
                    match self.spawn_provisional(
                        world,
                        p.id,
                        p.npc_setting_idx,
                        mps,
                        NpcKind::Monster,
                    ) {
                        Some(key) => {
                            self.stats.spawned += 1;
                            key
                        }
                        None => return,
                    }
                }
                Err(error) => {
                    tracing::warn!(id = p.id, %error, "0x40 npc spawn failed");
                    return;
                }
            };

            let linked_dw_id = u32::from_le_bytes([
                p.state_raw[0],
                p.state_raw[1],
                p.state_raw[2],
                p.state_raw[3],
            ]);
            let linked_key = (linked_dw_id != 0)
                .then(|| world.get_by_dw_id(linked_dw_id))
                .flatten();
            if let Some(entity) = world.get_mut(key) {
                entity.linked = LinkedEntityRef {
                    dw_id: linked_dw_id,
                    key: linked_key,
                };
            }
            key
        };

        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.duration_ticks = duration_ticks;
            // TODO(FEAT-11-05B): `state_raw[4..8]` (`+0x15..+0x18`) remains unmapped.
        }
        self.stats.updated += 1;
    }

    /// `0x27` `S2C_NpcSecondarySync` (`VA 0x004e5270`).
    ///
    /// The local player ignores the packet when `flag == 0`. `9` faces `param1` and `0x0e`
    /// performs a forced position move; every other state (including the out-of-range `0x17`)
    /// is counted without applying anything (`TODO(FEAT-11-05H)`).
    fn on_npc_secondary_sync(&mut self, world: &mut WorldState, p: &S2cNpcSecondarySync) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player == Some(key) && p.flag == 0 {
            return;
        }

        match p.cmd_state {
            9 => {
                let source_id = p.param1 as u32;
                let Some(source_key) = world.get_by_dw_id(source_id) else {
                    return;
                };
                if source_key == key {
                    return;
                }
                let (Some(source), Some(target)) = (world.get(source_key), world.get(key)) else {
                    return;
                };
                let source_mps = source.mps_pos();
                let target_mps = target.mps_pos();
                let dir =
                    dir64_from_delta(source_mps.x - target_mps.x, source_mps.y - target_mps.y);
                if let Some(entity) = world.get_mut(key) {
                    // Face the source entity; no `doing` change and no hurt animation.
                    entity.dir = dir;
                }
                self.stats.updated += 1;
            }
            0x0e => {
                let mps = WorldMpsCoord::new_2d(p.param1, p.param2);
                match world.set_entity_mps_pos(key, mps) {
                    Ok(()) => self.stats.updated += 1,
                    Err(error) => {
                        tracing::warn!(id = p.id, %error, "0x27 forced move rejected");
                    }
                }
            }
            _ => {
                // TODO(FEAT-11-05H): cmd_state 1..=0x14 semantics beyond 9 and 0x0e.
                self.stats.unhandled_subcommands += 1;
            }
        }
    }

    /// `0x26` `S2C_NpcCommandSync` (`VA 0x004e50e0`).
    ///
    /// Uses the raw `SendCommand` id because the legacy [`NpcCommandKind`] variant names do
    /// not match the client's numeric command table (`TODO(FEAT-11-05G)`). The local player
    /// only accepts the ids listed by [`local_player_accepts_command`]
    /// (`VA 0x004e5118..0x004e51db`); everything else is counted as filtered.
    fn on_npc_command_sync(&mut self, world: &mut WorldState, p: &S2cNpcCommandSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let command_id = u8::from(p.cmd_kind);
        let is_local = world.local_player == Some(key);
        if is_local && !local_player_accepts_command(command_id) {
            self.stats.filtered_local_commands += 1;
            return;
        }

        match command_id {
            // 1 -> SetDoing(0) (`FUN_004a25f0`).
            0x01 => {
                self.send(world, key, NpcCommand::None);
            }
            // 2 -> move-to command sent by `0x25`; parameters are the MPS target.
            // NOTE: the client handler ends in `SetDoing(1)` (Stand) and drives movement
            // through its separate path controller (`FUN_005b0670`). Our simplified FSM has
            // no path controller, so we map this to `Walk` to execute the target; the `0x24`
            // initial command path still maps id 2 to `Stand` via `doing_from_command_id`.
            0x02 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Walk {
                        target_mps_x: p.param_x,
                        target_mps_y: p.param_y,
                    },
                );
            }
            // 3 / 0x19 -> `FUN_004a2f00`, SetDoing(7) = Attack. The skill id/level come
            // from `param_z` (`+0x12`): id = low 16 bits, level = bits 16..23
            // (`VA 0x004a2f00` lines reading `[entity+0x33ac]`). `+0x17`/`+0x1b` are used
            // for other fields, not skill identity.
            0x03 | 0x19 => {
                let packed = p.param_z as u32;
                let skill_id = (packed & 0xFFFF) as u16;
                let skill_level = ((packed >> 16) & 0xFF) as u8;
                if let Some(entity) = world.get_mut(key) {
                    entity.last_skill_id = skill_id;
                    entity.last_skill_level = skill_level;
                }
                self.send(
                    world,
                    key,
                    NpcCommand::Attack {
                        target_x: p.param_x,
                        target_y: p.param_y,
                        frames: None,
                    },
                );
            }
            // 5 + param1 == -1 is a local-player-only skill encoding: the client calls
            // 0x51a6a0(1, param3 & 0xffff, (param3 >> 24) & 0xff) and rewrites the id to 3
            // (`VA 0x0049eced..0x0049ed53`). Keep the current facing.
            0x05 if p.param_x == -1 => {
                if !is_local {
                    self.stats.filtered_local_commands += 1;
                    return;
                }
                let packed = p.param_z as u32;
                let current = world
                    .get(key)
                    .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
                if let Some(entity) = world.get_mut(key) {
                    entity.last_skill_id = (packed & 0xFFFF) as u16;
                    entity.last_skill_level = ((packed >> 24) & 0xFF) as u8;
                }
                let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
                let applied = self.send(
                    world,
                    key,
                    NpcCommand::Attack {
                        target_x: current.x,
                        target_y: current.y,
                        frames: None,
                    },
                );
                if applied {
                    if let Some(entity) = world.get_mut(key) {
                        entity.dir = previous_dir;
                    }
                }
            }
            // 5/6/7 -> Walk/Run/Jump animation handlers. The client derives
            // `total_frames` from the action resource; Rust leaves the duration
            // unset so `WorldEntity::resolve_command_duration` uses the prepared
            // clip metadata and falls back to the tracked 18-tick budget when no
            // resource facts were prepared (`TASK-11-06-04`).
            0x05 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Walk,
                        frames: None,
                    },
                );
            }
            0x06 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Run,
                        frames: None,
                    },
                );
            }
            0x07 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Jump,
                        frames: None,
                    },
                );
            }
            // 8 -> `FUN_004a2a60`: SetDoing(5), 0x36 frames, life attribute 2 = 1,
            // attribute 0xc1 = 0, attribute 0xc2 = 0, map_z = 0, `[+0xf0] |= 2`
            // and entity flag 0x80. The handler saves `m_Doing` at `[ebp-4]` but
            // the assembly never restores it, so the net doing is 5 (`Death`). A detached
            // entity (`[npc+0x58] < 0`, `VA 0x004a2a75`) routes to `OnStand`
            // instead and receives none of the death-cast effects.
            0x08 => {
                if world
                    .get(key)
                    .is_some_and(|entity| entity.region_slot.is_none())
                {
                    if let Some(entity) = world.get_mut(key) {
                        reset_to_on_stand(entity);
                    }
                    return;
                }
                if self.send(world, key, NpcCommand::Death { frames: Some(0x36) }) {
                    if let Some(entity) = world.get_mut(key) {
                        apply_cmd8_death_cast(entity);
                    }
                }
            }
            // 9 -> SetDoing(6) (`Corpse`, `FUN_004a3f30`); `[+0x38f4] = 0` for non-players.
            0x09 => {
                self.send(world, key, NpcCommand::Corpse { frames: Some(0) });
            }
            // 10 -> SetDoing(9) (`Hurt`), total_frames = the full `param_y` dword
            // (`FUN_004a3ff0` stores `[+0x38f4]` without narrowing).
            0x0a => {
                let frames = u32::try_from(p.param_y).unwrap_or(1);
                self.send(world, key, NpcCommand::Hurt { frames });
            }
            // 11 -> SetDoing(10) (`Knockdown`), 0x36 frames (`FUN_004a4040`).
            0x0b => {
                self.send(world, key, NpcCommand::Knockdown { frames: Some(0x36) });
            }
            // 14 -> SetDoing(13) (`FUN_004a40f0`).
            0x0e => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::SpecialSkill,
                        frames: None,
                    },
                );
            }
            other => {
                if let Some(doing) = doing_from_command_id(u32::from(other)) {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    );
                } else {
                    // TODO(FEAT-11-05G): command 4 (target selection) and unmodelled ids.
                    self.stats.unhandled_subcommands += 1;
                }
            }
        }
    }

    /// `0x2a` `S2C_NpcDeathSync` (`VA 0x004e5480`): local-player only.
    ///
    /// The handler ignores every non-local entity and sends `SendCommand(8, 0,0,0,0,0,1,0)`,
    /// whose handler (`FUN_004a2a60`) sets `m_Doing = 5`, `total_frames = 0x36`, life
    /// attribute 2 = 1, attribute `0xc1 = 0`, attribute `0xc2 = 0`, `map_z = 0`,
    /// `[+0xf0] |= 2` and entity flag `0x80`. It does **not** send command 11 (`Death`);
    /// remote NPC death must arrive through `0x26` command 11 instead.
    /// A detached local player routes to `OnStand` (`VA 0x004a2a75`) with no
    /// death-cast effects.
    fn on_npc_death_sync(&mut self, world: &mut WorldState, p: &S2cNpcDeathSync) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player != Some(key) {
            return;
        }
        if world
            .get(key)
            .is_some_and(|entity| entity.region_slot.is_none())
        {
            if let Some(entity) = world.get_mut(key) {
                reset_to_on_stand(entity);
            }
            return;
        }
        let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
        let applied = self.send(world, key, NpcCommand::Death { frames: Some(0x36) });
        if applied {
            if let Some(entity) = world.get_mut(key) {
                apply_cmd8_death_cast(entity);
                entity.dir = previous_dir;
            }
        }
    }

    /// `0x29` `S2C_NpcRemoveSync` (`VA 0x004e5300`): removes remote entities only.
    fn on_npc_remove_sync(&mut self, world: &mut WorldState, p: &S2cNpcRemoveSync) {
        if world.remove_remote_by_dw_id(p.id).is_some() {
            self.stats.removed += 1;
        }
    }

    /// Dispatches an FSM command and counts accepted applications.
    fn send(&mut self, world: &mut WorldState, key: EntityKey, command: NpcCommand) -> bool {
        match world.send_command(key, command) {
            Ok(true) => {
                self.stats.updated += 1;
                true
            }
            Ok(false) => false,
            Err(error) => {
                tracing::warn!(%error, "entity command dispatch failed");
                false
            }
        }
    }

    /// Queues one `C2S 0x26` sub-opcode `0` recovery request, throttled per ID.
    fn queue_request(&mut self, world: &WorldState, id: u32, current_tick: u64) {
        if id == 0 {
            return;
        }
        if world.entity_count() >= MAX_REQUESTED_ENTITY_COUNT {
            self.stats.dropped_unknown_requests += 1;
            return;
        }
        if let Some(&last_tick) = self.request_cooldowns.get(&id) {
            if current_tick.saturating_sub(last_tick) < REQUEST_COOLDOWN_TICKS {
                return;
            }
        }
        let Ok(request) = C2sNpcRequest::new(id) else {
            return;
        };
        self.pending_requests.push(request);
        self.request_cooldowns.insert(id, current_tick);
        self.stats.unknown_requests += 1;
    }

    /// Spawns a provisional entity that has no usable `npcs.txt` template
    /// (`0x24`/`0x40` `TemplateNotFound`, or `0x7e` which carries no `npc_setting_idx`).
    fn spawn_provisional(
        &mut self,
        world: &mut WorldState,
        dw_id: u32,
        setting_idx: u32,
        mps: WorldMpsCoord,
        kind: NpcKind,
    ) -> Option<EntityKey> {
        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id: (setting_idx >> 16) as u16,
            level: (setting_idx & 0xFFFF) as u16,
            // Provisional entities have no `0x23` identity header yet.
            sex: 0,
            figure: 0,
            kind,
            series: FiveElementSeries::Unknown,
            camp: 0,
            current_camp: 0,
            name: String::new(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            stall_name: String::new(),
            secondary_name: String::new(),
            npc_res_type: String::new(),
            walk_speed: 8,
            run_speed: 12,
            jump_speed: 20,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // Clip-derived durations are prepared by the composition layer once real
            // animation resources exist (`TASK-11-06-04`, `TODO(FEAT-11-06-08)`).
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: mps_to_map(mps),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // Provisional entities never received a `0x23`; the state-flags render
            // bit stays clear until the local player's own `0x23` fills it.
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            // Provisional entities never received a `0x23`; the mirror stays zeroed
            // until the local player's own `0x23` fills theirs (default is correct for
            // non-`0x23` entities, requirement 10).
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: LinkedEntityRef::default(),
            linked: LinkedEntityRef::default(),
            custom_camp: None,
        };

        match world.spawn_entity(entity) {
            Ok(key) => Some(key),
            Err(error) => {
                tracing::warn!(dw_id, %error, "provisional entity spawn failed");
                None
            }
        }
    }
}

/// Applies the `0x23` `+0x3d` state-flags word (`Task-11-05-13`).
///
/// The client reads the word at `VA 0x004e2daa..0x004e2dbc` and expands it through
/// `FUN_0050ab70` (`VA 0x0050ab70..0x0050adb3`); the server builds the identical word
/// in `FUN_0064e624` (`SO2GameSvrD_unpacked.bin` `VA 0x0064907a`). Each wire bit
/// **sets and clears** its entity flag (`FUN_0049bc70` is boolean:
/// zero clears, non-zero sets), so a later `0x23` with a cleared bit clears the
/// entity flag. Called from both the fresh-spawn path and [`apply_player_fields`]
/// (single shared mapping, no second decode path).
///
/// | Wire bit | Entity effect | Client evidence |
/// | :---: | :--- | :--- |
/// | `0x0001` | `sex` = `1` (male) when set, `2` (female) when clear — **last write wins** over `+0x07` | `VA 0x0050ad9c..0x0050adb3` |
/// | `0x0002` | flag `0x4` | `VA 0x0050ab83..0x0050ab8f` |
/// | `0x0004` | flag `0x100` | `VA 0x0050ab94..0x0050aba3` |
/// | `0x0008` | flag `0x2` | `VA 0x0050aba8..0x0050ac44` (player-kind-gated, `KNpc+0x108 == 5`) |
/// | `0x0010` | flag `0x2000` | `VA 0x0050ac90..0x0050aca3` |
/// | `0x0020` | flag `0x800` | `VA 0x0050aca4..0x0050acb3` |
/// | `0x0040` | flag `0x4000` | `VA 0x0050acb8..0x0050acc7` |
/// | `0x0080` | flag `0x20` | `VA 0x0050ad75..0x0050ad84` |
/// | `0x0100` | flag `0x8` | `VA 0x0050ad27..0x0050ad70` |
/// | `0x0200` | flag `0x40` | `VA 0x0050ad89..0x0050ad97` |
/// | `0x0400` | flag `0x200000` | `VA 0x0050accc..0x0050acde` |
/// | `0x0800` | flag `0x800000` | `VA 0x0050acfa..0x0050ad0b` |
/// | `0x1000` | `hidden_by_state_flag` (`KNpc+0x3a18` render bit, no flag counterpart) | `VA 0x0050ac49..0x0050ac8b` |
/// | `0x2000` | flag `0x8000` | `VA 0x0050ad10..0x0050ad22` |
/// | `0x4000` | flag `0x20000000` | `VA 0x0050ace3..0x0050acf5` |
///
/// Bit `0x8000` has **no observed mapping** in either binary: `FUN_0050ab70` tests
/// only bits `0x0001..0x4000`, and the server packer `FUN_0064e624` never adds
/// `0x8000`. It stays reserved/ignored and must not be assigned a meaning.
///
/// Bits `0x0008` and `0x1000` are inside the client's `KNpc+0x108 == 5` player-kind
/// gate (`VA 0x0050abb2` jumps over both). The helper is reached only from the `0x23`
/// paths, where `entity.kind` is set to `NpcKind::Player` before the call, so the gate
/// holds by construction; any future caller must preserve that invariant. Bit `0x1000`
/// is stored in [`WorldEntity::hidden_by_state_flag`], whose polarity is a hypothesis
/// owned by `TODO(FEAT-11-06A)` (see the field doc).
///
/// The `0x8` block additionally refreshes `KNpc+0x2dc` via `FUN_004fb1b0` and calls
/// `FUN_004a0e00` on change; bit `0x10` additionally calls
/// `FUN_0055bd40(arg2+0x5d78)` when the handler's second argument is non-null
/// (`VA 0x0050adba..0x0050adea`); bit `0x100` additionally calls `FUN_004a0e00`
/// when changed. Those are render/runtime refreshes with no Rust analog yet:
/// `TODO(FEAT-11-06A)` owns them in the visual bridge (this task applies the flags).
fn apply_player_state_flags(entity: &mut WorldEntity, flags: u16) {
    set_flag(&mut entity.entity_flags, 0x4, flags & 0x0002 != 0);
    set_flag(&mut entity.entity_flags, 0x100, flags & 0x0004 != 0);
    // Bit 0x0008 also refreshes `KNpc+0x2dc` (`FUN_004fb1b0`) and calls
    // `FUN_004a0e00` on change; gated on player kind (`KNpc+0x108 == 5`), which
    // holds by construction on every `0x23` path (the local player).
    // `TODO(FEAT-11-06A)`: visual-bridge refresh callback.
    set_flag(&mut entity.entity_flags, 0x2, flags & 0x0008 != 0);
    // Bit 0x0010 also calls `FUN_0055bd40(arg2+0x5d78)` when the handler's second
    // argument is non-null. `TODO(FEAT-11-06A)`: visual-bridge refresh callback.
    set_flag(&mut entity.entity_flags, 0x2000, flags & 0x0010 != 0);
    set_flag(&mut entity.entity_flags, 0x800, flags & 0x0020 != 0);
    set_flag(&mut entity.entity_flags, 0x4000, flags & 0x0040 != 0);
    set_flag(&mut entity.entity_flags, 0x20, flags & 0x0080 != 0);
    // Bit 0x0100 also calls `FUN_004a0e00` when the flag changes.
    // `TODO(FEAT-11-06A)`: visual-bridge refresh callback.
    set_flag(&mut entity.entity_flags, 0x8, flags & 0x0100 != 0);
    set_flag(&mut entity.entity_flags, 0x40, flags & 0x0200 != 0);
    set_flag(&mut entity.entity_flags, 0x200000, flags & 0x0400 != 0);
    set_flag(&mut entity.entity_flags, 0x800000, flags & 0x0800 != 0);
    set_flag(&mut entity.entity_flags, 0x8000, flags & 0x2000 != 0);
    set_flag(&mut entity.entity_flags, 0x20000000, flags & 0x4000 != 0);
    // Bit 0x0001 rewrites the `+0x07` sex byte (`VA 0x0050ada7/0x0050adb3`):
    // last write wins. A disagreement is logged, never rejected.
    let flag_sex = if flags & 0x0001 != 0 {
        u8::from(RoleSex::Male)
    } else {
        u8::from(RoleSex::Female)
    };
    if entity.sex != flag_sex {
        tracing::debug!(
            player_id = entity.dw_id,
            raw_sex = entity.sex,
            flag_sex,
            "0x23 +0x3d bit 0x1 overrides the +0x07 sex byte"
        );
        entity.sex = flag_sex;
    }
    // Bit 0x1000 has no entity-flag counterpart: the client stores it at
    // `KNpc+0x3a18` and forwards it to `FUN_004fc9d0(KNpc+0xe64, 1/0)`.
    // `TODO(FEAT-11-06A)`: the visual bridge consumes `hidden_by_state_flag`.
    entity.hidden_by_state_flag = flags & 0x1000 != 0;
}

/// Copies the `0x23` `Player` fields onto an existing local entity.
///
/// Copies only the bytes `FUN_004e2a90` actually reads: `sex`/`figure`/`level`/`camp`
/// plus the shared strings/stats. **`0x23` carries no title** (review MEDIUM-2,
/// `Task-11-05-03`): `+0x8c` is the *stall* name and `+0xcc` the *secondary* name, so
/// `entity.title` is deliberately left untouched here and stays owned by `0x24`
/// `+0x10b`. The five-element series is **never** derived from any
/// `0x23` byte — on a fresh spawn it stays `FiveElementSeries::Unknown` and on update the
/// existing value is left untouched (it may have arrived through `0x24`).
///
/// The `+0x3d` state-flags word is applied through [`apply_player_state_flags`]
/// (Task-11-05-13): 13 entity-flag masks plus the sex bit (last write wins over
/// `+0x07`) and the `hidden_by_state_flag` render bit. The `+0x3f/+0x43`
/// attribute payloads (**U-1**) and the named `+0xec..+0x110` tail are copied into
/// `entity.player_normal_sync_mirror` (Task-11-05-02). The double-written
/// stats collapse to their net value: the client writes `+0xfd` then `+0x101` into the
/// same `KNpc+0x38d4` slot and `+0x105` then `+0x109` into `KNpc+0x38d8`, so only the
/// **later** write of each pair is observable (raw values stay in the protocol struct for
/// byte-exact round-tripping). The tail is **replaced** on every `0x23` update, never
/// accumulated (requirement 7). The `+0xec` word is **global** feature state and is
/// deliberately not OR-ed into `entity.entity_flags` (requirement 6).
fn apply_player_fields(entity: &mut WorldEntity, p: &S2cPlayerNormalSync) {
    entity.kind = NpcKind::Player;
    entity.level = u16::from(p.level);
    entity.sex = p.sex;
    entity.figure = p.figure;
    entity.camp = p.camp;
    entity.current_camp = current_camp_from_camp(p.camp);
    // Deviation (`Task-11-05-12` L3): the client `strcpy`s the `0x23` display
    // name unconditionally (`VA 0x004e2ba2`), while Rust keeps the old name when
    // the wire field is empty. The fresh-spawn literal copies unconditionally, so the two
    // Rust paths are asymmetric by design; only the guarded update deviates
    // from the client. The `0x24` name guard matches the client.
    if !p.name.is_empty() {
        entity.name.clone_from(&p.name);
    }
    // `0x23` carries no title (review MEDIUM-2, `Task-11-05-03`): `+0x8c` is the
    // stall name (`KNpc+0x1ec`, `VA 0x004e2eb9..0x004e2ee6`) and `+0xcc` the
    // secondary name (`KNpc+0x2ac` via `FUN_004abc00`, `VA 0x004e2eec..0x004e2ef8`).
    // The client copies both unconditionally, so Rust does too; the display-name
    // empty guard is a deliberate Rust robustness deviation. A title set earlier by
    // `0x24` `+0x10b` is preserved untouched across `0x23` updates.
    entity.stall_name.clone_from(&p.stall_name);
    entity.secondary_name.clone_from(&p.secondary_name);
    entity.tong_name.clone_from(&p.tong_name);
    entity.tong_title.clone_from(&p.tong_title);
    entity.life_percent = player_life_percent(p);
    // `+0x3d` state-flags word (Task-11-05-13): applied after `+0x07` so bit `0x1`
    // wins the sex byte, exactly like the client's `FUN_0050ab70` call order.
    apply_player_state_flags(entity, p.state_flags);
    // `+0x3f/+0x43` raw attribute payloads (U-1) and the named `+0xec..+0x110` tail:
    // stored raw in the mirror through the single shared mapping helper.
    entity.player_normal_sync_mirror = player_normal_sync_mirror_from(p);
    // Anomalous `+0x07` telemetry is owned by `note_anomalous_sex` at the top of
    // `on_player_normal_sync` (single path for spawn and update, Task-11-05-08 F1);
    // the consumer (`Task-11-06` nameplate/pronoun) decides the fallback.
}

/// Builds the `0x23` tail mirror from one decoded packet — the single mapping point used
/// by both the fresh-spawn literal and [`apply_player_fields`] (no second decode path).
///
/// `stat_fd`/`stat_101` collapse to their **net** value because the client writes both
/// dwords sequentially into the same `KNpc+0x38d4` slot (`VA 0x004e2d16`, `0x004e2d28`);
/// likewise `stat_105`/`stat_109` into `KNpc+0x38d8` (`VA 0x004e2d3a`, `0x004e2d4c`). The
/// raw overwritten values stay in `S2cPlayerNormalSync` for byte-exact round-tripping.
/// The `+0xec` word is global feature state, never an entity flag.
fn player_normal_sync_mirror_from(p: &S2cPlayerNormalSync) -> PlayerNormalSyncMirror {
    PlayerNormalSyncMirror {
        attr_2_payload: p.attr_2_payload,
        attr_3_payload: p.attr_3_payload,
        feature_flags: p.feature_flags,
        player_word_ee: p.player_word_ee,
        money_candidate: p.money_candidate,
        stat_f9: p.stat_f9,
        stat_d4: p.stat_101,
        stat_d8: p.stat_109,
        tong_name_id: p.tong_name_id,
    }
}

/// `0x23` applies `+0x23` through attribute 2 (`VA 0x004e2d5b..0x004e2d6f`, the same
/// attribute that carries life in `0x25`/`0x6d`/`0x7e`). `+0x1f` is the matching 32-bit
/// maximum; the percent conversion is **inferred**, not binary-verified (U-3,
/// `Task-11-05-07` LOW-3):
///
/// - `[npc+0x38a8]` (written from `+0x1f` at `0x004e2c79`) is **recomputed** by
///   `FUN_004aa1d0` from a per-`(camp, level)` `u16` table and consumed as a base
///   value in percentage scaling (`0x511c59: cmp [eax+0x38a8],0x2710`,
///   `0x511cb3: imul ecx,[eax+0x38a8]`);
/// - the `0x25`/`0x6d` handlers write attr 1 = 100 + attr 2 = life byte, while
///   `0x23` writes attr 2 = a full dword with no attr-1 write, so the percent
///   model is an inference pending the U-3 probe.
fn player_life_percent(p: &S2cPlayerNormalSync) -> u8 {
    if p.field_1f == 0 {
        return 100;
    }
    ((u64::from(p.life) * 100) / u64::from(p.field_1f)).min(100) as u8
}

/// Converts the `0x24` wire paperdoll block (`+0x19..+0x3a`) into [`EntityEquipment`].
fn equipment_from_raw(raw: &NpcNormalEquipRaw) -> EntityEquipment {
    EntityEquipment {
        slots_19_21: raw.slots_19_21,
        packed_23: raw.packed_23,
        param_25: raw.param_25,
        equip_byte_27: raw.equip_byte_27,
        equip_word_28: raw.equip_word_28,
        equip_word_2a: raw.equip_word_2a,
        equip_word_2c: raw.equip_word_2c,
        extra_slots: raw.extra_slots,
        // TODO(FEAT-11-05A): mount/riding flag mapping is not verified in `+0x19..+0x3a`.
        is_riding: false,
    }
}
