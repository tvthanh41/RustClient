use super::*;

use super::cosmetics::collect_entity_cosmetic_effects;
impl WorldRenderBridge {
    /// Reconciles active visuals and collects a depth-sorted [`RenderFrame`] without advancing time.
    ///
    /// Calling this method repeatedly between `advance_visuals` ticks has zero timing side effect.
    /// Model and overhead eligibility follow [`WorldState::evaluate_visibility`] independently:
    /// a failed 3D resource or local `attr_c2 & 1` suppresses meshes while retaining eligible overheads.
    pub fn collect_scene(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
    ) -> RenderFrame {
        self.collect_scene_inner(world, camera, palette, options, None)
    }

    /// Reads live status deadlines and resources when building visual feedback. Legacy anchor: 0x004ec1a0.
    pub fn collect_scene_with_offsets(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: &VisualPositionReconciler,
    ) -> RenderFrame {
        self.collect_scene_inner(world, camera, palette, options, Some(reconciler))
    }

    /// Projects queued feedback from world tick timestamps. Legacy anchor: 0x004f8600.
    fn collect_scene_inner(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
    ) -> RenderFrame {
        self.refresh_active_entity_keys(world);
        self.reconcile_active_entities_slice(world, Some(camera), reconciler);
        self.collect_scene_reconciled(world, camera, palette, options, reconciler)
    }

    /// Collects a `RenderFrame` from already-reconciled `active_keys_scratch_ordered`.
    pub(crate) fn collect_scene_reconciled(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
    ) -> RenderFrame {
        let mut frame = RenderFrame::default();
        self.collect_scene_reconciled_into(world, camera, palette, options, reconciler, &mut frame);
        frame
    }

    /// Collects a `RenderFrame` in place from already-reconciled `active_keys_scratch_ordered`,
    /// recycling `SkeletalPose` allocations and all output `Vec` buffers.
    pub(crate) fn collect_scene_reconciled_into(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
        out: &mut RenderFrame,
    ) {
        self.reset_frame(world, out);
        self.prepare_hand_socket_targets(world);
        self.audio
            .retain_active_audio(&self.scratch.active_seen_scratch, world, out);
        self.collect_entities(world, camera, palette, options, reconciler, out);
        out.scene.sort();
        Self::collect_local_statuses(world, out);
        self.collect_missiles(
            world,
            &mut out.missiles,
            &mut out.missile_blurs,
            &mut out.missile_audio_events,
        );
        self.audio
            .collect_skill_audio_events(world, &mut out.skill_audio_events);
        self.audio
            .collect_game_audio_events(world, &mut out.game_audio_events);
        self.collect_ground_objects(world, &mut out.ground_objects);
        self.collect_skill_effects(
            world,
            &self.scratch.entity_sfx_anchors_scratch,
            &mut out.skill_effects,
        );
    }

    fn reset_frame(&mut self, world: &WorldState, out: &mut RenderFrame) {
        out.scene.drain_poses_into(&mut self.scratch.pose_pool);
        out.overlays.clear();
        out.ground_objects.clear();
        out.local_sleep_effect_active = world.local_effect_state().sleep_active();
        out.local_statuses.clear();
        out.missiles.clear();
        out.missile_audio_events.clear();
        out.skill_audio_events.clear();
        out.npc_action_audio_events.clear();
        out.combat_feedback.clear();
        out.skill_effects.clear();
        out.weather = world.subworld.weather;
        out.game_audio_events.clear();
        out.blade_trails.clear();
        out.afterimage_targets.clear();
        out.missile_blurs.clear();
        out.entity_shadows.clear();
        out.decorate_effects.clear();
        self.scratch.entity_sfx_anchors_scratch.clear();
    }

    fn prepare_hand_socket_targets(&mut self, world: &WorldState) {
        // Extract hand sockets for active pos_slot ∈ {3, 4, 6} effects and Attack blade trails.
        self.scratch.hand_socket_targets_scratch.clear();
        for fx in world.skill_effects() {
            if matches!(fx.pos_slot, 3 | 4 | 6) {
                let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
                if world.current_tick >= active_start {
                    if let Some(dw_id) = fx.anchor_dw_id {
                        self.scratch.hand_socket_targets_scratch.insert(dw_id);
                    }
                }
            }
        }
        for &key in &self.scratch.active_keys_scratch_ordered {
            if let Some(entity) = world.get(key) {
                if entity.doing == NpcDoing::Attack {
                    if let Some(cast) = entity.active_cast {
                        if world
                            .skills
                            .resource_entry(cast.skill_id)
                            .is_some_and(|e| !e.blade.trim().is_empty())
                        {
                            self.scratch
                                .hand_socket_targets_scratch
                                .insert(entity.dw_id);
                        }
                    }
                }
            }
        }
    }

    fn collect_local_statuses(world: &WorldState, out: &mut RenderFrame) {
        if world.local_player.is_some() {
            out.local_statuses.extend(
                world
                    .local_statuses
                    .active_snapshot(world.current_tick)
                    .into_iter()
                    .map(|entry| {
                        let title = match entry.word_7() {
                            Some(word_7) => world
                                .status_titles
                                .get(entry.status_id, word_7)
                                .or_else(|| world.status_titles.get(entry.status_id, word_7 & 0xff))
                                .or_else(|| world.status_titles.get(entry.status_id, 0))
                                .map(str::to_owned),
                            None => world
                                .status_titles
                                .get(entry.status_id, 0)
                                .map(str::to_owned),
                        };
                        LocalStatusDescriptor {
                            status_id: entry.status_id,
                            remaining_seconds: entry.remaining_seconds,
                            payload: entry.payload,
                            title,
                        }
                    }),
            );
        }
    }

    fn collect_entities(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
        out: &mut RenderFrame,
    ) {
        for idx in 0..self.scratch.active_keys_scratch_ordered.len() {
            let key = self.scratch.active_keys_scratch_ordered[idx];
            let Some(entity) = world.get(key) else {
                continue;
            };
            let mps = entity_world_mps(entity);
            self.audio.collect_entity_action_audio(
                &self.registry,
                world,
                key,
                entity,
                (mps.x, mps.y),
                &mut out.npc_action_audio_events,
            );
            for view in entity.overhead_feedback.active_entries(world.current_tick) {
                out.combat_feedback.push(CombatFeedbackDescriptor {
                    entity_dw_id: entity.dw_id,
                    world_mps: (mps.x, mps.y),
                    horizontal_offset: view.horizontal_offset,
                    amount: view.amount,
                    kind: view.kind,
                    remaining_ticks: view.remaining_ticks,
                    aliases: view.aliases,
                    blood_config: self.registry.blood_pop_config_for_feedback_kind(view.kind),
                });
            }

            let offset = reconciler.map_or((0.0, 0.0), |r| r.offset(entity.dw_id));
            let visual_mps = apply_mps_offset((mps.x, mps.y), offset);
            let visual_world = WorldMpsCoord::new(visual_mps.0, visual_mps.1, mps.z);
            let mut socket_hl = None;
            let mut socket_hr = None;
            if is_entity_in_viewport_frustum(camera, visual_world)
                && matches!(
                    world.evaluate_visibility(key),
                    VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
                )
            {
                let shadow_display_type = if entity.kind == NpcKind::Player {
                    select_player_body(entity.figure, entity.sex)
                        .body_type
                        .as_str()
                } else {
                    world
                        .templates
                        .res_type_override(&entity.title)
                        .unwrap_or(entity.npc_res_type.as_str())
                };
                if let Some(shadow_size) = self.registry.entity_shadow_size(shadow_display_type) {
                    if let Some(config) = self.registry.shadow_config_for(shadow_size) {
                        let sort_key = calculate_isometric_sort_key(
                            mps.y as f64 + f64::from(offset.1),
                            mps.z as f64,
                        );
                        out.entity_shadows.push(EntityShadowDescriptor {
                            entity_dw_id: entity.dw_id,
                            world_mps: visual_mps,
                            map_z: mps.z,
                            shadow_size,
                            sort_key,
                            config,
                        });
                    }
                }
                if let Some(instance) = self.visuals.get_mut(&key) {
                    (socket_hl, socket_hr) = collect_model(
                        &mut self.scratch,
                        &self.registry,
                        instance,
                        ModelContext {
                            world,
                            key,
                            entity,
                            mps,
                            offset,
                        },
                        out,
                    );
                } else {
                    let default_scale_pct = if entity.kind == NpcKind::Player {
                        DEFAULT_PLAYER_SCALE_PCT
                    } else {
                        DEFAULT_NPC_SCALE_PCT
                    };
                    let world_transform =
                        entity_world_transform_with_offset(entity, default_scale_pct, offset);
                    collect_entity_cosmetic_effects(
                        &self.registry,
                        world,
                        key,
                        entity,
                        world_transform,
                        None,
                        None,
                        (None, None),
                        &mut out.decorate_effects,
                    );
                }
            }

            self.scratch.entity_sfx_anchors_scratch.insert(
                entity.dw_id,
                EntitySfxAnchor {
                    socket_hl,
                    socket_hr,
                    stature_height: entity.stature_offset,
                    dir: entity.dir,
                    visual_mps,
                },
            );

            Self::collect_cast_effects(world, entity, socket_hl, socket_hr, out);
            collect_overhead_if_visible(
                &OverheadCollectContext {
                    world,
                    camera,
                    palette,
                    options,
                },
                key,
                entity,
                offset,
                visual_mps,
                &mut out.overlays,
            );
        }
    }

    fn collect_cast_effects(
        world: &WorldState,
        entity: &WorldEntity,
        socket_hl: Option<SocketMatrix>,
        socket_hr: Option<SocketMatrix>,
        out: &mut RenderFrame,
    ) {
        if let Some(cast) = entity.active_cast {
            if matches!(
                entity.doing,
                NpcDoing::Attack
                    | NpcDoing::Cast
                    | NpcDoing::SpecialSkill
                    | NpcDoing::Special1
                    | NpcDoing::Special2
                    | NpcDoing::Special3
            ) {
                if let Some(entry) = world.skills.resource_entry(cast.skill_id) {
                    if entity.doing == NpcDoing::Attack && !entry.blade.trim().is_empty() {
                        out.blade_trails.push(BladeTrailRenderDescriptor {
                            entity_dw_id: entity.dw_id,
                            cast_seq: cast.cast_seq,
                            blade: entry.blade.clone(),
                            blade_ani: entry.blade_ani.clone(),
                            blade_mtl: entry.blade_mtl.clone(),
                            elapsed_ms: entity.cur_frame as f32 * SIMULATION_TICK_MS,
                            weapon_hand_mode: entity.equipment.ids.weapon_hand_mode,
                            socket_hr,
                            socket_hl,
                            screen_blend: true,
                        });
                    }
                    if entry.blur_num > 0 {
                        let interval_ticks = entry.blur_interval.max(1) as u32;
                        out.afterimage_targets.push(AfterimageTargetDescriptor {
                            entity_dw_id: entity.dw_id,
                            blur_num: entry.blur_num as u32,
                            blur_interval_ms: (f32::from(interval_ticks as u16)
                                * SIMULATION_TICK_MS)
                                .round()
                                .max(1.0) as u32,
                        });
                    }
                }
            }
        }
    }

    fn collect_ground_objects(
        &self,
        world: &WorldState,
        out: &mut Vec<GroundObjectRenderDescriptor>,
    ) {
        for obj in world.ground_objects.iter() {
            let entry = world.ground_objects.entry_for(obj.data_id);
            out.push(GroundObjectRenderDescriptor {
                obj_id: obj.obj_id,
                data_id: obj.data_id,
                kind: obj.kind,
                mps_x: obj.mps_x,
                mps_y: obj.mps_y,
                dir: obj.normalized_dir(),
                state: obj.state,
                lifetime_remaining: obj.lifetime_remaining,
                param0: obj.param0,
                param1: obj.param1,
                label: obj.formatted_label(),
                name_color_argb: obj.name_color_argb(),
                visual_metrics: world.ground_objects.visual_metrics_for(obj),
                mesh: entry.map_or_else(String::new, |e| e.mesh.clone()),
                mtl: entry.map_or_else(String::new, |e| e.mtl.clone()),
                image_or_sfx: entry.map_or_else(String::new, |e| e.image_or_sfx.clone()),
                sound: entry.map_or_else(String::new, |e| e.sound.clone()),
            });
        }
        out.sort_unstable_by_key(|d| d.obj_id);
    }

    /// Projects active missile phases into the existing frame queue. Legacy anchor: 0x005ea420.
    fn collect_missiles(
        &mut self,
        world: &WorldState,
        missiles: &mut Vec<MissileRenderDescriptor>,
        missile_blurs: &mut Vec<MissileBlurDescriptor>,
        missile_audio_events: &mut Vec<MissileAudioEvent>,
    ) {
        self.presented_missile_phases
            .retain(|key, _| world.missiles.get(*key).is_some());

        for (key, m) in world.missiles.iter() {
            if m.phase == MissilePhase::Wait {
                continue;
            }

            let res = world.missile_table.get_res(m.def_id);
            match m.phase {
                MissilePhase::Wait => unreachable!(),
                MissilePhase::Fly => {
                    let sfx_raw = res.map(|r| r.fly_sfx_raw.clone()).unwrap_or_default();
                    let world_mps = map_to_mps(&m.spatial);
                    let mps_xy = (world_mps.x, world_mps.y);
                    let dir = if m.move_kind != 0 { m.dir } else { 0 };
                    let elapsed_ms = world.current_tick.saturating_sub(m.phase_start_tick) as f32
                        * SIMULATION_TICK_MS;
                    missiles.push(MissileRenderDescriptor {
                        def_id: m.def_id,
                        phase: m.phase,
                        world_mps: mps_xy,
                        height: m.height,
                        dir,
                        sfx_raw,
                        elapsed_ms,
                        crit: false,
                    });
                    if let Some(res_def) = res {
                        if res_def.blur_num > 0 && !res_def.fly_sfx_raw.is_empty() {
                            let interval_ticks = res_def.blur_interval.max(1) as u32;
                            missile_blurs.push(MissileBlurDescriptor {
                                missile_key: key,
                                def_id: m.def_id,
                                world_mps: mps_xy,
                                height: m.height,
                                dir,
                                blur_num: res_def.blur_num as u32,
                                blur_interval_ms: (interval_ticks as f32 * SIMULATION_TICK_MS)
                                    .round()
                                    .max(1.0)
                                    as u32,
                                sfx_raw: res_def.fly_sfx_raw.clone(),
                                elapsed_ms,
                            });
                        }
                    }
                    if self.presented_missile_phases.get(&key) != Some(&MissilePhase::Fly) {
                        self.presented_missile_phases.insert(key, MissilePhase::Fly);
                        missile_audio_events.push(MissileAudioEvent {
                            def_id: m.def_id,
                            phase: MissilePhase::Fly,
                            sound_index: 0,
                            sound_raw: res.map(|r| r.fly_sound_raw.clone()).unwrap_or_default(),
                            world_mps: mps_xy,
                        });
                    }
                }
                MissilePhase::Collision | MissilePhase::Vanish => {
                    // Terminal phase audio is captured once in `WorldState::consume_missile_phase_sfx_events`
                    // so single-tick missiles never drop their Collision/Vanish sound.
                    self.presented_missile_phases.insert(key, m.phase);
                }
            }
        }

        self.audio.drain_missile_audio(world, missile_audio_events);
    }

    fn collect_skill_effects(
        &self,
        world: &WorldState,
        entity_anchors: &HashMap<u32, EntitySfxAnchor>,
        out: &mut Vec<SkillEffectRenderDescriptor>,
    ) {
        out.reserve(world.skill_effects().len());
        for fx in world.skill_effects() {
            let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
            if world.current_tick < active_start {
                continue;
            }
            let anchored_entity = fx
                .anchor_dw_id
                .and_then(|dw_id| world.get_by_dw_id(dw_id))
                .and_then(|key| world.get(key));
            if fx.persist_owner.is_some()
                && anchored_entity.is_none_or(|entity| entity.region_slot.is_none())
            {
                continue;
            }
            let anchor = fx
                .anchor_dw_id
                .and_then(|dw_id| entity_anchors.get(&dw_id).copied())
                .unwrap_or_else(|| {
                    anchored_entity.map_or(
                        EntitySfxAnchor {
                            socket_hl: None,
                            socket_hr: None,
                            stature_height: 0,
                            dir: 0,
                            visual_mps: fx.fallback_mps,
                        },
                        |entity| {
                            let mps = entity.mps_pos();
                            EntitySfxAnchor {
                                socket_hl: None,
                                socket_hr: None,
                                stature_height: entity.stature_offset,
                                dir: entity.dir,
                                visual_mps: (mps.x, mps.y),
                            }
                        },
                    )
                });

            let elapsed_ticks = world.current_tick.saturating_sub(active_start);
            let elapsed_ms = elapsed_ticks as f32 * SIMULATION_TICK_MS;
            let base_mps = anchor.visual_mps;
            let dir = if fx.rotate_by_dir {
                fx.dir_override.unwrap_or(anchor.dir)
            } else {
                0
            };

            // See docs/evidence/skill-animation-and-3e-sfx-rendering.md (Addendum U-SFX-1).
            if fx.pos_slot == 6 {
                let height = fx.height_override.unwrap_or(0);
                for socket in [anchor.socket_hl, anchor.socket_hr] {
                    out.push(SkillEffectRenderDescriptor {
                        raw_sfx_path: fx.raw_sfx_path.clone(),
                        world_mps: base_mps,
                        height,
                        elapsed_ms,
                        looping: fx.looping,
                        crit: fx.crit,
                        socket_world_transform: socket,
                        dir,
                        rotate_by_dir: fx.rotate_by_dir,
                        render_below_entity: false,
                    });
                }
                continue;
            }

            let (world_mps, resolved_height, socket_world_transform, render_below_entity) =
                match fx.pos_slot {
                    0 => (base_mps, 0, None, fx.height_override.is_none()),
                    1 => (base_mps, 0, None, false),
                    2 => (
                        base_mps,
                        anchor.stature_height.saturating_add(5),
                        None,
                        false,
                    ),
                    3 => {
                        let fallback_h = if anchor.socket_hl.is_some() {
                            0
                        } else {
                            anchor.stature_height / 2
                        };
                        (base_mps, fallback_h, anchor.socket_hl, false)
                    }
                    4 => {
                        let fallback_h = if anchor.socket_hr.is_some() {
                            0
                        } else {
                            anchor.stature_height / 2
                        };
                        (base_mps, fallback_h, anchor.socket_hr, false)
                    }
                    5 => {
                        let angle = (elapsed_ms * 0.001) * SFX_ORBIT_RAD_PER_SEC;
                        let orbit_x = base_mps.0.saturating_add(
                            (angle.cos() * DEFAULT_SFX_ORBIT_RADIUS_MPS).round() as i32,
                        );
                        let orbit_y = base_mps.1.saturating_add(
                            (angle.sin() * DEFAULT_SFX_ORBIT_RADIUS_MPS).round() as i32,
                        );
                        ((orbit_x, orbit_y), anchor.stature_height / 2, None, false)
                    }
                    _ => (base_mps, 0, None, false),
                };

            out.push(SkillEffectRenderDescriptor {
                raw_sfx_path: fx.raw_sfx_path.clone(),
                world_mps,
                height: fx.height_override.unwrap_or(resolved_height),
                elapsed_ms,
                looping: fx.looping,
                crit: fx.crit,
                socket_world_transform,
                dir,
                rotate_by_dir: fx.rotate_by_dir,
                render_below_entity,
            });
        }
    }
}
#[inline]
pub(super) fn apply_mps_offset(mps: (i32, i32), offset: (f32, f32)) -> (i32, i32) {
    let dx = if offset.0.is_finite() {
        offset.0.round() as i32
    } else {
        0
    };
    let dy = if offset.1.is_finite() {
        offset.1.round() as i32
    } else {
        0
    };
    (mps.0.saturating_add(dx), mps.1.saturating_add(dy))
}
#[inline]
pub(super) fn is_entity_in_viewport_frustum(
    camera: &IsometricCamera,
    world_mps: WorldMpsCoord,
) -> bool {
    let vp_w = camera.viewport_width as f32;
    let vp_h = camera.viewport_height as f32;
    let margin = ENTITY_FRUSTUM_MARGIN_PX * camera.zoom_scale().max(0.0);
    let screen = camera.world_to_screen(world_mps);
    screen.x >= -margin
        && screen.x <= vp_w + margin
        && screen.y >= -margin
        && screen.y <= vp_h + margin
}

/// Conservative screen-bounds pre-check for overhead overlays projecting both foot (selection ring)
/// and head (HP bar, nameplate stack, chat bubble, stall banner, quest marker) anchors.
fn is_overhead_potentially_visible(
    world: &WorldState,
    entity: &WorldEntity,
    camera: &IsometricCamera,
    visual_mps: (i32, i32),
) -> bool {
    let scale = camera.zoom_scale();
    if !scale.is_finite() || scale <= 0.0 {
        return true;
    }
    let foot = camera.world_to_screen(WorldMpsCoord::new(visual_mps.0, visual_mps.1, entity.map_z));
    let head = camera.world_to_screen(WorldMpsCoord::new(
        visual_mps.0,
        visual_mps.1,
        entity
            .map_z
            .saturating_add(entity.stature_offset)
            .saturating_add(doing_overhead_extra_z(entity)),
    ));
    if !foot.x.is_finite() || !foot.y.is_finite() || !head.x.is_finite() || !head.y.is_finite() {
        return true;
    }

    let active_chat_bubble = entity
        .chat_bubble
        .as_ref()
        .filter(|b| world.current_tick.saturating_sub(b.spawn_tick) < u64::from(b.duration_ticks));

    // Content-aware horizontal half-width covering longest nameplate line, stall banner, HP bar, ring, and chat bubble.
    let mut max_chars = entity.name.chars().count().saturating_add(7);
    max_chars = max_chars.max(
        entity
            .tong_name
            .chars()
            .count()
            .saturating_add(entity.tong_title.chars().count())
            .saturating_add(1),
    );
    max_chars = max_chars.max(entity.stall_name.chars().count());
    max_chars = max_chars.max(entity.secondary_name.chars().count());
    if entity.kind == NpcKind::Kind13 && entity.master.dw_id != 0 {
        let master_chars = entity
            .master
            .key
            .and_then(|mk| world.get(mk))
            .filter(|m| m.dw_id == entity.master.dw_id)
            .map_or(32, |m| m.name.chars().count().saturating_add(2));
        max_chars = max_chars.max(master_chars);
    }

    let text_half_w = (max_chars.max(4) as f32) * (f32::from(OVERHEAD_FONT_SIZE_PX) * 0.5) + 16.0;
    let mut half_w_px = text_half_w.max(48.0);
    let mut z_above: i32 = 120;
    let mut top_element_px: f32 = 28.0;

    if active_chat_bubble.is_some() {
        half_w_px = half_w_px.max(192.0);
        z_above = z_above.saturating_add(96);
        top_element_px = top_element_px.max(72.0);
    }
    if entity.stall_state > 0 {
        z_above = z_above.saturating_add(36);
    }
    if entity.quest_marker.is_some() {
        z_above = z_above.saturating_add(20);
    }

    // Matches `IsometricCamera::world_to_screen` Z elevation factor (`887 / 1024 * scale`).
    let top_margin_px =
        (z_above as f32) * jx2_render::Z_ELEVATION_SCREEN_FACTOR * scale + top_element_px + 24.0;
    let bottom_margin_px = 24.0;

    let vp_w = camera.viewport_width.max(1) as f32;
    let vp_h = camera.viewport_height.max(1) as f32;
    let min_x = foot.x.min(head.x) - half_w_px;
    let max_x = foot.x.max(head.x) + half_w_px;
    let min_y = foot.y.min(head.y) - top_margin_px;
    let max_y = foot.y.max(head.y) + bottom_margin_px;

    max_x >= 0.0 && min_x <= vp_w && max_y >= 0.0 && min_y <= vp_h
}

struct OverheadCollectContext<'a> {
    world: &'a WorldState,
    camera: &'a IsometricCamera,
    palette: &'a NameColorPalette,
    options: &'a OverheadDisplayOptions,
}

fn collect_overhead_if_visible(
    ctx: &OverheadCollectContext<'_>,
    key: EntityKey,
    entity: &WorldEntity,
    offset: (f32, f32),
    visual_mps: (i32, i32),
    out: &mut Vec<OverheadOverlayDescriptor>,
) {
    if !is_overhead_potentially_visible(ctx.world, entity, ctx.camera, visual_mps) {
        return;
    }
    if let Some(overlay) =
        build_overhead_with_offset(ctx.world, key, ctx.camera, ctx.palette, ctx.options, offset)
    {
        out.push(overlay);
    }
}

#[inline]
fn read_hand_sockets_from_pose(
    model: &Model3D,
    pose: &SkeletalPose,
) -> (Option<SocketMatrix>, Option<SocketMatrix>) {
    let socket_hl = model
        .socket_world_matrix_from_pose(pose, "S_HL")
        .or_else(|| model.socket_world_matrix_from_pose(pose, "s_hand_l"));
    let socket_hr = model
        .socket_world_matrix_from_pose(pose, "S_HR")
        .or_else(|| model.socket_world_matrix_from_pose(pose, "s_hand_r"));
    (socket_hl, socket_hr)
}

struct ModelContext<'a> {
    world: &'a WorldState,
    key: EntityKey,
    entity: &'a WorldEntity,
    mps: WorldMpsCoord,
    offset: (f32, f32),
}

fn collect_model(
    scratch: &mut FrameScratch,
    registry: &NpcResRegistry,
    instance: &mut EntityVisualInstance,
    context: ModelContext<'_>,
    out: &mut RenderFrame,
) -> (Option<SocketMatrix>, Option<SocketMatrix>) {
    let ModelContext {
        world,
        key,
        entity,
        mps,
        offset,
    } = context;
    let (mut socket_hl, mut socket_hr) = (None, None);
    let tint =
        resolve_entity_status_tint_with_table(world, key, entity, &registry.color_adjustment);

    let sort_key = calculate_isometric_sort_key(mps.y as f64 + f64::from(offset.1), mps.z as f64);
    let world_transform = entity_world_transform_with_offset(entity, instance.scale_pct, offset);
    let entity_id = u64::from(entity.dw_id);
    let needs_hand_sockets = scratch.hand_socket_targets_scratch.contains(&entity.dw_id)
        || entity.decoded_mantle().is_some();

    match &mut instance.model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            let poses = apply_paperdoll_world_transform_with_poses_pooled(
                paperdoll,
                world_transform,
                &mut scratch.pose_scratch,
                &mut scratch.pose_pool,
            );
            if needs_hand_sockets {
                if let (Some(body), Some(body_pose)) = (&paperdoll.body, poses.body.as_ref()) {
                    (socket_hl, socket_hr) = read_hand_sockets_from_pose(body, body_pose);
                }
            }
            collect_entity_cosmetic_effects(
                registry,
                world,
                key,
                entity,
                world_transform,
                paperdoll.body.as_ref().zip(poses.body.as_ref()),
                paperdoll.mount.as_ref().zip(poses.mount.as_ref()),
                (socket_hl, socket_hr),
                &mut out.decorate_effects,
            );
            out.scene.push_paperdoll_with_poses_pooled(
                (SceneLayer::WorldEntity, sort_key, entity_id),
                paperdoll,
                (poses.mount, poses.body),
                (BlendMode::Opaque, tint),
                (&mut scratch.pose_scratch, &mut scratch.pose_pool),
            );
        }
        EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } => {
            let body_pose = apply_normal_npc_world_transform_with_pose_pooled(
                model,
                weapons,
                mount.as_mut(),
                world_transform,
                &mut scratch.pose_scratch,
                &mut scratch.pose_pool,
            );
            if needs_hand_sockets {
                (socket_hl, socket_hr) = read_hand_sockets_from_pose(model, &body_pose);
            }
            collect_entity_cosmetic_effects(
                registry,
                world,
                key,
                entity,
                world_transform,
                Some((model, &body_pose)),
                None,
                (socket_hl, socket_hr),
                &mut out.decorate_effects,
            );
            if let Some(mount_model) = mount {
                out.scene.push_model_pooled(
                    SceneLayer::WorldEntity,
                    sort_key,
                    entity_id,
                    mount_model,
                    (BlendMode::Opaque, tint),
                    (&mut scratch.pose_scratch, &mut scratch.pose_pool),
                );
            }
            out.scene.push_model_with_pose(
                SceneLayer::WorldEntity,
                sort_key,
                entity_id,
                model,
                body_pose,
                (BlendMode::Opaque, tint),
            );
            for weapon in weapons {
                out.scene.push_model_pooled(
                    SceneLayer::WorldEntity,
                    sort_key,
                    entity_id,
                    &weapon.model,
                    (BlendMode::Opaque, tint),
                    (&mut scratch.pose_scratch, &mut scratch.pose_pool),
                );
            }
        }
    }
    (socket_hl, socket_hr)
}
