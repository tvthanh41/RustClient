//! Action mapping and visual playback ownership.
//!
//! Maps `NpcDoing (0..=28)` to `LogicalAction` and manages visual playback contracts:
//! - States 0..=12 reflect verified action mappings; states 13..=28 map to their
//!   `KNpc::Paint` (`0x004a2574`) handler targets and dynamic-skill fallbacks.
//! - Visual playback elapsed time lives in `Model3D` / `PaperdollCharacter`.
//!
//! External task integration notes:
//! - Scene assembly and visual lifecycle are integrated via [`crate::render_bridge::WorldRenderBridge`].
//! - Combat buffs, missiles, and equipment mapping are deferred to downstream tasks
//!   (`TODO(FEAT-13-BUFFS)`, `TODO(FEAT-12-OBJECTS-MISSILES)`, `TODO(FEAT-14-EQUIP)`).
//! - Walk command pathfinding deviation is tracked under `TODO(FEAT-12-PATHFINDING)`.

use jx2_render::{AnimationClip, LogicalAction, Model3D, PaperdollCharacter};

use crate::action_duration::NPC_DOING_STATE_COUNT;
use crate::fsm::NpcDoing;

/// Assurance level of one `NpcDoing` -> `LogicalAction` entry.
///
/// `Verified` entries are proven by `KNpc::Paint` handler bodies and
/// `\settings\npcres\基本动作表.txt` action indices (`5..=12`).
/// `Approximation` is the working state for remaining states whose visual
/// identity has not yet been exhaustively audited.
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
    pub action: LogicalAction,
    /// Evidence tier of this entry.
    pub assurance: MappingAssurance,
    /// Shared paint-handler evidence.
    pub handler_evidence: &'static str,
    /// Why this label is correct and what would promote it.
    pub note: &'static str,
}

/// Returns the inventoried mapping for one simulation state.
///
/// The `action` comes from [`NpcDoing::to_logical_action`].
/// Entries for `Death`/`Corpse`/`Attack`/`Cast`/`Hurt`/`Knockdown`/`GetUp`/`Hurt2`
/// match verified paint action indices and `\settings\npcres\基本动作表.txt`;
/// remaining states stay labeled `Approximation`.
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
            "paint switch locomotion (legacy m_Doing == 1)",
            "name-matched; locomotion handler distinct from reaction VAs",
        ),
        NpcDoing::Run => (
            MappingAssurance::Approximation,
            "paint switch locomotion (legacy m_Doing == 1)",
            "name-matched; handler body uninspected",
        ),
        NpcDoing::Jump => (
            MappingAssurance::Approximation,
            "paint switch jump fallback, distinct from Run",
            "Jump = Run is an unverified fallback, not shared-destination evidence",
        ),
        NpcDoing::Death | NpcDoing::Corpse => (
            MappingAssurance::Verified,
            "entries 5/6 -> 0x004a151b/0x004a153d set action 0xa (死亡)",
            "KNpc::Paint action 0xa matches 基本动作表 row 10 (Death)",
        ),
        NpcDoing::SpecialSkill | NpcDoing::RunAttack | NpcDoing::RunAttackMagic => (
            MappingAssurance::Approximation,
            "entries 13/17/27 -> 0x004a1697/0x004a16f5/0x004a1697",
            "only entries 13/27 share a destination; Attack1 remains approximate",
        ),
        NpcDoing::Attack | NpcDoing::Cast => (
            MappingAssurance::Verified,
            "shared handler 0x004a1827 (entries 7/8) sets action 0xc (攻击1)",
            "Attack/Cast both write action 0xc matching 基本动作表 row 12 (Attack1)",
        ),
        NpcDoing::ManyAttack | NpcDoing::None2 => (
            MappingAssurance::Approximation,
            "shared handler 0x004a21c0 (entries 18/26)",
            "None2 = Attack2 is a shared-destination approximation",
        ),
        // See docs/evidence/khinh-cong-leap-trajectory.md (§4): active_cast overrides Special1..=Special3
        // with skill_res.txt AniBurst*/hold/AniEnd*; CritAttack remains the fallback when active_cast is None.
        NpcDoing::Special1 | NpcDoing::Special2 | NpcDoing::Special3 => (
            MappingAssurance::Approximation,
            "entries 14/15/16 -> 0x004a1753/0x004a17b1/0x004a17c9 (skill_res when active_cast is Some)",
            "CritAttack fallback remains valid when active_cast is None",
        ),
        NpcDoing::Special4 => (
            MappingAssurance::Approximation,
            "entry 25 -> 0x004a2139 calls 0x004ae9a0(1) and sets shadow/alpha flags",
            "special-attack CritAttack fallback without a fixed action-table row",
        ),
        NpcDoing::JumpAttack => (
            MappingAssurance::Approximation,
            "entry 19 -> 0x004a20e0 calls 0x004fb690 (mounted jump-attack dispatch)",
            "CritAttack fallback when skill/mount action lookup is not resolved",
        ),
        NpcDoing::Stall => (
            MappingAssurance::Approximation,
            "entry 21 -> 0x004a112f calls 0x004ae9a0(1) (stall pose)",
            "NormalStand fallback matching static stall idle pose",
        ),
        NpcDoing::Pet => (
            MappingAssurance::Approximation,
            "entry 28 -> 0x004a2156 calls 0x00463760 for kind == Player",
            "NormalStand fallback when no pet action override is active",
        ),
        NpcDoing::Hurt => (
            MappingAssurance::Verified,
            "legacy m_Doing == 2 -> 0x004a1473 (and entry 9 -> 0x004a2058) set action 0x5 (被击)",
            "KNpc::Paint action 0x5 matches 基本动作表 row 5 (Hurt)",
        ),
        NpcDoing::Hurt2 => (
            MappingAssurance::Verified,
            "entry 12 -> 0x004a20be sets action 0x5 (被击)",
            "KNpc::Paint action 0x5 matches 基本动作表 row 5 (Hurt)",
        ),
        NpcDoing::Block => (
            MappingAssurance::Verified,
            "legacy m_Doing == 3 -> 0x004a14b5 sets action 0x6 (格档)",
            "KNpc::Paint action 0x6 matches 基本动作表 row 6 (Block)",
        ),
        NpcDoing::Dodge => (
            MappingAssurance::Verified,
            "legacy m_Doing == 4 -> 0x004a14e8 sets action 0x7 (闪避)",
            "KNpc::Paint action 0x7 matches 基本动作表 row 7 (Dodge)",
        ),
        NpcDoing::Knockdown => (
            MappingAssurance::Verified,
            "entry 10 -> 0x004a207a sets action 0x9 (击倒)",
            "KNpc::Paint action 0x9 matches 基本动作表 row 9 (Knockdown)",
        ),
        NpcDoing::GetUp => (
            MappingAssurance::Verified,
            "entry 11 -> 0x004a209c sets action 0xb (爬起)",
            "KNpc::Paint action 0xb matches 基本动作表 row 11 (GetUp)",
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

/// All 31 inventoried mappings in `NpcDoing` discriminant order (`0..=30`).
pub fn full_action_inventory() -> [ActionMapping; NPC_DOING_STATE_COUNT] {
    let mut i = 0u8;
    let mut out = [action_mapping(NpcDoing::None); NPC_DOING_STATE_COUNT];
    while usize::from(i) < NPC_DOING_STATE_COUNT {
        out[usize::from(i)] = action_mapping(NpcDoing::from_u8(i));
        i += 1;
    }
    out
}

/// Logical actions with no `NpcDoing` producer in [`full_action_inventory`].
///
/// These targets exist in the renderer tables but are unreachable through the
/// current gameplay mapping: `FightStand` and `GuardStand`.
/// They are unsupported as clip-selection outputs, not missing renderer features.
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
/// state. Deterministic FSM action durations consume these facts;
/// no render callback may change FSM timing through this type.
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
/// `player_visual` and `visual_resources` without duplicating their error types.
/// A `None` here means "no verified timing for this clip": the caller must use
/// its explicit tracked fallback (see [`crate::action_duration`]), never invent a duration.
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
/// name gate does not load resources or validate clip existence.
/// Resource identity changes, including same-name replacement sets, are handled separately.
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
/// action resources is handled separately.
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
/// callers must verify resolution with `get_active_clip` like the builder does.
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
