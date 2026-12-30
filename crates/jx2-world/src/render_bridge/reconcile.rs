use super::*;

use super::scene_collect::{apply_mps_offset, is_entity_in_viewport_frustum};

fn is_action_independent_visual_error(err: &WorldError) -> bool {
    matches!(
        err,
        WorldError::NpcVisual(
            NpcVisualError::Missing { .. }
                | NpcVisualError::Corrupt { .. }
                | NpcVisualError::EmptyGeometry { .. }
                | NpcVisualError::InvalidGeometry { .. }
        )
    )
}

#[derive(Debug)]
enum PendingVisualKind {
    PlayerClipSwitch {
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    },
    PlayerFull {
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    },
    NormalNpc {
        action: LogicalAction,
    },
}

#[derive(Debug)]
pub(super) struct PendingVisualLoad {
    key: EntityKey,
    dw_id: u32,
    is_local: bool,
    in_frustum: bool,
    dist_sq_mps: f64,
    kind: PendingVisualKind,
}

#[inline]
fn build_pending_visual_load(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    camera: Option<&IsometricCamera>,
    reconciler: Option<&VisualPositionReconciler>,
    kind: PendingVisualKind,
) -> PendingVisualLoad {
    let is_local = world.local_player == Some(key);
    let (in_frustum, dist_sq_mps) = if let Some(cam) = camera {
        let mps = entity_world_mps(entity);
        let offset = reconciler.map_or((0.0, 0.0), |r| r.offset(entity.dw_id));
        let visual_mps = apply_mps_offset((mps.x, mps.y), offset);
        let visual_world = WorldMpsCoord::new(visual_mps.0, visual_mps.1, mps.z);
        let in_frustum = is_entity_in_viewport_frustum(cam, visual_world);
        let dx = f64::from(visual_mps.0) - f64::from(cam.focus_x);
        let dy = f64::from(visual_mps.1) - f64::from(cam.focus_y);
        (in_frustum, dx * dx + dy * dy)
    } else {
        (false, 0.0)
    };
    PendingVisualLoad {
        key,
        dw_id: entity.dw_id,
        is_local,
        in_frustum,
        dist_sq_mps,
        kind,
    }
}

impl WorldRenderBridge {
    /// Refreshes reusable active-entity key scratch buffers from `world` in deterministic `dw_id` order.
    pub(crate) fn refresh_active_entity_keys(&mut self, world: &WorldState) {
        world.collect_active_entity_keys_into(
            &mut self.scratch.active_seen_scratch,
            &mut self.scratch.active_keys_scratch_ordered,
        );
    }

    /// Reconciles cached visuals and bounded failure records against `active_keys_scratch_ordered`.
    pub(crate) fn reconcile_active_entities_slice(
        &mut self,
        world: &WorldState,
        camera: Option<&IsometricCamera>,
        reconciler: Option<&VisualPositionReconciler>,
    ) {
        self.visuals
            .retain(|key, _| self.scratch.active_seen_scratch.contains(key));
        self.failures
            .retain(|key, _| self.scratch.active_seen_scratch.contains(key));

        let mut pending = std::mem::take(&mut self.scratch.pending_visual_loads_scratch);
        pending.clear();

        // Pass 1 (unbudgeted): visibility, exact cache hits, cached clip switches, and failure caps.
        for idx in 0..self.scratch.active_keys_scratch_ordered.len() {
            let key = self.scratch.active_keys_scratch_ordered[idx];
            let Some(entity) = world.get(key) else {
                continue;
            };
            if !matches!(
                world.evaluate_visibility(key),
                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
            ) {
                self.visuals.remove(&key);
                continue;
            }

            let kind = if entity.kind == NpcKind::Player {
                self.reconcile_player(world, key, entity)
            } else {
                self.reconcile_normal_npc(world, key, entity)
            };
            if let Some(kind) = kind {
                pending.push(build_pending_visual_load(
                    world, key, entity, camera, reconciler, kind,
                ));
            }
        }
        self.load_pending_visuals(world, &mut pending);
        pending.clear();
        self.scratch.pending_visual_loads_scratch = pending;
    }

    fn reconcile_player(
        &mut self,
        world: &WorldState,
        key: EntityKey,
        entity: &WorldEntity,
    ) -> Option<PendingVisualKind> {
        let (skill_id, cast_stage, cast_seq, skill_clip, speed_percent_override) =
            resolve_entity_skill_visual(entity, &self.registry, &world.skills);
        let mut request_key = VisualRequestKey::from_entity(entity, &world.templates);
        if let VisualRequestKey::Player {
            skill_id: key_skill,
            cast_stage: key_stage,
            cast_seq: key_seq,
            ..
        } = &mut request_key
        {
            *key_skill = skill_id;
            *key_stage = cast_stage;
            *key_seq = cast_seq;
        }

        let mut clip_switch_eligible = false;
        let mut has_stale_visual = false;
        if let Some(instance) = self.visuals.get_mut(&key) {
            if instance.request_key == request_key {
                apply_doing_loop_override(instance, entity.doing);
                if entity.doing.starts_at_action_end() {
                    snap_visual_to_end(&mut instance.model);
                }
                if let EntityVisualModel::PlayerPaperdoll { equipment_note, .. } =
                    &mut instance.model
                {
                    *equipment_note = PlayerEquipmentNote::from_equipment(&entity.equipment);
                }
                self.failures.remove(&key);
                return None;
            }

            // Player animation-only clip-switch fast path: when body_type, mount state, and
            // equipment/coat slots are unchanged, swap only `.ani` clips without rebuilding
            // meshes, materials, or textures. Cached `.ani` switches are free; uncached ones
            // are budgeted in Pass 2.
            if let (
                VisualRequestKey::Player {
                    body_type: cached_body_type,
                    mounted: cached_mounted,
                    equipment: cached_equipment,
                    ..
                },
                EntityVisualModel::PlayerPaperdoll {
                    paperdoll,
                    mount,
                    equipment_note,
                },
                VisualRequestKey::Player {
                    body_type,
                    mounted,
                    equipment,
                    ..
                },
            ) = (&instance.request_key, &mut instance.model, &request_key)
            {
                if cached_body_type == body_type
                    && cached_mounted == mounted
                    && cached_equipment == equipment
                {
                    let mut req = PlayerVisualRequest::from_entity(entity);
                    req.skill_clip = skill_clip.clone();
                    req.speed_percent_override = speed_percent_override;
                    if player_clip_switch_is_cached(
                        &self.vfs,
                        &self.registry,
                        &self.npc_cache,
                        &req,
                        paperdoll.mount.is_some(),
                    ) {
                        if switch_player_visual_action(
                            &self.vfs,
                            &self.registry,
                            &mut self.npc_cache,
                            &req,
                            entity.doing.starts_at_action_end(),
                            paperdoll,
                            mount,
                        )
                        .is_ok()
                        {
                            *equipment_note =
                                PlayerEquipmentNote::from_equipment(&entity.equipment);
                            instance.request_key = request_key;
                            apply_doing_loop_override(instance, entity.doing);
                            self.failures.remove(&key);
                            return None;
                        }
                    } else {
                        clip_switch_eligible = true;
                    }
                } else {
                    has_stale_visual = true;
                }
            } else {
                has_stale_visual = true;
            }
        }

        if let Some(entry) = self.failures.get(&key) {
            if entry.matches_request(&request_key) {
                if entry.attempts >= MAX_VISUAL_LOAD_ATTEMPTS {
                    self.visuals.remove(&key);
                    return None;
                }
            } else {
                self.failures.remove(&key);
            }
        }

        // Evict stale body/mount/equipment visuals immediately so deferred entities never render old gear.
        if has_stale_visual {
            self.visuals.remove(&key);
        }

        let kind = if clip_switch_eligible {
            PendingVisualKind::PlayerClipSwitch {
                request_key,
                skill_clip,
                speed_percent_override,
            }
        } else {
            PendingVisualKind::PlayerFull {
                request_key,
                skill_clip,
                speed_percent_override,
            }
        };
        Some(kind)
    }

    fn reconcile_normal_npc(
        &mut self,
        world: &WorldState,
        key: EntityKey,
        entity: &WorldEntity,
    ) -> Option<PendingVisualKind> {
        // Borrowed NormalNpc comparison avoids allocating `display_type: String` on cache hits,
        // same-file clip switches, and suppressed failure retries.
        let display_type = world
            .templates
            .res_type_override(&entity.title)
            .unwrap_or(entity.npc_res_type.as_str());
        let action = entity.doing.to_logical_action();

        let mut has_stale_visual = false;
        if let Some(instance) = self.visuals.get_mut(&key) {
            if let VisualRequestKey::NormalNpc {
                display_type: cached_display_type,
                action: cached_action,
            } = &instance.request_key
            {
                if cached_display_type == display_type && *cached_action == action {
                    apply_doing_loop_override(instance, entity.doing);
                    if entity.doing.starts_at_action_end() {
                        snap_visual_to_end(&mut instance.model);
                    }
                    self.failures.remove(&key);
                    return None;
                }
            }

            // NormalNpc same-file clip-switch fast path (requires matching display_type so weapons/mount stay valid).
            if let (
                VisualRequestKey::NormalNpc {
                    display_type: cached_display_type,
                    action: cached_action,
                },
                EntityVisualModel::NormalNpc {
                    model,
                    weapons,
                    mount,
                    mesh_path,
                    mtl_path,
                    ani_path,
                    mount_ani_path,
                },
            ) = (&mut instance.request_key, &mut instance.model)
            {
                if cached_display_type == display_type {
                    if let Ok(resolved) = self.registry.resolve_normal_npc(display_type, action) {
                        let same_files = resolved.mesh_path == *mesh_path
                            && resolved.mtl_path == *mtl_path
                            && resolved.ani_path == *ani_path
                            && resolved.mount.as_ref().map(|m| m.ani_path.as_str())
                                == mount_ani_path.as_deref();
                        let mounted = mount.is_some();
                        let effective_clip = model.anim_set.as_ref().and_then(|anim| {
                            resolve_available_clip(anim, &resolved.clip_name, mounted)
                                .map(str::to_string)
                        });
                        let clip_valid = effective_clip.as_deref().is_some_and(|name| {
                            model
                                .anim_set
                                .as_ref()
                                .and_then(|anim| anim.find_clip(name))
                                .is_some_and(|clip| {
                                    let duration = clip.total_duration_ms();
                                    duration.is_finite() && duration > 0.0
                                })
                        });
                        if same_files && clip_valid {
                            let mut candidate = model.clone();
                            candidate.speed_percent = resolved.speed_percent as f32;
                            let looping = entity.doing.is_looping_paint();
                            let snap_to_end = entity.doing.starts_at_action_end();
                            let clip_name =
                                effective_clip.as_deref().unwrap_or(&resolved.clip_name);
                            apply_npc_part_action_state(
                                &mut candidate,
                                Some(clip_name),
                                looping,
                                snap_to_end,
                            );
                            let pose = candidate.evaluate_pose();
                            let pose_valid = pose.bone_palette.len() == candidate.mesh.bone_count()
                                && pose_nonfinite_reason(&pose).is_none();
                            if pose_valid {
                                *model = candidate;
                                if let (Some(mount_model), Some(mount_ref)) =
                                    (mount.as_mut(), &resolved.mount)
                                {
                                    mount_model.speed_percent = resolved.speed_percent as f32;
                                    let mount_clip = mount_model
                                        .anim_set
                                        .as_ref()
                                        .and_then(|anim| {
                                            resolve_available_clip(anim, &mount_ref.clip_name, true)
                                        })
                                        .map(str::to_string);
                                    apply_npc_part_action_state(
                                        mount_model,
                                        mount_clip.as_deref(),
                                        looping,
                                        snap_to_end,
                                    );
                                }
                                for weapon in weapons.iter_mut() {
                                    if let Some(anim) = weapon.model.anim_set.as_ref() {
                                        let weapon_clip = resolve_available_clip(
                                            anim,
                                            &resolved.clip_name,
                                            mounted,
                                        )
                                        .map(str::to_string);
                                        apply_npc_part_action_state(
                                            &mut weapon.model,
                                            weapon_clip.as_deref(),
                                            looping,
                                            snap_to_end,
                                        );
                                    }
                                }
                                instance.scale_pct =
                                    sanitize_scale_pct(resolved.scale, DEFAULT_NPC_SCALE_PCT);
                                *cached_action = action;
                                instance.doing_loop_override = looping != action.is_looping();
                                self.failures.remove(&key);
                                return None;
                            }
                        }
                    }
                } else {
                    has_stale_visual = true;
                }
            } else {
                has_stale_visual = true;
            }
        }

        if let Some(entry) = self.failures.get(&key) {
            if entry.matches_normal_npc(display_type, action) {
                if entry.attempts >= MAX_VISUAL_LOAD_ATTEMPTS {
                    self.visuals.remove(&key);
                    return None;
                }
            } else {
                self.failures.remove(&key);
            }
        }

        if has_stale_visual {
            self.visuals.remove(&key);
        }

        Some(PendingVisualKind::NormalNpc { action })
    }

    fn load_pending_visuals(&mut self, world: &WorldState, pending: &mut Vec<PendingVisualLoad>) {
        // Pass 2 (prioritized & budgeted): local -> in-frustum -> nearest MPS -> dw_id.
        if !pending.is_empty() {
            pending.sort_by(|a, b| {
                b.is_local
                    .cmp(&a.is_local)
                    .then_with(|| b.in_frustum.cmp(&a.in_frustum))
                    .then_with(|| a.dist_sq_mps.total_cmp(&b.dist_sq_mps))
                    .then_with(|| a.dw_id.cmp(&b.dw_id))
            });

            let budget = self.visual_load_budget;
            for candidate in pending.drain(..).take(budget) {
                let key = candidate.key;
                let Some(entity) = world.get(key) else {
                    continue;
                };
                match candidate.kind {
                    PendingVisualKind::PlayerClipSwitch {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    } => {
                        let mut switched = false;
                        if let Some(instance) = self.visuals.get_mut(&key) {
                            if let EntityVisualModel::PlayerPaperdoll {
                                paperdoll,
                                mount,
                                equipment_note,
                            } = &mut instance.model
                            {
                                let mut req = PlayerVisualRequest::from_entity(entity);
                                req.skill_clip = skill_clip.clone();
                                req.speed_percent_override = speed_percent_override;
                                if switch_player_visual_action(
                                    &self.vfs,
                                    &self.registry,
                                    &mut self.npc_cache,
                                    &req,
                                    entity.doing.starts_at_action_end(),
                                    paperdoll,
                                    mount,
                                )
                                .is_ok()
                                {
                                    *equipment_note =
                                        PlayerEquipmentNote::from_equipment(&entity.equipment);
                                    instance.request_key = request_key.clone();
                                    apply_doing_loop_override(instance, entity.doing);
                                    self.failures.remove(&key);
                                    switched = true;
                                }
                            }
                        }
                        if !switched {
                            self.load_player_visual_full(
                                key,
                                entity,
                                request_key,
                                skill_clip,
                                speed_percent_override,
                            );
                        }
                    }
                    PendingVisualKind::PlayerFull {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    } => {
                        self.load_player_visual_full(
                            key,
                            entity,
                            request_key,
                            skill_clip,
                            speed_percent_override,
                        );
                    }
                    PendingVisualKind::NormalNpc { action } => {
                        let display_type = world
                            .templates
                            .res_type_override(&entity.title)
                            .unwrap_or(entity.npc_res_type.as_str());
                        let request_key = VisualRequestKey::NormalNpc {
                            display_type: display_type.to_string(),
                            action,
                        };
                        self.load_attempts_total += 1;
                        let load_result = self
                            .npc_cache
                            .load_model(&self.vfs, &self.registry, display_type, action)
                            .map(|validated| {
                                let scale_pct = sanitize_scale_pct(
                                    validated.resolved.scale,
                                    DEFAULT_NPC_SCALE_PCT,
                                );
                                (
                                    EntityVisualInstance {
                                        request_key: request_key.clone(),
                                        model: EntityVisualModel::NormalNpc {
                                            model: validated.model,
                                            weapons: validated.weapons,
                                            mount: validated.mount,
                                            mesh_path: validated.resolved.mesh_path,
                                            mtl_path: validated.resolved.mtl_path,
                                            ani_path: validated.resolved.ani_path,
                                            mount_ani_path: validated
                                                .resolved
                                                .mount
                                                .as_ref()
                                                .map(|m| m.ani_path.clone()),
                                        },
                                        scale_pct,
                                        doing_loop_override: false,
                                    },
                                    validated.resolved_textures,
                                )
                            });
                        self.finish_visual_load(key, entity, request_key, load_result);
                    }
                }
            }
        }
    }

    fn load_player_visual_full(
        &mut self,
        key: EntityKey,
        entity: &WorldEntity,
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    ) {
        self.load_attempts_total += 1;
        let mut req = PlayerVisualRequest::from_entity(entity);
        req.skill_clip = skill_clip;
        req.speed_percent_override = speed_percent_override;
        let load_result =
            build_player_visual_cached(&self.vfs, &self.registry, &req, &mut self.npc_cache).map(
                |built| {
                    let scale_pct = self
                        .registry
                        .character_types
                        .get(built.selection.body_type.as_str())
                        .map(|entry| entry.scale)
                        .map(|scale| sanitize_scale_pct(scale, DEFAULT_PLAYER_SCALE_PCT))
                        .unwrap_or(DEFAULT_PLAYER_SCALE_PCT);
                    (
                        EntityVisualInstance {
                            request_key: request_key.clone(),
                            model: EntityVisualModel::PlayerPaperdoll {
                                paperdoll: built.paperdoll,
                                mount: built.mount,
                                equipment_note: built.equipment_note,
                            },
                            scale_pct,
                            doing_loop_override: false,
                        },
                        built.resolved_textures,
                    )
                },
            );
        self.finish_visual_load(key, entity, request_key, load_result);
    }

    fn finish_visual_load(
        &mut self,
        key: EntityKey,
        entity: &WorldEntity,
        request_key: VisualRequestKey,
        load_result: Result<(EntityVisualInstance, Vec<(u32, ResolvedTextureSource)>), WorldError>,
    ) {
        match load_result {
            Ok((mut instance, textures)) => {
                apply_doing_loop_override(&mut instance, entity.doing);
                if entity.doing.starts_at_action_end() {
                    snap_visual_to_end(&mut instance.model);
                }
                for (hash, source) in textures {
                    self.resolved_texture_paths.entry(hash).or_insert(source);
                }
                self.visuals.insert(key, instance);
                self.failures.remove(&key);
            }
            Err(err) => {
                self.visuals.remove(&key);
                let action_independent = is_action_independent_visual_error(&err);
                let err_msg = err.to_string();
                tracing::warn!(
                    entity_key = ?key,
                    dw_id = entity.dw_id,
                    error = %err_msg,
                    "visual resource load failed"
                );
                match self.failures.get_mut(&key) {
                    Some(entry) if entry.matches_request(&request_key) => {
                        entry.attempts = entry.attempts.saturating_add(1);
                        entry.last_error = err_msg;
                        entry.action_independent = action_independent;
                    }
                    _ => {
                        self.failures.insert(
                            key,
                            FailedVisualEntry {
                                request_key,
                                attempts: 1,
                                last_error: err_msg,
                                action_independent,
                            },
                        );
                    }
                }
            }
        }
    }

    /// Reconciles active visuals and advances each visible cached model exactly once by `dt_ms`.
    pub fn advance_visuals(&mut self, world: &WorldState, dt_ms: f32) {
        self.refresh_active_entity_keys(world);
        self.reconcile_active_entities_slice(world, None, None);
        self.advance_visuals_reconciled(dt_ms);
    }

    /// Advances cached models for already-reconciled `active_keys_scratch_ordered` without evaluating poses.
    pub(crate) fn advance_visuals_reconciled(&mut self, dt_ms: f32) {
        let dt = sanitize_frame_delta_ms(dt_ms);
        for &key in &self.scratch.active_keys_scratch_ordered {
            if let Some(instance) = self.visuals.get_mut(&key) {
                match &mut instance.model {
                    EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
                        if dt > 0.0 {
                            paperdoll.advance_time(dt);
                        }
                    }
                    EntityVisualModel::NormalNpc {
                        model,
                        weapons,
                        mount,
                        ..
                    } => {
                        advance_model(model, dt);
                        for weapon in weapons {
                            if weapon.model.anim_set.is_some() {
                                advance_model(&mut weapon.model, dt);
                            }
                        }
                        if let Some(mount_model) = mount {
                            advance_model(mount_model, dt);
                        }
                    }
                }
            }
        }
    }
}

fn resolve_entity_skill_visual(
    entity: &WorldEntity,
    registry: &NpcResRegistry,
    skills: &SkillTable,
) -> (u16, u8, u32, Option<String>, Option<u32>) {
    if entity.kind != NpcKind::Player
        || !matches!(
            entity.doing,
            NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::SpecialSkill
                | NpcDoing::Special1
                | NpcDoing::Special2
                | NpcDoing::Special3
                | NpcDoing::RunAttack
                | NpcDoing::RunAttackMagic
                | NpcDoing::Pet
                | NpcDoing::Revive
                | NpcDoing::MovePos
                | NpcDoing::KnockBack
                | NpcDoing::Drag
        )
    {
        return (0, 0, 0, None, None);
    }
    let Some(cast) = entity.active_cast else {
        return (0, 0, 0, None, None);
    };
    let Some(entry) = skills.resource_entry(cast.skill_id) else {
        return (
            cast.skill_id,
            u8::from(matches!(entity.doing, NpcDoing::Cast | NpcDoing::Special3)),
            cast.cast_seq,
            None,
            None,
        );
    };
    let style = skills.get(cast.skill_id).map_or(1, |def| {
        if def.skill_type == -1 {
            0
        } else {
            def.skill_type % 100
        }
    });
    let weapon_res = registry.resolve_weapon_by_row(
        entity.equipment.ids.weapon,
        entity.equipment.ids.weapon_hand_mode,
    );
    let weapon_variant = usize::from(
        weapon_res
            .weapon_name
            .as_deref()
            .is_some_and(|name| name.contains('棍')),
    );
    let mounted = entity.equipment.is_riding;
    let is_self_target = matches!(
        cast.target,
        jx2_protocol::WireAttackTarget::EntityId(dw_id) if dw_id == entity.dw_id
    );
    let variant_seed = cast.cast_seq as usize;

    let burst_clip = resolve_skill_ani_name(
        entry,
        mounted,
        false,
        weapon_variant,
        false,
        is_self_target,
        style,
        0,
        variant_seed,
    );
    let (cast_stage, skill_clip) = match entity.doing {
        NpcDoing::Cast => {
            let end_clip = resolve_skill_ani_name(
                entry,
                mounted,
                true,
                weapon_variant,
                false,
                is_self_target,
                style,
                0,
                variant_seed,
            );
            if end_clip.is_some() {
                (1, end_clip)
            } else {
                let combo_next = resolve_skill_ani_name(
                    entry,
                    mounted,
                    false,
                    weapon_variant,
                    false,
                    is_self_target,
                    style,
                    1,
                    variant_seed,
                );
                if combo_next.is_some() && combo_next != burst_clip {
                    (1, combo_next)
                } else {
                    (0, burst_clip)
                }
            }
        }
        // See docs/evidence/khinh-cong-leap-trajectory.md (§4): Special1 plays stage 0 (`AniBurst*`),
        // Special2 holds stage 0 without resetting, and Special3 transitions to stage 1 (`AniEnd*`).
        NpcDoing::Special3 => {
            let end_clip = resolve_skill_ani_name(
                entry,
                mounted,
                true,
                weapon_variant,
                false,
                is_self_target,
                style,
                0,
                variant_seed,
            );
            (1, end_clip.or(burst_clip))
        }
        _ => (0, burst_clip),
    };
    let speed_override = (entry.ani_play_speed > 0).then_some(entry.ani_play_speed as u32);
    (
        cast.skill_id,
        cast_stage,
        cast.cast_seq,
        skill_clip,
        speed_override,
    )
}

#[inline]
fn sanitize_scale_pct(scale: f32, default_pct: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        default_pct
    }
}

fn apply_npc_part_action_state(
    model: &mut Model3D,
    clip_name: Option<&str>,
    looping: bool,
    snap_to_end: bool,
) {
    model.set_looping(looping);
    if let Some(clip) = clip_name {
        if !looping {
            model.set_clip(clip);
        } else {
            set_model_clip_if_changed(model, clip);
        }
    }
    if snap_to_end {
        model.snap_to_end();
    }
}

fn snap_visual_to_end(model: &mut EntityVisualModel) {
    match model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            paperdoll.snap_to_end();
        }
        EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } => {
            model.snap_to_end();
            for weapon in weapons {
                if weapon.model.anim_set.is_some() {
                    weapon.model.snap_to_end();
                }
            }
            if let Some(mount_model) = mount {
                mount_model.snap_to_end();
            }
        }
    }
}

/// Applies `KNpc::Paint` `0x4ae9a0(1)`/`0x4ae9a0(0)` looping parity only for `NpcDoing` states
/// whose fallback `LogicalAction` has the opposite default (`Special4`, `Revive`, `MovePos`,
/// `KnockBack`, `Drag` => looping; `Pet` => non-looping), preserving `PlayerPaperdoll` fallback
/// looping (`body_used_fallback` / missing-`.ani` preservation on `Hurt`/`Block`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (Addendum 2026-12-18).
fn apply_doing_loop_override(instance: &mut EntityVisualInstance, doing: NpcDoing) {
    let paint_looping = doing.is_looping_paint();
    let default_looping = doing.to_logical_action().is_looping();
    let needs_override = paint_looping != default_looping;
    if !needs_override && !instance.doing_loop_override {
        return;
    }
    let target_looping = if needs_override {
        paint_looping
    } else {
        default_looping
    };
    match &mut instance.model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            paperdoll.set_looping(target_looping);
        }
        EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } => {
            model.set_looping(target_looping);
            for weapon in weapons {
                if weapon.model.anim_set.is_some() {
                    weapon.model.set_looping(target_looping);
                }
            }
            if let Some(mount_model) = mount {
                mount_model.set_looping(target_looping);
            }
        }
    }
    instance.doing_loop_override = needs_override;
}
