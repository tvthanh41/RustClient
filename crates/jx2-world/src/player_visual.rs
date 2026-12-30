//! Player paperdoll CPU construction.
//!
//! Body-figure selection maps the 4 figure IDs to character body types:
//! - 0: Standard male (`STR_G_MAN_STD`, sex 1)
//! - 1: Strong male (`STR_G_MAN_STRONG`, sex 1)
//! - 2: Sexy female (`STR_G_WOMAN_SEXY`, sex 2)
//! - 3: Amoretto female (`STR_G_WOMAN_AMORETTO`, sex 2)
//!
//! Out-of-range figure IDs fall back to `StandardMale`.
//!
//! Wire equipment row IDs (`EntityEquipment::ids`) are resolved via
//! `NpcResRegistry::resolve_player_paperdoll_by_ids`.
//! Scene assembly and visual lifecycle are integrated via [`crate::render_bridge::WorldRenderBridge`].

use std::sync::Arc;

use jx2_render::{
    AnimationSetFile, AnimationTrackData, CharacterBodyType, LogicalAction, MeshFile, Model3D,
    NpcResRegistry, PaperdollCharacter, PartMeshRef, PlayerEquipmentIds,
    PlayerPaperdollResolvedRes,
};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityEquipment, WorldEntity};
use crate::error::{PlayerPartKind, PlayerVisualError, WorldError};
use crate::visual_resources::{AssetLoadError, NpcVisualCache, ResolvedTextureSource};
use crate::visual_validation::{
    matrix_nonfinite_reason, pose_nonfinite_reason, socket_nonfinite_reason,
};

/// Highest body-figure id accepted (0..=3).
pub const MAX_VERIFIED_FIGURE: u8 = 3;

/// Maps a verified wire body-figure id to its `CharacterBodyType`.
///
/// Returns `None` for ids `> 3`; callers must apply the factory default
/// ([`CharacterBodyType::StandardMale`]) through [`select_player_body`].
pub fn body_type_for_figure(figure: u8) -> Option<CharacterBodyType> {
    match figure {
        // STR_G_MAN_STD (`0x009072a8`)
        0 => Some(CharacterBodyType::StandardMale),
        // STR_G_MAN_STRONG (`0x009073a8`)
        1 => Some(CharacterBodyType::MuscularMale),
        // STR_G_WOMAN_SEXY (`0x009074a8`)
        2 => Some(CharacterBodyType::SexyFemale),
        // STR_G_WOMAN_AMORETTO (`0x009075a8`)
        3 => Some(CharacterBodyType::PetiteFemale),
        _ => None,
    }
}

/// Sex byte the factory stamps for a figure id.
///
/// Figures `0`/`1` are male (`1`), figures `2`/`3` are female (`2`); an
/// out-of-range figure falls back to default `1`.
pub fn sex_for_figure(figure: u8) -> u8 {
    match figure {
        2 | 3 => 2,
        _ => 1,
    }
}

/// Resolved player appearance identity for one entity.
///
/// The raw wire bytes are preserved so a caller can report an inconsistent
/// packet without the display layer rewriting simulation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBodySelection {
    /// Body template selected by the verified figure table.
    pub body_type: CharacterBodyType,
    /// Raw `0x23` `+0x08` figure byte as received.
    pub figure: u8,
    /// `true` when `figure > 3`, so the factory default `figure 0` applied.
    pub unknown_figure: bool,
    /// Raw `0x23` `+0x07` sex byte as received; never rewritten.
    pub wire_sex: u8,
    /// Sex the factory derives from this figure (`1` or `2`).
    pub implied_sex: u8,
    /// `true` when `wire_sex != implied_sex`.
    pub sex_conflict: bool,
}

/// Selects the body template for one entity identity.
///
/// The figure id decides the body; a disagreeing sex byte is reported through
/// [`PlayerBodySelection::sex_conflict`] and never changes the selection,
/// matching the factory that derives sex from the figure.
pub fn select_player_body(figure: u8, wire_sex: u8) -> PlayerBodySelection {
    let implied_sex = sex_for_figure(figure);
    PlayerBodySelection {
        body_type: body_type_for_figure(figure).unwrap_or(CharacterBodyType::StandardMale),
        figure,
        unknown_figure: figure > MAX_VERIFIED_FIGURE,
        wire_sex,
        implied_sex,
        sex_conflict: wire_sex != implied_sex,
    }
}

/// Summary of nonzero legacy raw appearance words on `EntityEquipment` for diagnostics.
///
/// `raw_words_present` counts nonzero legacy `S2C 0x24` raw words (distinct from
/// `EntityEquipment::ids`, which drives `resolve_player_paperdoll_by_ids`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerEquipmentNote {
    /// Number of nonzero raw appearance words carried by the entity.
    pub raw_words_present: usize,
    /// `true` when nonzero legacy raw words are present on `EntityEquipment`.
    pub unmapped_raw_equipment: bool,
}

impl PlayerEquipmentNote {
    /// Counts the nonzero raw appearance words of `equipment`.
    pub fn from_equipment(equipment: &EntityEquipment) -> Self {
        let mut count = equipment
            .slots_19_21
            .iter()
            .filter(|word| **word != 0)
            .count();
        count += equipment
            .extra_slots
            .iter()
            .filter(|word| **word != 0)
            .count();
        for word in [
            equipment.packed_23,
            equipment.param_25 as u16,
            equipment.equip_byte_27 as u16,
            equipment.equip_word_28 as u16,
            equipment.equip_word_2a as u16,
            equipment.equip_word_2c as u16,
        ] {
            if word != 0 {
                count += 1;
            }
        }
        Self {
            raw_words_present: count,
            unmapped_raw_equipment: count > 0,
        }
    }
}

/// Inputs for one player paperdoll build.
///
/// Use [`PlayerVisualRequest::from_entity`] so the live entity's identity,
/// mount state, equipment and action stay the single source of truth.
#[derive(Debug, Clone)]
pub struct PlayerVisualRequest<'a> {
    /// Raw `0x23` `+0x08` body-figure byte.
    pub figure: u8,
    /// Raw `0x23` `+0x07` sex byte.
    pub sex: u8,
    /// Mount state (`KNpc+0x2f0`, mirrored by `EntityEquipment::is_riding`).
    pub mounted: bool,
    /// Player equipment state (`ids` drives paperdoll resolution; raw words feed diagnostics).
    pub equipment: &'a EntityEquipment,
    /// Action whose clip and animation set are selected.
    pub action: LogicalAction,
    /// Optional skill `.ani` clip name override (`skill_res.txt`).
    pub skill_clip: Option<String>,
    /// Optional animation speed percentage override (`AniPlaySpeed`).
    pub speed_percent_override: Option<u32>,
}

impl<'a> PlayerVisualRequest<'a> {
    /// Builds a request from the authoritative entity.
    pub fn from_entity(entity: &'a WorldEntity) -> Self {
        Self {
            figure: entity.figure,
            sex: entity.sex,
            mounted: entity.equipment.is_riding,
            equipment: &entity.equipment,
            action: entity.doing.to_logical_action(),
            skill_clip: None,
            speed_percent_override: None,
        }
    }

    /// Row ids for the registry: mount state follows `mounted`, coats are always shown (U-22-33B-1).
    fn equipment_ids(&self) -> PlayerEquipmentIds {
        let mut ids = self.equipment.ids;
        ids.show_coat = true;
        ids.horse = match (self.mounted, ids.horse) {
            (false, _) => 0,
            (true, h) if h > 0 => h,
            (true, _) => 1,
        };
        ids
    }
}

/// Mount composition facts for one player paperdoll.
///
/// Verified against `docs/evidence/model-transform-mount-and-override.md` (`SetHorse`
/// `0x005f2f90`, `ApplyTransformToSlot` `0x005f2e80`): slots `0..=3` (head, body, leg,
/// mount) are peer `KRUModel` entries that share the identical root world transform with
/// no mount socket (`rider_anchor_is_root = true`), while seated posture and elevation are
/// authored directly in the mounted `.ani` tracks (`有坐骑行为关联表`). Real horse mount
/// meshes (`RD_HORSE_*` / `zuoji-*` / `ma_0*`) report an empty socket list; if a custom
/// mesh exposes `s_rider` or `Bone01`, `PaperdollCharacter::update` uses it instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMountComposition {
    /// Resolved mount mesh path; empty when the entity is not mounted.
    pub mount_mesh_path: String,
    /// Clip assigned to the mount's own animation set; empty when not mounted.
    pub mount_clip: String,
    /// Rider socket present on the mount mesh (`s_rider` or `Bone01`), if any.
    pub rider_socket: Option<String>,
    /// `true` when no rider socket exists, so character parts anchor at the
    /// paperdoll root transform (the verified behaviour for real horse mounts).
    pub rider_anchor_is_root: bool,
}

impl PlayerMountComposition {
    /// Composition for an unmounted entity.
    fn unmounted() -> Self {
        Self {
            mount_mesh_path: String::new(),
            mount_clip: String::new(),
            rider_socket: None,
            rider_anchor_is_root: false,
        }
    }
}

/// CPU-assembled player paperdoll plus the identity/report facts used to build it.
#[derive(Debug, Clone)]
pub struct PlayerVisualModel {
    /// Head, body, leg, mount and weapon models with resolved transforms.
    pub paperdoll: PaperdollCharacter,
    /// Registry resolution that produced the part set.
    pub resolved: PlayerPaperdollResolvedRes,
    /// Body identity selection derived from the wire figure/sex bytes.
    pub selection: PlayerBodySelection,
    /// Diagnostic count of legacy raw appearance words carried by `EntityEquipment`.
    pub equipment_note: PlayerEquipmentNote,
    /// Mount composition and the rider anchor actually in effect.
    pub mount: PlayerMountComposition,
    /// Resolved `(cache_hash, source)` per-subset texture entries across all loaded parts.
    pub resolved_textures: Vec<(u32, ResolvedTextureSource)>,
}

/// Builds a player paperdoll on the CPU from real VFS assets.
///
/// Steps: figure selection, equipment-ID paperdoll resolution
/// (`resolve_player_paperdoll_by_ids`), `mesh`/`mtl` and body/mount animation reads, per-part `Model3D` construction, clip
/// assignment (mount clips are set on the mount separately because
/// [`PaperdollCharacter::set_clip`] only touches head/body/leg), then one
/// `update(0.0)` to establish part and socket transforms.
///
/// A missing/corrupt part yields [`PlayerVisualError`] naming the body and part;
/// registry/table resolution failure stays [`WorldError::Render`]. Mounting
/// preserves the logical action but selects the mounted action table, which
/// can change the body animation path and clip as well as adding the mount.
pub fn build_player_visual(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    request: &PlayerVisualRequest<'_>,
) -> Result<PlayerVisualModel, WorldError> {
    let mut cache = NpcVisualCache::new();
    build_player_visual_cached(vfs, registry, request, &mut cache)
}

/// Builds a player paperdoll on the CPU using a shared [`NpcVisualCache`] for parsed `.mesh`,
/// `.mtl`, `.ani`, and resolved `.mtl` textures.
pub(crate) fn build_player_visual_cached(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    request: &PlayerVisualRequest<'_>,
    cache: &mut NpcVisualCache,
) -> Result<PlayerVisualModel, WorldError> {
    match build_player_visual_inner(vfs, registry, request, cache) {
        Ok(model) => Ok(model),
        Err(
            err @ WorldError::PlayerVisual(
                PlayerVisualError::Missing { .. }
                | PlayerVisualError::Corrupt { .. }
                | PlayerVisualError::UnknownClip { .. }
                | PlayerVisualError::InvalidAnimationTiming { .. },
            ),
        ) if request.skill_clip.is_some() => {
            tracing::warn!(
                skill_clip = ?request.skill_clip,
                error = %err,
                "skill clip override failed to load; falling back to default action clip"
            );
            let fallback = PlayerVisualRequest {
                skill_clip: None,
                speed_percent_override: None,
                ..request.clone()
            };
            build_player_visual_inner(vfs, registry, &fallback, cache)
        }
        Err(err) => Err(err),
    }
}

/// Returns `true` when all `.ani` files required for a player animation-only clip switch
/// are already resident in `VisualAssetCache` (zero VFS reads or `.ani` parses needed).
pub(crate) fn player_clip_switch_is_cached(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    cache: &NpcVisualCache,
    request: &PlayerVisualRequest<'_>,
    has_mount: bool,
) -> bool {
    let selection = select_player_body(request.figure, request.sex);
    let ids = request.equipment_ids();
    let Ok(resolved) = registry.resolve_player_action_with_clip_override(
        vfs,
        selection.body_type,
        ids.weapon,
        has_mount,
        request.action,
        request.skill_clip.as_deref(),
    ) else {
        return false;
    };
    if !cache.has_animation(&resolved.body_ani_path) {
        return false;
    }
    if has_mount {
        resolved
            .mount_ani_path
            .as_deref()
            .is_some_and(|mount_path| cache.has_animation(mount_path))
    } else {
        true
    }
}

/// Switches a player paperdoll's active action clips in-place when body type, mount state,
/// and equipment slots are unchanged; swaps only cached `.ani` clips without rebuilding meshes
/// or textures.
pub(crate) fn switch_player_visual_action(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    cache: &mut NpcVisualCache,
    request: &PlayerVisualRequest<'_>,
    snap_to_end: bool,
    paperdoll: &mut PaperdollCharacter,
    mount: &mut PlayerMountComposition,
) -> Result<(), WorldError> {
    match switch_player_visual_action_inner(
        vfs,
        registry,
        cache,
        request,
        snap_to_end,
        paperdoll,
        mount,
    ) {
        Ok(()) => Ok(()),
        Err(
            err @ WorldError::PlayerVisual(
                PlayerVisualError::Missing { .. }
                | PlayerVisualError::Corrupt { .. }
                | PlayerVisualError::UnknownClip { .. }
                | PlayerVisualError::InvalidAnimationTiming { .. },
            ),
        ) if request.skill_clip.is_some() => {
            tracing::warn!(
                skill_clip = ?request.skill_clip,
                error = %err,
                "skill clip override failed on fast path; falling back to default action clip"
            );
            let fallback = PlayerVisualRequest {
                skill_clip: None,
                speed_percent_override: None,
                ..request.clone()
            };
            switch_player_visual_action_inner(
                vfs,
                registry,
                cache,
                &fallback,
                snap_to_end,
                paperdoll,
                mount,
            )
        }
        Err(err) => Err(err),
    }
}

fn switch_player_visual_action_inner(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    cache: &mut NpcVisualCache,
    request: &PlayerVisualRequest<'_>,
    snap_to_end: bool,
    paperdoll: &mut PaperdollCharacter,
    mount: &mut PlayerMountComposition,
) -> Result<(), WorldError> {
    let selection = select_player_body(request.figure, request.sex);
    let body_type = selection.body_type;
    let body_name = body_type.as_str();
    let ids = request.equipment_ids();
    let action_res = registry.resolve_player_action_with_clip_override(
        vfs,
        body_type,
        ids.weapon,
        paperdoll.mount.is_some(),
        request.action,
        request.skill_clip.as_deref(),
    )?;

    let body_ani = match load_animation(
        cache,
        vfs,
        body_name,
        PlayerPartKind::Body,
        &action_res.body_ani_path,
    ) {
        Ok(ani) => ani,
        // See docs/evidence/mounted-combat-reaction-missing-ani-eviction.md (§2, KNpcRes::SetAction 0x005f265b..0x005f2668)
        Err(WorldError::PlayerVisual(PlayerVisualError::Missing { path, .. }))
            if request.skill_clip.is_none() =>
        {
            tracing::debug!(
                body_type = body_name,
                action = ?request.action,
                path = %path,
                "player action body .ani missing; preserving active clip"
            );
            return Ok(());
        }
        Err(err) => return Err(err),
    };
    let body_clip = resolve_clip_name(
        &body_ani,
        &action_res.body_ani_path,
        request.skill_clip.is_some(),
    );
    if let Err(err) = require_usable_clip(body_name, PlayerPartKind::Body, &body_ani, &body_clip) {
        cache.evict_animation(&action_res.body_ani_path);
        return Err(err);
    }
    if body_ani.find_clip(&body_clip).is_none() {
        return Err(PlayerVisualError::UnknownClip {
            body_type: body_name.to_string(),
            part: PlayerPartKind::Body,
            clip: body_clip,
            available: body_ani.clip_count(),
        }
        .into());
    }

    let mount_update = if paperdoll.mount.is_some() {
        let mount_path = action_res.mount_ani_path.as_deref().ok_or_else(|| {
            PlayerVisualError::MissingAnimationPath {
                body_type: body_name.to_string(),
                part: PlayerPartKind::Mount,
            }
        })?;
        match load_animation(cache, vfs, body_name, PlayerPartKind::Mount, mount_path) {
            Ok(mount_ani) => {
                let mount_clip =
                    resolve_clip_name(&mount_ani, mount_path, request.skill_clip.is_some());
                if let Err(err) =
                    require_usable_clip(body_name, PlayerPartKind::Mount, &mount_ani, &mount_clip)
                {
                    cache.evict_animation(mount_path);
                    return Err(err);
                }
                if mount_ani.find_clip(&mount_clip).is_none() {
                    return Err(PlayerVisualError::UnknownClip {
                        body_type: body_name.to_string(),
                        part: PlayerPartKind::Mount,
                        clip: mount_clip,
                        available: mount_ani.clip_count(),
                    }
                    .into());
                }
                Some((mount_path, mount_ani, mount_clip))
            }
            // See docs/evidence/mounted-combat-reaction-missing-ani-eviction.md (§2, KNpcRes::SetAction 0x005f2664)
            Err(WorldError::PlayerVisual(PlayerVisualError::Missing { path, .. }))
                if request.skill_clip.is_none() =>
            {
                tracing::debug!(
                    body_type = body_name,
                    action = ?request.action,
                    path = %path,
                    "player action mount .ani missing; preserving active mount clip"
                );
                None
            }
            Err(err) => return Err(err),
        }
    } else {
        None
    };

    let mut candidate = paperdoll.clone();
    let looping = request.action.is_looping();
    candidate.speed_percent = match request.speed_percent_override {
        Some(pct) if pct > 0 => (action_res.speed_percent as f32) * (pct as f32 / 100.0),
        _ => action_res.speed_percent as f32,
    };

    let same_body_clip = looping
        && [&candidate.body, &candidate.head, &candidate.leg]
            .into_iter()
            .flatten()
            .next()
            .is_some_and(|part| {
                part.anim_set
                    .as_ref()
                    .is_some_and(|a| Arc::ptr_eq(a, &body_ani))
                    && part.active_clip.as_deref() == Some(body_clip.as_str())
            });
    if !same_body_clip {
        for part in [&mut candidate.head, &mut candidate.body, &mut candidate.leg]
            .into_iter()
            .flatten()
        {
            part.anim_set = Some(Arc::clone(&body_ani));
            part.set_clip(&body_clip);
        }
        candidate.elapsed_ms = 0.0;
    }

    let mut next_mount_clip = None;
    if let (Some(mount_model), Some((_, mount_ani, mount_clip))) =
        (&mut candidate.mount, mount_update.as_ref())
    {
        let same_mount_clip = looping
            && mount_model
                .anim_set
                .as_ref()
                .is_some_and(|a| Arc::ptr_eq(a, mount_ani))
            && mount_model.active_clip.as_deref() == Some(mount_clip.as_str());
        if !same_mount_clip {
            mount_model.anim_set = Some(Arc::clone(mount_ani));
            mount_model.set_clip(mount_clip);
        }
        next_mount_clip = Some(mount_clip.clone());
    }

    candidate.set_looping(looping);
    if snap_to_end {
        candidate.snap_to_end();
    }
    candidate.update(0.0);
    if let Err(err) = validate_composed_pose(&candidate, body_name) {
        // Resolve full part mesh paths only on the rare pose-validation failure path.
        if let Ok(resolved) = registry.resolve_player_paperdoll_with_clip_override(
            vfs,
            body_type,
            &ids,
            request.action,
            request.skill_clip.as_deref(),
        ) {
            evict_failed_pose_resources(
                cache,
                &resolved,
                mount_update.as_ref().map(|(path, _, _)| *path),
                &err,
            );
        } else {
            cache.evict_animation(&action_res.body_ani_path);
            if let Some((mount_path, _, _)) = mount_update.as_ref() {
                cache.evict_animation(mount_path);
            }
        }
        return Err(err);
    }

    *paperdoll = candidate;
    if let Some(clip) = next_mount_clip {
        mount.mount_clip = clip;
    }
    Ok(())
}

fn build_player_visual_inner(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    request: &PlayerVisualRequest<'_>,
    cache: &mut NpcVisualCache,
) -> Result<PlayerVisualModel, WorldError> {
    let selection = select_player_body(request.figure, request.sex);
    if selection.unknown_figure || selection.sex_conflict {
        tracing::debug!(
            figure = selection.figure,
            wire_sex = selection.wire_sex,
            implied_sex = selection.implied_sex,
            unknown_figure = selection.unknown_figure,
            sex_conflict = selection.sex_conflict,
            body_type = selection.body_type.as_str(),
            "player body selected from the verified figure table despite an anomalous identity byte"
        );
    }
    let equipment_note = PlayerEquipmentNote::from_equipment(request.equipment);

    let body_type = selection.body_type;
    let body_name = body_type.as_str();
    let ids = request.equipment_ids();
    let mut resolved = registry.resolve_player_paperdoll_with_clip_override(
        vfs,
        body_type,
        &ids,
        request.action,
        request.skill_clip.as_deref(),
    )?;

    // Head/body/leg parts are required unless the slot is suppressed by a coat override
    // (`coat_* < 0`); mount is required when mounted. Weapon sides stay legitimately optional.
    let suppressed = |coat: i16| coat < 0;
    if !suppressed(ids.coat_head) {
        require_part(resolved.head.as_ref(), body_name, PlayerPartKind::Head)?;
    }
    if !suppressed(ids.coat_body) {
        require_part(resolved.body.as_ref(), body_name, PlayerPartKind::Body)?;
    }
    if !suppressed(ids.coat_leg) {
        require_part(resolved.leg.as_ref(), body_name, PlayerPartKind::Leg)?;
    }
    if request.mounted {
        require_part(resolved.mount.as_ref(), body_name, PlayerPartKind::Mount)?;
    }

    let is_mounted = resolved.mount.is_some();
    let (body_ani, body_ani_path, body_used_fallback) = load_player_action_animation_with_fallback(
        cache,
        vfs,
        registry,
        request,
        is_mounted,
        PlayerPartKind::Body,
        &resolved.body_ani_path,
    )?;
    resolved.body_ani_path = body_ani_path;
    let body_clip = resolve_clip_name(
        &body_ani,
        &resolved.body_ani_path,
        request.skill_clip.is_some(),
    );
    // A finite bind pose does not prove a usable clip: `Model3D` falls back to
    // the bind pose when the selected clip has no frames or a non-positive
    // interval; non-finite timing is also unusable and must be checked directly.
    // Head and leg share this body animation.
    if let Err(err) = require_usable_clip(body_name, PlayerPartKind::Body, &body_ani, &body_clip) {
        cache.evict_animation(&resolved.body_ani_path);
        return Err(err);
    }
    let body_ani = Some(body_ani);

    let mut paperdoll = PaperdollCharacter::new();
    let mut mount_composition = PlayerMountComposition::unmounted();
    let mut resolved_textures = Vec::new();
    paperdoll.speed_percent = match request.speed_percent_override {
        Some(pct) if pct > 0 => (resolved.speed_percent as f32) * (pct as f32 / 100.0),
        _ => resolved.speed_percent as f32,
    };

    if let Some(part) = &resolved.head {
        let (model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::Head,
            part,
            body_ani.clone(),
            Some(&body_clip),
        )?;
        resolved_textures.extend(part_textures);
        paperdoll.head = Some(model);
    }
    if let Some(part) = &resolved.body {
        let (model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::Body,
            part,
            body_ani.clone(),
            Some(&body_clip),
        )?;
        resolved_textures.extend(part_textures);
        paperdoll.body = Some(model);
    }
    if let Some(part) = &resolved.leg {
        let (model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::Leg,
            part,
            body_ani,
            Some(&body_clip),
        )?;
        resolved_textures.extend(part_textures);
        paperdoll.leg = Some(model);
    }
    if let Some(part) = &resolved.mount {
        let mount_path = resolved.mount_ani_path.as_deref().ok_or_else(|| {
            PlayerVisualError::MissingAnimationPath {
                body_type: body_name.to_string(),
                part: PlayerPartKind::Mount,
            }
        })?;
        let (mount_ani, mount_ani_path, _) = load_player_action_animation_with_fallback(
            cache,
            vfs,
            registry,
            request,
            true,
            PlayerPartKind::Mount,
            mount_path,
        )?;
        let mount_path = resolved.mount_ani_path.insert(mount_ani_path).as_str();
        let mount_clip = resolve_clip_name(&mount_ani, mount_path, request.skill_clip.is_some());
        if let Err(err) =
            require_usable_clip(body_name, PlayerPartKind::Mount, &mount_ani, &mount_clip)
        {
            cache.evict_animation(mount_path);
            return Err(err);
        }
        let mount_ani = Some(mount_ani);
        let (mount_model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::Mount,
            part,
            mount_ani,
            Some(&mount_clip),
        )?;
        resolved_textures.extend(part_textures);
        let rider_socket = mount_rider_socket(&mount_model.mesh);
        mount_composition = PlayerMountComposition {
            mount_mesh_path: part.mesh_path.clone(),
            mount_clip,
            rider_anchor_is_root: rider_socket.is_none(),
            rider_socket,
        };
        if mount_composition.rider_anchor_is_root {
            tracing::debug!(
                body_type = body_name,
                mount = %part.mesh_path,
                "mount exposes no s_rider/Bone01 socket: slots 0..=3 share the identical root \
                 world transform (`docs/evidence/model-transform-mount-and-override.md`: \
                 SetHorse 0x005f2f90, ApplyTransformToSlot 0x005f2e80; seated posture is \
                 authored in mounted .ani tracks)"
            );
        }
        paperdoll.mount = Some(mount_model);
    }
    if let Some(part) = &resolved.left_weapon {
        let (model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::LeftWeapon,
            part,
            None,
            None,
        )?;
        resolved_textures.extend(part_textures);
        paperdoll.left_weapon = Some(model);
    }
    if let Some(part) = &resolved.right_weapon {
        let (model, part_textures) = load_player_part(
            cache,
            vfs,
            body_name,
            PlayerPartKind::RightWeapon,
            part,
            None,
            None,
        )?;
        resolved_textures.extend(part_textures);
        paperdoll.right_weapon = Some(model);
    }

    // Establishes rider/hand socket transforms without advancing playback.
    paperdoll.set_looping(if body_used_fallback {
        true
    } else {
        request.action.is_looping()
    });
    paperdoll.update(0.0);
    if let Err(err) = validate_composed_pose(&paperdoll, body_name) {
        evict_failed_pose_resources(cache, &resolved, resolved.mount_ani_path.as_deref(), &err);
        return Err(err);
    }

    Ok(PlayerVisualModel {
        paperdoll,
        resolved,
        selection,
        equipment_note,
        mount: mount_composition,
        resolved_textures,
    })
}

fn evict_failed_pose_resources(
    cache: &mut NpcVisualCache,
    resolved: &PlayerPaperdollResolvedRes,
    mount_ani_path: Option<&str>,
    err: &WorldError,
) {
    cache.evict_animation(&resolved.body_ani_path);
    if let Some(mount_path) = mount_ani_path {
        cache.evict_animation(mount_path);
    }
    // Non-finite socket transforms bypass mesh vertex validation; evict the failing part's mesh so retries re-read repaired bytes.
    if let WorldError::PlayerVisual(PlayerVisualError::InvalidPose { part, .. }) = err {
        let failing_part = match part {
            PlayerPartKind::Head => resolved.head.as_ref(),
            PlayerPartKind::Body => resolved.body.as_ref(),
            PlayerPartKind::Leg => resolved.leg.as_ref(),
            PlayerPartKind::Mount => resolved.mount.as_ref(),
            PlayerPartKind::LeftWeapon => resolved.left_weapon.as_ref(),
            PlayerPartKind::RightWeapon => resolved.right_weapon.as_ref(),
        };
        if let Some(mesh_ref) = failing_part {
            cache.evict_mesh(&mesh_ref.mesh_path);
        }
    }
}

/// Rejects a paperdoll whose required parts did not resolve.
fn require_part(
    part: Option<&PartMeshRef>,
    body_type: &str,
    kind: PlayerPartKind,
) -> Result<(), WorldError> {
    if part.is_some() {
        return Ok(());
    }
    Err(PlayerVisualError::UnresolvedPart {
        body_type: body_type.to_string(),
        part: kind,
    }
    .into())
}

/// Rejects non-finite part transforms, bone palettes and socket matrices after
/// composition.
///
/// `PaperdollCharacter::update` derives every character part and weapon
/// transform from mount/body socket matrices, so a non-finite pose value here
/// would otherwise reach scene and GPU consumers.
fn validate_composed_pose(
    paperdoll: &PaperdollCharacter,
    body_type: &str,
) -> Result<(), WorldError> {
    for (kind, model) in [
        (PlayerPartKind::Head, paperdoll.head.as_ref()),
        (PlayerPartKind::Body, paperdoll.body.as_ref()),
        (PlayerPartKind::Leg, paperdoll.leg.as_ref()),
        (PlayerPartKind::Mount, paperdoll.mount.as_ref()),
        (PlayerPartKind::LeftWeapon, paperdoll.left_weapon.as_ref()),
        (PlayerPartKind::RightWeapon, paperdoll.right_weapon.as_ref()),
    ] {
        let Some(model) = model else { continue };
        if let Some(reason) = matrix_nonfinite_reason(&model.world_transform) {
            return Err(PlayerVisualError::InvalidPose {
                body_type: body_type.to_string(),
                part: kind,
                reason: format!("non-finite world transform: {reason}"),
            }
            .into());
        }
        let pose = model.evaluate_pose();
        if let Some(reason) = pose_nonfinite_reason(&pose) {
            return Err(PlayerVisualError::InvalidPose {
                body_type: body_type.to_string(),
                part: kind,
                reason,
            }
            .into());
        }
        if let Some(reason) = socket_nonfinite_reason(&pose) {
            return Err(PlayerVisualError::InvalidPose {
                body_type: body_type.to_string(),
                part: kind,
                reason,
            }
            .into());
        }
    }
    if let Some(reason) = matrix_nonfinite_reason(&paperdoll.world_transform) {
        return Err(PlayerVisualError::InvalidPose {
            body_type: body_type.to_string(),
            part: PlayerPartKind::Body,
            reason: format!("non-finite paperdoll world transform: {reason}"),
        }
        .into());
    }
    Ok(())
}

/// Returns the socket `PaperdollCharacter::update` will use as the rider anchor.
///
/// Mirrors the render order exactly (`s_rider`, then `Bone01`, case-insensitive)
/// but returns the mesh's own spelling so the caller can report what matched.
fn mount_rider_socket(mesh: &MeshFile) -> Option<String> {
    for candidate in ["s_rider", "Bone01"] {
        if let Some(socket) = mesh
            .sockets
            .iter()
            .find(|socket| socket.name.eq_ignore_ascii_case(candidate))
        {
            return Some(socket.name.clone());
        }
    }
    None
}

/// Derives the clip name associated with an action animation-set path.
///
/// `NpcResRegistry` builds `...\\{action_name}.ani`, so the file stem is the
/// clip the table expects; the caller still verifies it resolves.
pub(crate) fn clip_name_from_ani_path(path: &str) -> &str {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.strip_suffix(".ani")
        .or_else(|| file.strip_suffix(".Ani"))
        .unwrap_or(file)
}

/// Resolves the clip name for an `.ani` file, falling back to its first clip on skill overrides.
fn resolve_clip_name(
    anim_set: &AnimationSetFile,
    ani_path: &str,
    allow_first_clip_fallback: bool,
) -> String {
    let stem = clip_name_from_ani_path(ani_path);
    if anim_set.find_clip(stem).is_some() || !allow_first_clip_fallback {
        return stem.to_string();
    }
    anim_set
        .clips
        .first()
        .map(|clip| clip.name.clone())
        .unwrap_or_else(|| stem.to_string())
}

/// Rejects a selected clip whose frame timing the renderer cannot consume.
///
/// `Model3D::evaluate_pose` and `Model3D::evaluate_morph_positions` return the
/// bind pose / `None` when the clip has no frames or a non-positive interval.
/// Non-finite timing must also be rejected directly: a finite evaluated pose
/// alone does not establish usable timing.
///
/// Called once per animation set where the owning slot is known: the body
/// animation is shared by head/body/leg, so reporting it from inside
/// [`load_player_part`] would blame the first consumer instead of the data.
/// Static parts (weapons) have no animation set and are never checked.
///
/// A clip that does not resolve is left to
/// [`PlayerVisualError::UnknownClip`]; this function only judges timing.
fn require_usable_clip(
    body_type: &str,
    part: PlayerPartKind,
    anim_set: &AnimationSetFile,
    clip_name: &str,
) -> Result<(), WorldError> {
    let Some(clip) = anim_set.find_clip(clip_name) else {
        return Ok(());
    };
    let timing = match &clip.track {
        AnimationTrackData::Skeletal(track) => {
            Some((track.num_frames, track.frame_interval, "skeletal"))
        }
        AnimationTrackData::VertexMorph(track) => {
            Some((track.num_frames, track.frame_interval, "morph"))
        }
        // Auxiliary/unknown tracks carry no frame range; the duration check
        // below rejects them instead of inventing a timing rule for them.
        AnimationTrackData::Auxiliary(_) | AnimationTrackData::Unknown { .. } => None,
    };

    let reason = match timing {
        Some((0, _, kind)) => Some(format!("{kind} clip has no frames")),
        Some((_, interval, _)) if !interval.is_finite() => {
            Some(format!("frame interval is non-finite: {interval}"))
        }
        Some((_, interval, kind)) if interval <= 0.0 => {
            Some(format!("{kind} frame interval is non-positive: {interval}"))
        }
        _ => {
            let duration = clip.total_duration_ms();
            if duration.is_finite() && duration > 0.0 {
                None
            } else {
                Some(format!("clip duration is unusable: {duration}"))
            }
        }
    };

    match reason {
        Some(reason) => Err(PlayerVisualError::InvalidAnimationTiming {
            body_type: body_type.to_string(),
            part,
            clip: clip_name.to_string(),
            reason,
        }
        .into()),
        None => Ok(()),
    }
}

fn load_player_action_animation_with_fallback(
    cache: &mut NpcVisualCache,
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    request: &PlayerVisualRequest<'_>,
    is_mounted: bool,
    part: PlayerPartKind,
    requested_path: &str,
) -> Result<(Arc<AnimationSetFile>, String, bool), WorldError> {
    let body_type = select_player_body(request.figure, request.sex).body_type;
    let body_name = body_type.as_str();
    let original_err = match load_animation(cache, vfs, body_name, part, requested_path) {
        Ok(ani) => return Ok((ani, requested_path.to_string(), false)),
        Err(err @ WorldError::PlayerVisual(PlayerVisualError::Missing { .. }))
            if request.skill_clip.is_none() =>
        {
            err
        }
        Err(err) => return Err(err),
    };

    // See docs/evidence/mounted-combat-reaction-missing-ani-eviction.md (§3, §4)
    let mut tried_paths = vec![requested_path.to_string()];
    let weapon_row = request.equipment.ids.weapon;
    for candidate_weapon_row in [weapon_row, 0] {
        let Ok(candidate_action) = registry.resolve_player_action_with_clip_override(
            vfs,
            body_type,
            candidate_weapon_row,
            is_mounted,
            LogicalAction::NormalStand,
            None,
        ) else {
            continue;
        };
        let candidate_path = match part {
            PlayerPartKind::Body => Some(candidate_action.body_ani_path),
            PlayerPartKind::Mount => candidate_action.mount_ani_path,
            _ => None,
        };
        let Some(candidate_path) = candidate_path else {
            continue;
        };
        if tried_paths
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&candidate_path))
        {
            continue;
        }
        tried_paths.push(candidate_path.clone());
        match load_animation(cache, vfs, body_name, part, &candidate_path) {
            Ok(ani) => {
                tracing::debug!(
                    body_type = body_name,
                    part = ?part,
                    action = ?request.action,
                    missing_path = requested_path,
                    fallback_path = %candidate_path,
                    "player action .ani missing on full build; falling back to NormalStand"
                );
                return Ok((ani, candidate_path, true));
            }
            Err(WorldError::PlayerVisual(PlayerVisualError::Missing { .. })) => continue,
            Err(err) => return Err(err),
        }
    }

    Err(original_err)
}

fn load_animation(
    cache: &mut NpcVisualCache,
    vfs: &VirtualFileSystem,
    body_type: &str,
    part: PlayerPartKind,
    path: &str,
) -> Result<Arc<AnimationSetFile>, WorldError> {
    cache.load_animation_raw(vfs, path).map_err(|e| match e {
        AssetLoadError::Missing(err) => missing(body_type, part, path, err),
        AssetLoadError::Corrupt(err) => corrupt(body_type, part, path, err),
        AssetLoadError::NonFiniteGeometry(_) => {
            unreachable!("animation load never produces geometry errors")
        }
    })
}

fn load_player_part(
    cache: &mut NpcVisualCache,
    vfs: &VirtualFileSystem,
    body_type: &str,
    part: PlayerPartKind,
    mesh_ref: &PartMeshRef,
    anim_set: Option<Arc<AnimationSetFile>>,
    clip: Option<&str>,
) -> Result<(Model3D, Vec<(u32, ResolvedTextureSource)>), WorldError> {
    let mesh = cache
        .load_mesh_raw(vfs, &mesh_ref.mesh_path)
        .map_err(|e| match e {
            AssetLoadError::Missing(err) => missing(body_type, part, &mesh_ref.mesh_path, err),
            AssetLoadError::Corrupt(err) => corrupt(body_type, part, &mesh_ref.mesh_path, err),
            AssetLoadError::NonFiniteGeometry(reason) => PlayerVisualError::InvalidGeometry {
                body_type: body_type.to_string(),
                part,
                reason,
            }
            .into(),
        })?;
    let vertices = mesh.vertex_count();
    let faces = mesh.face_count();
    if vertices == 0 || faces == 0 {
        cache.evict_mesh(&mesh_ref.mesh_path);
        return Err(PlayerVisualError::EmptyGeometry {
            body_type: body_type.to_string(),
            part,
            vertices,
            faces,
        }
        .into());
    }

    let material = cache
        .load_material_raw(vfs, &mesh_ref.mtl_path)
        .map_err(|e| match e {
            AssetLoadError::Missing(err) => missing(body_type, part, &mesh_ref.mtl_path, err),
            AssetLoadError::Corrupt(err) => corrupt(body_type, part, &mesh_ref.mtl_path, err),
            AssetLoadError::NonFiniteGeometry(_) => {
                unreachable!("material load never produces geometry errors")
            }
        })?;

    let (subset_texture_hashes, resolved_textures) =
        cache.resolve_mtl_textures(vfs, &mesh_ref.mtl_path, &material);
    let texture_hash = subset_texture_hashes.iter().copied().flatten().next();
    let mut model = Model3D::new(mesh, Some(material), anim_set)
        .with_texture_hash(texture_hash)
        .with_subset_texture_hashes(subset_texture_hashes);
    if let Some(clip) = clip {
        model.set_clip(clip);
        // Timing is enforced by `require_usable_clip` before any part is built:
        // a zero or negative interval yields a finite bind pose, so the
        // composed-pose gate alone cannot prove a playable animation.
        let available = model.anim_set.as_ref().map(|a| a.clip_count()).unwrap_or(0);
        if model.get_active_clip().is_none() {
            return Err(PlayerVisualError::UnknownClip {
                body_type: body_type.to_string(),
                part,
                clip: clip.to_string(),
                available,
            }
            .into());
        }
    }
    Ok((model, resolved_textures))
}

fn missing(
    body_type: &str,
    part: PlayerPartKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    PlayerVisualError::Missing {
        body_type: body_type.to_string(),
        part,
        path: path.to_string(),
        source,
    }
    .into()
}

fn corrupt(
    body_type: &str,
    part: PlayerPartKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    PlayerVisualError::Corrupt {
        body_type: body_type.to_string(),
        part,
        path: path.to_string(),
        source,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use jx2_render::read_vfs_gbk;
    use jx2_vfs::{FindFileMode, PakArchive};

    use super::*;
    use crate::visual_resources::load_npc_registry;

    const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
    static TEST_OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestOverlayGuard {
        root: PathBuf,
    }

    impl TestOverlayGuard {
        fn new(tag: &str) -> Self {
            let id = TEST_OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
            let root =
                std::env::temp_dir().join(format!("jx2_22_69a_{tag}_{}_{id}", std::process::id()));
            if root.exists() {
                let _ = std::fs::remove_dir_all(&root);
            }
            std::fs::create_dir_all(&root).expect("overlay scratch dir");
            Self { root }
        }

        fn disk_path(&self, virtual_path: &str) -> PathBuf {
            virtual_path
                .split(['/', '\\'])
                .filter(|s| !s.is_empty())
                .fold(self.root.clone(), |p, s| p.join(s))
        }

        fn write(&self, virtual_path: &str, bytes: &[u8]) {
            let path = self.disk_path(virtual_path);
            std::fs::create_dir_all(path.parent().expect("overlay parent")).expect("overlay dirs");
            std::fs::write(&path, bytes).expect("overlay file");
        }

        fn build_vfs(&self) -> VirtualFileSystem {
            let mut vfs = VirtualFileSystem::new(&self.root, FindFileMode::DiskFirst);
            for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
                let pak = PakArchive::open(Path::new(REAL_CLIENT_DIR).join("data").join(pak_name))
                    .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
                vfs.add_package(pak);
            }
            vfs
        }
    }

    impl Drop for TestOverlayGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn real_vfs() -> VirtualFileSystem {
        let client_path = Path::new(REAL_CLIENT_DIR);
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
            let pak = PakArchive::open(data_dir.join(pak_name))
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(pak);
        }
        vfs
    }

    fn default_player_request(equipment: &EntityEquipment) -> PlayerVisualRequest<'_> {
        PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            action: LogicalAction::NormalStand,
            equipment,
            skill_clip: None,
            speed_percent_override: None,
        }
    }

    #[test]
    fn player_empty_geometry_evicts_mesh_and_recovers_on_repair() {
        let vfs = real_vfs();
        let registry = load_npc_registry(&vfs).expect("registry loads");
        let equipment = EntityEquipment::default();
        let resolved = registry
            .resolve_player_paperdoll_with_clip_override(
                &vfs,
                CharacterBodyType::StandardMale,
                &equipment.ids,
                LogicalAction::NormalStand,
                None,
            )
            .expect("resolve player");
        let body_mesh_path = &resolved.body.as_ref().expect("body part").mesh_path;
        let mesh_bytes = read_vfs_gbk(&vfs, body_mesh_path).expect("body mesh bytes");

        let mut empty_mesh = mesh_bytes.clone();
        empty_mesh[0x90..0x94].copy_from_slice(&0u32.to_le_bytes());
        empty_mesh[0x94..0x98].copy_from_slice(&0u32.to_le_bytes());

        let guard = TestOverlayGuard::new("player_empty_mesh");
        guard.write(body_mesh_path, &empty_mesh);
        let overlay = guard.build_vfs();
        let request = default_player_request(&equipment);
        let mut cache = NpcVisualCache::new();

        match build_player_visual_cached(&overlay, &registry, &request, &mut cache) {
            Err(WorldError::PlayerVisual(PlayerVisualError::EmptyGeometry {
                part: PlayerPartKind::Body,
                vertices: 0,
                faces: 0,
                ..
            })) => {}
            other => panic!("expected PlayerVisualError::EmptyGeometry for Body, got {other:?}"),
        }
        // Head loaded before Body and stays cached; empty Body mesh must be evicted.
        assert_eq!(cache.mesh_count(), 1);

        guard.write(body_mesh_path, &mesh_bytes);
        let repaired = build_player_visual_cached(&overlay, &registry, &request, &mut cache)
            .expect("repaired body mesh must load");
        assert!(repaired.paperdoll.body.is_some());
        assert_eq!(cache.mesh_count(), 3);
    }

    #[test]
    fn player_invalid_pose_nonfinite_socket_evicts_mesh_and_recovers_on_repair() {
        let vfs = real_vfs();
        let registry = load_npc_registry(&vfs).expect("registry loads");
        let equipment = EntityEquipment::default();
        let resolved = registry
            .resolve_player_paperdoll_with_clip_override(
                &vfs,
                CharacterBodyType::StandardMale,
                &equipment.ids,
                LogicalAction::NormalStand,
                None,
            )
            .expect("resolve player");
        let body_mesh_path = &resolved.body.as_ref().expect("body part").mesh_path;
        let mesh_bytes = read_vfs_gbk(&vfs, body_mesh_path).expect("body mesh bytes");

        // Corrupt the first float of socket `S_HR`'s 4x4 local_matrix (60 bytes after socket name).
        // Use `rposition` so we target the trailing socket section rather than any earlier bone name.
        let socket_tag = b"S_HR\0";
        let socket_offset = mesh_bytes
            .windows(socket_tag.len())
            .rposition(|w| w == socket_tag)
            .expect("body mesh must contain S_HR socket");
        let mut bad_socket_mesh = mesh_bytes.clone();
        bad_socket_mesh[socket_offset + 60..socket_offset + 64]
            .copy_from_slice(&f32::NAN.to_le_bytes());

        let parsed = MeshFile::parse(&bad_socket_mesh).expect("mutated socket mesh parses");
        assert!(
            parsed
                .sockets
                .iter()
                .any(|s| s.local_matrix.iter().flatten().any(|v| !v.is_finite())),
            "mutated mesh must carry a non-finite socket transform"
        );
        assert!(
            crate::visual_validation::mesh_nonfinite_reason(&parsed).is_none(),
            "socket matrix NaN must bypass mesh_nonfinite_reason so validate_composed_pose catches it"
        );

        let guard = TestOverlayGuard::new("player_bad_socket");
        guard.write(body_mesh_path, &bad_socket_mesh);
        let overlay = guard.build_vfs();
        let request = default_player_request(&equipment);
        let mut cache = NpcVisualCache::new();

        match build_player_visual_cached(&overlay, &registry, &request, &mut cache) {
            Err(WorldError::PlayerVisual(PlayerVisualError::InvalidPose {
                part: PlayerPartKind::Body,
                ..
            })) => {}
            other => panic!("expected PlayerVisualError::InvalidPose for Body, got {other:?}"),
        }
        // Head and Leg stay cached; the failing Body mesh and animation must be evicted.
        assert_eq!(cache.mesh_count(), 2);
        assert_eq!(cache.animation_count(), 0);

        guard.write(body_mesh_path, &mesh_bytes);
        let repaired = build_player_visual_cached(&overlay, &registry, &request, &mut cache)
            .expect("repaired socket mesh must validate");
        assert!(repaired.paperdoll.body.is_some());
        assert_eq!(cache.mesh_count(), 3);
    }

    #[test]
    fn switch_player_visual_action_preserves_elapsed_when_coat_body_suppressed() {
        let vfs = real_vfs();
        let registry = load_npc_registry(&vfs).expect("registry loads");
        let mut equipment = EntityEquipment::default();
        equipment.ids.coat_body = -1;

        let stand_req = default_player_request(&equipment);
        let mut cache = NpcVisualCache::new();
        let mut visual = build_player_visual_cached(&vfs, &registry, &stand_req, &mut cache)
            .expect("coat-suppressed player builds");
        assert!(visual.paperdoll.body.is_none());
        assert!(visual.paperdoll.head.is_some());

        visual.paperdoll.update(120.0);
        assert!((visual.paperdoll.elapsed_ms - 120.0).abs() < 1e-3);

        // Same looping clip with body suppressed must preserve elapsed_ms via head/leg fallback.
        switch_player_visual_action(
            &vfs,
            &registry,
            &mut cache,
            &stand_req,
            false,
            &mut visual.paperdoll,
            &mut visual.mount,
        )
        .expect("same-clip switch succeeds");
        assert!((visual.paperdoll.elapsed_ms - 120.0).abs() < 1e-3);

        // Boundary: switching to a different looping clip still resets elapsed_ms to 0.0.
        let run_req = PlayerVisualRequest {
            action: LogicalAction::Run,
            ..stand_req
        };
        switch_player_visual_action(
            &vfs,
            &registry,
            &mut cache,
            &run_req,
            false,
            &mut visual.paperdoll,
            &mut visual.mount,
        )
        .expect("different-clip switch succeeds");
        assert!((visual.paperdoll.elapsed_ms - 0.0).abs() < 1e-3);
    }

    #[test]
    fn cached_player_clip_switch_succeeds_without_vfs_reads() {
        let vfs = real_vfs();
        let registry = load_npc_registry(&vfs).expect("registry loads");
        let equipment = EntityEquipment {
            is_riding: true,
            ..Default::default()
        };

        let stand_req = PlayerVisualRequest {
            mounted: true,
            ..default_player_request(&equipment)
        };
        let run_req = PlayerVisualRequest {
            action: LogicalAction::Run,
            ..stand_req.clone()
        };

        let mut cache = NpcVisualCache::new();
        let mut visual = build_player_visual_cached(&vfs, &registry, &stand_req, &mut cache)
            .expect("mounted player builds");
        assert!(visual.paperdoll.mount.is_some());

        // Uncached Run .ani must report false before loading.
        assert!(!player_clip_switch_is_cached(
            &vfs, &registry, &cache, &run_req, true
        ));

        // Warm Run .ani via real VFS, then switch back and forth using an empty VFS (zero reads possible).
        switch_player_visual_action(
            &vfs,
            &registry,
            &mut cache,
            &run_req,
            false,
            &mut visual.paperdoll,
            &mut visual.mount,
        )
        .expect("initial Run switch warms cache");

        let empty_vfs =
            VirtualFileSystem::new(std::path::PathBuf::new(), jx2_vfs::FindFileMode::PakFirst);
        assert!(player_clip_switch_is_cached(
            &empty_vfs, &registry, &cache, &stand_req, true
        ));
        assert!(player_clip_switch_is_cached(
            &empty_vfs, &registry, &cache, &run_req, true
        ));
        switch_player_visual_action(
            &empty_vfs,
            &registry,
            &mut cache,
            &stand_req,
            false,
            &mut visual.paperdoll,
            &mut visual.mount,
        )
        .expect("cached Stand switch must succeed without VFS");
        switch_player_visual_action(
            &empty_vfs,
            &registry,
            &mut cache,
            &run_req,
            false,
            &mut visual.paperdoll,
            &mut visual.mount,
        )
        .expect("cached Run switch must succeed without VFS");
    }
}
