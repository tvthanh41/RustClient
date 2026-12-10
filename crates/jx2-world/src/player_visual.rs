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
    read_vfs_gbk, AnimationSetFile, AnimationTrackData, CharacterBodyType, LogicalAction,
    MaterialFile, MeshFile, Model3D, NpcResRegistry, PaperdollCharacter, PartMeshRef,
    PlayerEquipmentIds, PlayerPaperdollResolvedRes,
};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityEquipment, WorldEntity};
use crate::error::{PlayerPartKind, PlayerVisualError, WorldError};
use crate::visual_resources::{resolve_subset_texture_entries, ResolvedTextureSource};
use crate::visual_validation::{
    matrix_nonfinite_reason, mesh_nonfinite_reason, pose_nonfinite_reason, socket_nonfinite_reason,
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
    match build_player_visual_inner(vfs, registry, request) {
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
            build_player_visual_inner(vfs, registry, &fallback)
        }
        Err(err) => Err(err),
    }
}

fn build_player_visual_inner(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    request: &PlayerVisualRequest<'_>,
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
    let resolved = registry.resolve_player_paperdoll_with_clip_override(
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

    let body_ani = load_animation(
        vfs,
        body_name,
        PlayerPartKind::Body,
        &resolved.body_ani_path,
    )?;
    let body_clip = resolve_clip_name(
        &body_ani,
        &resolved.body_ani_path,
        request.skill_clip.is_some(),
    );
    // A finite bind pose does not prove a usable clip: `Model3D` falls back to
    // the bind pose when the selected clip has no frames or a non-positive
    // interval; non-finite timing is also unusable and must be checked directly.
    // Head and leg share this body animation.
    require_usable_clip(body_name, PlayerPartKind::Body, &body_ani, &body_clip)?;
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
        let mount_ani = load_animation(vfs, body_name, PlayerPartKind::Mount, mount_path)?;
        let mount_clip = resolve_clip_name(&mount_ani, mount_path, request.skill_clip.is_some());
        require_usable_clip(body_name, PlayerPartKind::Mount, &mount_ani, &mount_clip)?;
        let mount_ani = Some(mount_ani);
        let (mount_model, part_textures) = load_player_part(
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
        let (model, part_textures) =
            load_player_part(vfs, body_name, PlayerPartKind::LeftWeapon, part, None, None)?;
        resolved_textures.extend(part_textures);
        paperdoll.left_weapon = Some(model);
    }
    if let Some(part) = &resolved.right_weapon {
        let (model, part_textures) = load_player_part(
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
    paperdoll.set_looping(request.action.is_looping());
    paperdoll.update(0.0);
    validate_composed_pose(&paperdoll, body_name)?;

    Ok(PlayerVisualModel {
        paperdoll,
        resolved,
        selection,
        equipment_note,
        mount: mount_composition,
        resolved_textures,
    })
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
fn clip_name_from_ani_path(path: &str) -> &str {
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

fn load_animation(
    vfs: &VirtualFileSystem,
    body_type: &str,
    part: PlayerPartKind,
    path: &str,
) -> Result<Arc<AnimationSetFile>, WorldError> {
    let bytes = read_vfs_gbk(vfs, path).map_err(|e| missing(body_type, part, path, e))?;
    let parsed = AnimationSetFile::parse(&bytes).map_err(|e| corrupt(body_type, part, path, e))?;
    Ok(Arc::new(parsed))
}

fn load_player_part(
    vfs: &VirtualFileSystem,
    body_type: &str,
    part: PlayerPartKind,
    mesh_ref: &PartMeshRef,
    anim_set: Option<Arc<AnimationSetFile>>,
    clip: Option<&str>,
) -> Result<(Model3D, Vec<(u32, ResolvedTextureSource)>), WorldError> {
    let mesh_bytes = read_vfs_gbk(vfs, &mesh_ref.mesh_path)
        .map_err(|e| missing(body_type, part, &mesh_ref.mesh_path, e))?;
    let mesh = Arc::new(
        MeshFile::parse(&mesh_bytes)
            .map_err(|e| corrupt(body_type, part, &mesh_ref.mesh_path, e))?,
    );
    // Renderer-consumed floats are rejected before any model is built.
    if let Some(reason) = mesh_nonfinite_reason(&mesh) {
        return Err(PlayerVisualError::InvalidGeometry {
            body_type: body_type.to_string(),
            part,
            reason,
        }
        .into());
    }
    if mesh.vertex_count() == 0 || mesh.face_count() == 0 {
        return Err(PlayerVisualError::EmptyGeometry {
            body_type: body_type.to_string(),
            part,
            vertices: mesh.vertex_count(),
            faces: mesh.face_count(),
        }
        .into());
    }

    let mtl_bytes = read_vfs_gbk(vfs, &mesh_ref.mtl_path)
        .map_err(|e| missing(body_type, part, &mesh_ref.mtl_path, e))?;
    let material = Arc::new(
        MaterialFile::parse(&mtl_bytes)
            .map_err(|e| corrupt(body_type, part, &mesh_ref.mtl_path, e))?,
    );

    let (subset_texture_hashes, resolved_textures) =
        resolve_subset_texture_entries(vfs, &mesh_ref.mtl_path, &material);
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
