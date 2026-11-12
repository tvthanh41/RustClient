//! Action mapping and visual playback ownership for `TASK-11-06-03`.
//!
//! This module owns two things and nothing else:
//!
//! 1. The complete `NpcDoing (0..28)` -> `LogicalAction` inventory, where every
//!    entry is labelled as verified, approximation or unsupported. The labels
//!    are honest about the current evidence: the shared `KNpc::Paint` switch
//!    targets at `VA 0x004a2574` in `z_unpacked.exe` prove that two states
//!    share one paint handler, but a shared destination alone does not prove
//!    that the two states look identical (for example `Sit = Attack`).
//!    Walk, Run and Jump have distinct switch destinations. Full handler-body
//!    analysis and real action-table inspection remain open, so each mapping
//!    below remains a working
//!    approximation, never a verified parity claim.
//!    (`TODO(FEAT-11-06-ANIM)`).
//! 2. The single playback contract: time lives in `Model3D` /
//!    `PaperdollCharacter` (`elapsed_ms`), clips are only set on actual
//!    identity/action transitions, mount clips are set separately, and exactly
//!    one delta policy (`sanitize_frame_delta_ms`) decides what advances time.
//!
//! What this module does **not** own:
//!
//! - Deterministic FSM durations: `TASK-11-06-04` owns them in
//!   [`crate::action_duration`], which consumes these immutable
//!   [`VisualClipMetadata`] snapshots and never calls a render function. The
//!   `total_duration_ms` field below is the input to that conversion.
//! - Relations, visibility, overheads, cache lifecycle or scene assembly
//!   (`Task-11-06-05..08`). Until that bridge exists, the helpers here are an
//!   explicitly public library API for those named sibling tasks
//!   (`TODO(FEAT-11-06-08)`); planned callers are not completed production
//!   evidence.
//! - Combat, pathfinding or inventory semantics (`TODO(FEAT-13-BUFFS)`,
//!   `TODO(FEAT-12-OBJECTS-MISSILES)`, `TODO(FEAT-14-EQUIP)`). The cmd-2 Walk
//!   deviation stays preserved: `NpcCommand::Walk` maps to `NpcDoing::Walk`
//!   even though the client handler ends in `Stand` plus separate pathfinding
//!   (`TODO(FEAT-11-06A)`). `initial_command_id` / `initial_command_params`
//!   and `last_skill_id` / `last_skill_level` stay owned by FEAT-11-05/FEAT-13;
//!   this module only reads `doing` for clip selection.
//!
//! Binary provenance: `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`,
//! `19,681,280` bytes,
//! `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
//! (private-server repack, not proof of official VNG behaviour). The `VA`
//! values below describe switch destinations, not verified clip identities.
//! Review on 2026-11-12 confirmed the indirect jump at `0x004a0ed6` and decoded
//! the 29 little-endian pointers at `0x004a2574..0x004a25e8`. Disassembling
//! those data pointers as instructions does not obscure the switch table.
//! Stronger visual parity remains unverified; see the task's dated correction.

use jx2_render::{AnimationClip, LogicalAction, Model3D, PaperdollCharacter};

use crate::fsm::NpcDoing;

/// Assurance level of one `NpcDoing` -> `LogicalAction` entry.
///
/// `Verified` is reserved for a mapping proven by both a paint-handler body
/// and a real action-table row. No entry in this task reaches it yet; the
/// variant exists so a future task can promote entries without changing the
/// type. `Approximation` is the working state: incomplete evidence is
/// recorded, but visual identity is not claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingAssurance {
    /// Proven by handler body plus real action-table evidence.
    Verified,
    /// Mapping evidence is incomplete; visual identity is unproven.
    Approximation,
    /// No gameplay mapping; the state or target has no visual producer.
    Unsupported,
}

impl MappingAssurance {
    /// `true` when this entry may drive clip selection in production.
    #[inline]
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Verified | Self::Approximation)
    }
}

/// One inventoried gameplay-to-animation mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionMapping {
    /// Source simulation state.
    pub doing: NpcDoing,
    /// Clip-selection action derived from [`NpcDoing::to_logical_action`].
    ///
    /// This is the single source of truth for the enum value; this module
    /// never duplicates the match. The assurance label is the new fact.
    pub action: LogicalAction,
    /// Evidence tier of this entry.
    pub assurance: MappingAssurance,
    /// Historical shared paint-handler evidence (`z_unpacked.exe`).
    pub handler_evidence: &'static str,
    /// Why this label is correct and what would promote it.
    pub note: &'static str,
}

/// Returns the inventoried mapping for one simulation state.
///
/// The `action` comes from [`NpcDoing::to_logical_action`] (single source of
/// truth). Every entry is currently an approximation: switch destinations and
/// incomplete mapping evidence do not establish visual identity.
/// In particular `Sit -> Attack1` (`0x004a1827`) and `Jump -> Run`
/// (Jump destination `0x004a14e8`, Run `0x004a14b5`) are unverified parity.
pub fn action_mapping(doing: NpcDoing) -> ActionMapping {
    let action = doing.to_logical_action();
    let (assurance, handler_evidence, note) = match doing {
        NpcDoing::None => (
            MappingAssurance::Approximation,
            "paint switch entry 0, no dedicated handler cited",
            "idle fallback; promote with a real NormalStand action-table row",
        ),
        NpcDoing::Stand => (
            MappingAssurance::Approximation,
            "paint switch entry 1, NormalStand table row",
            "name-matched but handler body uninspected; stays approximation",
        ),
        NpcDoing::Walk => (
            MappingAssurance::Approximation,
            "paint switch entry 2 -> 0x004a1473",
            "name-matched; dedicated destination does not prove clip identity",
        ),
        NpcDoing::Run => (
            MappingAssurance::Approximation,
            "paint switch entry 3 -> 0x004a14b5",
            "name-matched; handler body uninspected",
        ),
        NpcDoing::Jump => (
            MappingAssurance::Approximation,
            "paint switch entry 4 -> 0x004a14e8, distinct from Run",
            "Jump = Run is an unverified fallback, not shared-destination evidence",
        ),
        NpcDoing::Skill
        | NpcDoing::Magic
        | NpcDoing::SpecialSkill
        | NpcDoing::RunAttack
        | NpcDoing::RunAttackMagic => (
            MappingAssurance::Approximation,
            "entries 5/6/13/17/27 -> 0x004a151b/0x004a153d/0x004a1697/0x004a16f5/0x004a1697",
            "only entries 13/27 share a destination; five-state mapping remains approximate",
        ),
        NpcDoing::Attack | NpcDoing::Sit => (
            MappingAssurance::Approximation,
            "shared handler 0x004a1827 (entries 7/8)",
            "Sit = Attack1 is a shared-destination approximation, not proven parity",
        ),
        NpcDoing::ManyAttack | NpcDoing::None2 => (
            MappingAssurance::Approximation,
            "shared handler 0x004a21c0 (entries 18/26)",
            "None2 = Attack2 is a shared-destination approximation",
        ),
        NpcDoing::Special1
        | NpcDoing::Special2
        | NpcDoing::Special3
        | NpcDoing::Special4
        | NpcDoing::JumpAttack => (
            MappingAssurance::Approximation,
            "CritAttack group, no per-state handler body cited",
            "special-attack grouping is an approved approximation",
        ),
        NpcDoing::Stall | NpcDoing::Idle | NpcDoing::Pet => (
            MappingAssurance::Approximation,
            "NormalStand fallback, no dedicated action row",
            "stall/idle/pet have no verified stand clip; fallback is explicit",
        ),
        NpcDoing::Hurt => (
            MappingAssurance::Approximation,
            "Hurt paint handler, name-matched",
            "name-matched; handler body uninspected",
        ),
        NpcDoing::Death => (
            MappingAssurance::Approximation,
            "Death paint handler, name-matched",
            "name-matched; handler body uninspected",
        ),
        NpcDoing::Defense => (
            MappingAssurance::Approximation,
            "Block paint handler, name-matched",
            "name-matched; handler body uninspected",
        ),
        NpcDoing::Revive | NpcDoing::MovePos => (
            MappingAssurance::Approximation,
            "shared handler 0x004a1567 (entries 20/22)",
            "MovePos = GetUp is a shared-destination approximation",
        ),
        NpcDoing::KnockBack | NpcDoing::Drag => (
            MappingAssurance::Approximation,
            "shared handler 0x004a15fc (entries 23/24)",
            "Drag = Knockback is a shared-destination approximation",
        ),
    };
    ActionMapping {
        doing,
        action,
        assurance,
        handler_evidence,
        note,
    }
}

/// All 29 inventoried mappings in `NpcDoing` discriminant order (`0..=28`).
pub fn full_action_inventory() -> [ActionMapping; 29] {
    let mut i = 0u8;
    let mut out = [action_mapping(NpcDoing::None); 29];
    while i < 29 {
        out[i as usize] = action_mapping(NpcDoing::from_u8(i));
        i += 1;
    }
    out
}

/// Logical actions with no `NpcDoing` producer in [`full_action_inventory`].
///
/// These targets exist in the renderer tables but are unreachable through the
/// current gameplay mapping: `FightStand`, `GuardStand`, `Dodge` and
/// `Knockdown`. They are unsupported as clip-selection outputs of this task,
/// not missing renderer features.
pub fn unmapped_logical_actions() -> Vec<LogicalAction> {
    let mut produced = [false; 15];
    for entry in full_action_inventory() {
        produced[logical_action_index(entry.action)] = true;
    }
    all_logical_actions()
        .into_iter()
        .filter(|a| !produced[logical_action_index(*a)])
        .collect()
}

fn logical_action_index(action: LogicalAction) -> usize {
    match action {
        LogicalAction::FightStand => 0,
        LogicalAction::GuardStand => 1,
        LogicalAction::NormalStand => 2,
        LogicalAction::Walk => 3,
        LogicalAction::Run => 4,
        LogicalAction::Hurt => 5,
        LogicalAction::Block => 6,
        LogicalAction::Dodge => 7,
        LogicalAction::Knockback => 8,
        LogicalAction::Knockdown => 9,
        LogicalAction::Death => 10,
        LogicalAction::GetUp => 11,
        LogicalAction::Attack1 => 12,
        LogicalAction::Attack2 => 13,
        LogicalAction::CritAttack => 14,
    }
}

fn all_logical_actions() -> Vec<LogicalAction> {
    vec![
        LogicalAction::FightStand,
        LogicalAction::GuardStand,
        LogicalAction::NormalStand,
        LogicalAction::Walk,
        LogicalAction::Run,
        LogicalAction::Hurt,
        LogicalAction::Block,
        LogicalAction::Dodge,
        LogicalAction::Knockback,
        LogicalAction::Knockdown,
        LogicalAction::Death,
        LogicalAction::GetUp,
        LogicalAction::Attack1,
        LogicalAction::Attack2,
        LogicalAction::CritAttack,
    ]
}

/// Immutable verified clip/frame/speed metadata for one selected action.
///
/// Built from a real [`AnimationClip`] plus the registry's `speed_percent`.
/// It is a plain snapshot: it never advances time and never mutates FSM
/// state. `Task-11-06-04` consumes these facts to prepare deterministic FSM
/// durations; no render callback may change FSM timing through this type.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualClipMetadata {
    /// Action whose table selected the clip.
    pub action: LogicalAction,
    /// Clip name inside the `.ani` set (for example `"站立01"`).
    pub clip_name: String,
    /// Frame count of the selected clip.
    pub num_frames: u32,
    /// Per-frame interval in milliseconds.
    pub frame_interval_ms: f32,
    /// `num_frames * frame_interval_ms` for skeletal/morph clips.
    pub total_duration_ms: f32,
    /// Playback speed percentage from the `npcres` resolution.
    pub speed_percent: u32,
}

/// Builds immutable metadata for one real clip, or `None` when the clip has
/// no renderer-usable timing.
///
/// Rejects auxiliary/unknown tracks, zero-frame clips and non-positive or
/// non-finite intervals/durations, mirroring the admission gates in
/// `player_visual` (`TASK-11-06-19`) and `visual_resources`
/// (`TASK-11-06-10`) without duplicating their error types. A `None` here
/// means "no verified timing for this clip": the caller must use its explicit
/// tracked fallback (see [`crate::action_duration`]), never invent a duration.
pub fn clip_metadata_from_clip(
    action: LogicalAction,
    clip: &AnimationClip,
    speed_percent: u32,
) -> Option<VisualClipMetadata> {
    let (num_frames, frame_interval_ms) = match &clip.track {
        jx2_render::AnimationTrackData::Skeletal(t) => (t.num_frames, t.frame_interval),
        jx2_render::AnimationTrackData::VertexMorph(t) => (t.num_frames, t.frame_interval),
        jx2_render::AnimationTrackData::Auxiliary(_)
        | jx2_render::AnimationTrackData::Unknown { .. } => return None,
    };
    if num_frames == 0 {
        return None;
    }
    if !frame_interval_ms.is_finite() || frame_interval_ms <= 0.0 {
        return None;
    }
    let total_duration_ms = num_frames as f32 * frame_interval_ms;
    if !total_duration_ms.is_finite() || total_duration_ms <= 0.0 {
        return None;
    }
    Some(VisualClipMetadata {
        action,
        clip_name: clip.name.clone(),
        num_frames,
        frame_interval_ms,
        total_duration_ms,
        speed_percent,
    })
}

/// Single policy for frame-time deltas.
///
/// Zero, negative and non-finite deltas never advance nor rewind playback;
/// they evaluate to `0.0`. Collection (`evaluate_pose`, scene flattening,
/// overhead projection) never advances time on its own: only the
/// `advance_*` helpers below consume this policy.
#[inline]
pub fn sanitize_frame_delta_ms(dt_ms: f32) -> f32 {
    if !dt_ms.is_finite() || dt_ms <= 0.0 {
        0.0
    } else {
        dt_ms
    }
}

/// Advances one standalone NPC model by a sanitized delta.
///
/// A `0.0` result from [`sanitize_frame_delta_ms`] is a no-op, so collecting
/// a scene at an arbitrary rate cannot perturb the pose. Playback state stays
/// on the model (`active_clip`, `elapsed_ms`); this helper stores no mirror.
pub fn advance_model(model: &mut Model3D, dt_ms: f32) {
    let dt = sanitize_frame_delta_ms(dt_ms);
    if dt > 0.0 {
        model.update(dt);
    }
}

/// Advances one player paperdoll by a sanitized delta.
///
/// Mount animation advances with the same delta; body/head/leg parts are
/// synchronized inside [`PaperdollCharacter::update`] without double-counting
/// `elapsed_ms` (parts receive `update(0.0)` after the shared advance).
pub fn advance_paperdoll(character: &mut PaperdollCharacter, dt_ms: f32) {
    let dt = sanitize_frame_delta_ms(dt_ms);
    if dt > 0.0 {
        character.update(dt);
    }
}

/// `true` when the requested clip differs from the active one.
///
/// Clip selection must use this gate: calling `set_clip` every frame resets
/// `elapsed_ms` and restarts playback. Only an actual identity/action
/// transition may switch clips.
#[inline]
pub fn should_switch_clip(active_clip: Option<&str>, next_clip: &str) -> bool {
    active_clip != Some(next_clip)
}

/// Sets a standalone model clip only when it actually changes.
///
/// Returns `true` when the clip switched (and playback restarted by design),
/// `false` when the requested clip was already active (playback untouched).
/// The caller must first load and validate the matching animation set; this
/// name gate does not load resources or validate clip existence. Task-11-06-08
/// owns resource identity changes, including same-name replacement sets that
/// require rebinding the bone map or rebuilding the model.
pub fn set_model_clip_if_changed(model: &mut Model3D, clip_name: &str) -> bool {
    if should_switch_clip(model.active_clip.as_deref(), clip_name) {
        model.set_clip(clip_name);
        true
    } else {
        false
    }
}

/// Sets a paperdoll body clip (head/body/leg) only when it actually changes.
///
/// Mount clips are separate: this never touches `character.mount`. Use
/// [`set_mount_clip_if_changed`] for the mount's own animation set.
/// Head/body/leg must already contain the requested clip in their validated
/// animation sets. This helper only gates the name change; loading replacement
/// action resources belongs to Task-11-06-08.
pub fn set_paperdoll_body_clip_if_changed(
    character: &mut PaperdollCharacter,
    clip_name: &str,
) -> bool {
    let active = character
        .body
        .as_ref()
        .and_then(|b| b.active_clip.as_deref());
    if should_switch_clip(active, clip_name) {
        character.set_clip(clip_name);
        true
    } else {
        false
    }
}

/// Sets a mount clip only when it actually changes.
///
/// Body/head/leg clips are untouched. A missing mount is `false` (nothing to
/// switch); an unknown clip name is still stored by `Model3D::set_clip`, so
/// callers must verify resolution with `get_active_clip` like the builder
/// does (`TASK-11-06-02`).
pub fn set_mount_clip_if_changed(character: &mut PaperdollCharacter, clip_name: &str) -> bool {
    let Some(mount) = character.mount.as_mut() else {
        return false;
    };
    if should_switch_clip(mount.active_clip.as_deref(), clip_name) {
        mount.set_clip(clip_name);
        true
    } else {
        false
    }
}
