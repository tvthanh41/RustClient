use super::attributes::{
    apply_player_vital_sync, initial_stats_from_player_sync, vital_sync_from_player_sync,
};
use super::commands::apply_attack_cast_state;
use super::*;

impl WorldSyncHandler {
    fn note_anomalous_sex(&mut self, player_id: u32, sex: u8) {
        if sex != 0 && RoleSex::from_wire(sex).is_none() {
            self.stats.anomalous_sex += 1;
            tracing::debug!(player_id, sex, "0x23 anomalous sex byte");
        }
    }

    /// `0x23` `S2C_PlayerNormalSync`: creates or binds local player and applies login position,
    /// appearance, and attributes.
    ///
    /// Copies sex, figure, level, stall name, and secondary name. Title is preserved from `0x24`.
    pub(super) fn on_player_normal_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cPlayerNormalSync,
    ) {
        self.note_anomalous_sex(p.player_id, p.sex);
        if let Some(key) = world.local_player {
            match world.get_mut(key) {
                Some(entity) if entity.dw_id == p.player_id => {
                    apply_player_fields(entity, p);
                    world.bind_local_player_counterpart(key, p.player_id);
                    world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                    apply_player_normal_world_attrs(world, key, p);
                    self.stats.updated += 1;
                    self.apply_login_position(world, key, p);
                    return;
                }
                Some(_) => {
                    world.unbind_local_player_counterpart(true);
                    let _ = world.remove_entity(key);
                }
                None => {
                    world.unbind_local_player_counterpart(false);
                }
            }
        }

        if let Some(key) = world.get_by_dw_id(p.player_id) {
            // A remote player entity may already exist from `0x24`; bind it and refresh the
            // singleton `Player` fields instead of spawning a duplicate.
            if world.bind_local_player_counterpart(key, p.player_id) {
                world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                if let Some(entity) = world.get_mut(key) {
                    apply_player_fields(entity, p);
                }
                apply_player_normal_world_attrs(world, key, p);
                self.stats.updated += 1;
                self.apply_login_position(world, key, p);
            }
            return;
        }

        let mut entity = WorldEntity::new_baseline(p.player_id);
        entity.level = u16::from(p.level);
        entity.sex = p.sex;
        entity.figure = p.figure;
        entity.kind = NpcKind::Player;
        entity.series = FiveElementSeries::Unknown;
        entity.camp = p.camp;
        entity.route = p.camp;
        entity.current_camp = current_camp_from_camp(p.camp);
        entity.name = p.name.clone();
        entity.tong_name = p.tong_name.clone();
        entity.tong_title = p.tong_title.clone();
        entity.tong_figure = p.tong_field;
        entity.tong_flag = p.tong_flag;
        entity.stall_name = p.stall_name.clone();
        entity.secondary_name = p.secondary_name.clone();
        entity.walk_speed = world.templates.player_walk_speed;
        entity.run_speed = world.templates.player_run_speed;
        entity.jump_speed = 20;
        entity.life_percent = player_life_percent(p);
        entity.spatial = Default::default();
        entity.player_normal_sync_mirror = player_normal_sync_mirror_from(p);
        entity.relation_byte_210 = Some(p.aux_0c as i8);
        entity.tong_name_id = Some(p.tong_name_id);
        entity.stat_sync = CharacterStatSync {
            unspent_stat_points: Some(0),
            confirmed_base: initial_stats_from_player_sync(p),
            effective: initial_stats_from_player_sync(p),
            ..Default::default()
        };
        entity.vital_sync = vital_sync_from_player_sync(p);
        // Apply state flags word (bit 0x1 overrides sex byte).
        apply_player_state_flags(&mut entity, p.state_flags);

        match world.spawn_entity(entity) {
            Ok(key) => {
                world.bind_local_player_counterpart(key, p.player_id);
                world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                apply_player_normal_world_attrs(world, key, p);
                self.stats.spawned += 1;
                self.apply_login_position(world, key, p);
            }
            Err(error) => {
                tracing::warn!(player_id = p.player_id, %error, "0x23 local player spawn failed");
            }
        }
    }

    /// Applies the login position (MPS pixel coordinates) to the local player.
    ///
    /// Negative coordinates are ignored.
    /// `TODO(FEAT-11-05-14)`: decide teleport-vs-walk fidelity and model side effects.
    fn apply_login_position(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cPlayerNormalSync,
    ) {
        // `TODO(FEAT-11-05-14)`: teleport-vs-walk fidelity and motion side effects.
        if p.map_x < 0 || p.map_y < 0 {
            return;
        }
        let mps = WorldMpsCoord::new_2d(p.map_x, p.map_y);
        if let Err(error) = world.set_entity_mps_pos(key, mps) {
            tracing::warn!(player_id = p.player_id, %error, "0x23 login position update failed");
        }
    }

    /// `0x58` `S2C_NpcPlayerSync`: binds a remote `KPlayer` counterpart (slot `>= 2`),
    /// spawning a provisional `NpcKind::Player` entity when absent (`0x004ec8c0..0x004ecb55`).
    pub(super) fn on_npc_player_sync(&mut self, world: &mut WorldState, p: &S2cNpcPlayerSync) {
        let mps = WorldMpsCoord::new_2d(p.mps_x, p.mps_y);
        let key = if let Some(key) = world.get_by_dw_id(p.dw_id) {
            self.stats.updated += 1;
            key
        } else {
            let Some(key) = self.spawn_provisional(world, p.dw_id, 0, mps, NpcKind::Player) else {
                return;
            };
            self.stats.spawned += 1;
            key
        };

        if world.bind_remote_player_counterpart(key, p.dw_id).is_none() {
            return;
        }
        if let Some(entity) = world.get_mut(key) {
            entity.entity_flags |= 0x200 | 0x2;
            if p.has_extra != 0 && !p.name.is_empty() {
                entity.name = p.name.clone();
            }
        }
        if p.has_extra != 0 && p.extra_id != 0 {
            tracing::debug!(
                dw_id = p.dw_id,
                extra_id = p.extra_id,
                resolved = world.get_by_dw_id(p.extra_id).is_some(),
                "0x58 extra_id observed"
            );
        }
    }

    /// `0x24` `S2C_NpcNormalSync`: resolves template and applies full spawn header
    /// (position, appearance, state, guild/stall strings).
    pub(super) fn on_npc_normal_sync(&mut self, world: &mut WorldState, p: &S2cNpcNormalSync) {
        let mps = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            // Updating an existing entity by dw_id is a deliberate Rust robustness choice.
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x24 duplicate position update failed");
            }
            if Some(key) != world.local_player {
                world.mark_counterpart_verified_absent(key);
            }
            self.stats.updated += 1;
            key
        } else {
            match world.spawn_from_setting_idx(p.id, p.npc_setting_idx, Some((mps.x, mps.y))) {
                Ok(key) => {
                    world.mark_counterpart_verified_absent(key);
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
                            world.mark_counterpart_verified_absent(key);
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
        // Resolve master and linked entity keys before borrowing entity.
        let resolved_master_key = (p.master_id != 0)
            .then(|| world.get_by_dw_id(p.master_id))
            .flatten();
        let resolved_linked_key = (p.linked_npc_ids[0] != 0)
            .then(|| world.get_by_dw_id(p.linked_npc_ids[0]))
            .flatten();

        let is_local = world.local_player == Some(key);
        let Some((entity, templates)) = world.entity_and_templates_mut(key) else {
            return;
        };

        Self::apply_npc_identity(entity, templates, p);
        Self::apply_npc_links(entity, p, resolved_master_key, resolved_linked_key);
        let initial_attack_cmd = self.apply_initial_command(entity, templates, p, is_local);
        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
            || matches!(
                entity.kind,
                NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
            )
        {
            entity.quest_marker = None;
        }
        let is_dead_or_corpse = matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse);
        if is_dead_or_corpse {
            world.clear_entity_persist_effects(p.id);
        }
        if let Some(decoded) = initial_attack_cmd {
            apply_attack_cast_state(world, key, &decoded);
        }
        Self::apply_npc_attributes(world, key, p);
        Self::link_owned_entities(world, key, p);
    }

    fn apply_npc_identity(
        entity: &mut WorldEntity,
        templates: &NpcTemplateTable,
        p: &S2cNpcNormalSync,
    ) {
        entity.kind = NpcKind::from_raw(i32::from(p.kind));
        entity.series = FiveElementSeries::from_raw(i32::from(p.series));
        entity.camp = p.camp;
        entity.route = p.camp;
        entity.current_camp = current_camp_from_camp(p.camp);
        // 0x24 writes raw NPC +0xb0 (VA 0x004e3740).
        entity.custom_camp = Some(p.aux_c7);
        // 0x24 extracts position and dir; life_percent stays untouched.
        entity.dir = p.position.dir & 0x3F;
        // Non-empty wire name updates entity name; empty preserves existing.
        if !p.name.is_empty() {
            entity.name = if p.kind == 5 {
                p.name.clone()
            } else {
                templates.resolve_display_name(&p.name).to_string()
            };
        }
        // Non-empty wire title updates entity title; empty preserves existing.
        // `0x23` carries no title slot, so this is the sole producer.
        if !p.title.is_empty() {
            entity.title.clone_from(&p.title);
        }
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
        entity.stall_name.clone_from(&p.stall_name);
        // Secondary name: 0x24 and 0x23 write the same secondary_name field.
        entity.secondary_name.clone_from(&p.secondary_name);
        // `0x004e35f5 -> 0x0050ab70` applies `p.state_flags` (bits `0x0008` and `0x1000` gated on Player).
        apply_player_state_flags(entity, p.state_flags);
        // Paperdoll block and mode/+0x25c/+0x260/+0x264 fields apply to Player (kind 5) only;
        // extra appearance slots apply to all kinds.
        if p.kind == 5 {
            entity.figure = p.series as u8; // S2C 0x24 +0x18 is the player body figure (evidence §4)
            entity.equipment = equipment_from_raw(&p.equipment);
            entity.set_riding(entity.equipment.ids.horse > 0 || (p.state_flags & 0x8) != 0);
            entity.relation_byte_210 = Some(p.aux_flags_57_5d[0] as i8);
            entity.relation_mode_211 = Some((p.aux_flags_57_5d[1] & 0x0f) as i8);
            entity.relation_submode_212 = Some((p.aux_flags_57_5d[1] >> 4) as i8);
            entity.tong_name_id = Some(p.tong_name_id);
            entity.tong_figure = p.tong_figure;
            entity.tong_flag = p.tong_flag;
            // `KNpc+0x1d8 == -1` custom text title mode when `(genre, detail) == (0xff, 0xffff)`.
            entity.custom_text_title_enabled = (p.tong_banner_raw & 0x00ff_ffff) == 0x00ff_ffff;
            let masked = p.tong_banner_raw & 0x00ff_ffff;
            entity.active_title = if masked == 0 {
                None
            } else if entity.custom_text_title_enabled {
                Some((0xff, 0xffff))
            } else {
                Some((((masked >> 16) & 0xff) as u8, (masked & 0xffff) as u16))
            };
        } else {
            entity.equipment.extra_slots = p.equipment.extra_slots;
            entity.tong_figure = 0;
            entity.tong_flag = 0;
        }
    }

    fn apply_npc_links(
        entity: &mut WorldEntity,
        p: &S2cNpcNormalSync,
        resolved_master_key: Option<EntityKey>,
        resolved_linked_key: Option<EntityKey>,
    ) {
        if p.kind == 13 {
            set_flag(
                &mut entity.entity_flags,
                0x4000_0000,
                p.aux_flags_57_5d[0] & 1 != 0,
            );
            // Kind 13 stores master_id.
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
        } else if p.kind == 7 {
            // Kind 7 stores master_id and linked_npc_ids[0].
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
            entity.linked = LinkedEntityRef {
                dw_id: p.linked_npc_ids[0],
                key: resolved_linked_key,
            };
        }
    }

    fn apply_initial_command(
        &mut self,
        entity: &mut WorldEntity,
        templates: &NpcTemplateTable,
        p: &S2cNpcNormalSync,
        is_local: bool,
    ) -> Option<DecodedAttackCommand> {
        // State byte maps to initial SendCommand id (`0x004e3662..0x004e36f7`).
        let mut initial_attack_cmd: Option<DecodedAttackCommand> = None;
        entity.initial_command_id = 0;
        entity.initial_command_params = [
            p.command_params[0],
            p.command_params[1],
            p.command_params[2],
            0,
            0,
        ];
        if let Some(command_id) = initial_doing_from_state_byte(p.state_byte) {
            entity.initial_command_id = command_id as u8;
            if command_id == 5 && p.command_params[0] == -1 {
                // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md (`0x49eced..0x49ed57`):
                // cmd 5 with X = -1 rewrites local to Attack and drops for remote entities.
                entity.target_mps = None;
                entity.cur_frame = 0;
                entity.active_cast = None;
                entity.leap = None;
                entity.rush = None;
                if is_local {
                    let param_z = p.command_params[2] as u32;
                    let skill_id = (param_z & 0x00ff_ffff) as u16;
                    let skill_level = ((param_z >> 24) & 0xff) as u8;
                    let decoded = DecodedAttackCommand {
                        cmd_kind: NpcCommandKind::Walk,
                        skill_id,
                        skill_level,
                        target: WireAttackTarget::EntityId(p.command_params[1] as u32),
                        param4: 0,
                        param5: 0,
                    };
                    entity.doing = NpcDoing::Attack;
                    entity.total_frames = entity
                        .resolve_command_duration(NpcDoing::Attack, None)
                        .frames
                        .max(1);
                    entity.last_skill_id = skill_id;
                    entity.last_skill_level = skill_level;
                    entity.last_attack_target = Some(decoded.target);
                    initial_attack_cmd = Some(decoded);
                } else {
                    entity.doing = NpcDoing::Stand;
                    entity.total_frames = 0;
                }
            } else if command_id == 3 {
                initial_attack_cmd =
                    Some(Self::apply_initial_attack(entity, templates, p, command_id));
            } else {
                match doing_from_command_id(command_id) {
                    Some(doing) => {
                        entity.doing = doing;
                        entity.target_mps = None;
                        entity.cur_frame = 0;
                        entity.active_cast = None;
                        entity.leap = None;
                        entity.rush = None;
                        // Command-specific frame budgets (`z_unpacked.exe` `0x004e3662..0x004e36f7`):
                        // Reachable `None`/`Stand` entries in `INITIAL_DOING_TABLE` (`0x01` idx 0,
                        // `0x02` idx 1, `0x0c` idx 12, `0x10` idx 18) use 0 directly without fallback
                        // tracking (`0x0d`, `0x12`, `0x18`, `0x1c` are unreachable from `0x24` and
                        // handled in `0x26`), commands 5/6/7 use template reaction budgets,
                        // commands 8 and 11 use fixed 0x36 frames (`0x004a2a60`, `0x004a4040`),
                        // command 9 (`Corpse`) uses 0 for non-players (`0x004a3f87`),
                        // and command 10 uses full-width `param_y` (`0x004a400b`). Other commands
                        // use metadata or fallback.
                        entity.total_frames = resolve_npc_normal_initial_total_frames(
                            entity,
                            templates,
                            command_id,
                            doing,
                            p.command_params[1],
                        );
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
        }
        initial_attack_cmd
    }

    fn apply_initial_attack(
        entity: &mut WorldEntity,
        templates: &NpcTemplateTable,
        p: &S2cNpcNormalSync,
        command_id: u32,
    ) -> DecodedAttackCommand {
        entity.initial_command_params = p.command_params;
        entity.doing = NpcDoing::Attack;
        entity.cur_frame = 0;
        entity.target_mps = None;
        entity.active_cast = None;
        entity.leap = None;
        entity.rush = None;
        entity.total_frames = resolve_npc_normal_initial_total_frames(
            entity,
            templates,
            command_id,
            NpcDoing::Attack,
            p.command_params[1],
        );
        let x = p.command_params[0];
        let y = p.command_params[1];
        let z = p.command_params[2] as u32;
        let skill_id = (z & 0xffff) as u16;
        let skill_level = ((z >> 16) & 0xff) as u8;
        let target = if x == -1 {
            WireAttackTarget::EntityId(y as u32)
        } else if x == -2 {
            WireAttackTarget::CursorToken(y)
        } else {
            WireAttackTarget::GroundMps { x, y }
        };
        let decoded = DecodedAttackCommand {
            cmd_kind: NpcCommandKind::Attack,
            skill_id,
            skill_level,
            target,
            param4: p.command_params[3],
            param5: p.command_params[4],
        };
        entity.last_skill_id = skill_id;
        entity.last_skill_level = skill_level;
        entity.last_attack_target = Some(target);
        decoded
    }

    fn apply_npc_attributes(world: &mut WorldState, key: EntityKey, p: &S2cNpcNormalSync) {
        world.set_mount_aura(
            key,
            p.mount_aura_byte_c3,
            p.mount_aura_flag_c4 != 0,
            p.mount_aura_word_c5,
        );
        world.set_entity_attr(key, 0x99, i32::from(p.stats_3d_41[0]));
        world.set_entity_attr(key, 0x9a, i32::from(p.stats_3d_41[1]));
        let attr_2d = i16::from_le_bytes([p.stats_3d_41[2], p.stats_3d_41[3]]);
        world.set_entity_attr(key, 0x2d, i32::from(attr_2d));
        world.set_entity_attr(key, 0x9f, i32::from(p.stats_3d_41[4]));
        let aux_i8 = p.aux_flags_57_5d[2] as i8;
        let raw_u32 = u32::from_le_bytes([
            p.aux_flags_57_5d[3],
            p.aux_flags_57_5d[4],
            p.aux_flags_57_5d[5],
            p.aux_flags_57_5d[6],
        ]);
        let local_dw = world
            .local_player
            .and_then(|k| world.get(k))
            .map(|e| e.dw_id);
        let aux_u32 = if local_dw == Some(raw_u32) {
            0
        } else {
            raw_u32
        };
        world.set_npc_res_aux(key, aux_i8, aux_u32);
    }

    fn link_owned_entities(world: &mut WorldState, key: EntityKey, p: &S2cNpcNormalSync) {
        // Owner-list back-patch for Player kind (only fills unresolved master keys).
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

    /// `0x25` `S2C_NpcPosMinSync`: position/interpolation, life, direction, flags, and camp
    /// for non-local entities.
    pub(super) fn on_npc_pos_min_sync(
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
            // Detached entity gate.
            if entity.subworld_index < 0 {
                return;
            }
        }

        // Bit 30 sets the forced snap gate before movement processing.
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
        let region_gate = entity.region_slot.is_none();
        let flag_gate = entity.entity_flags & 0x10 != 0;
        let attr_gate = entity.attr_c1 & 0x8 != 0;

        let target = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        self.apply_position_flags(world, key, p, is_local);
        let delta = (target.x - current_mps.x)
            .abs()
            .max((target.y - current_mps.y).abs());
        let snap_threshold = if is_local { 400 } else { 200 };
        let snap = delta > snap_threshold || region_gate || flag_gate || attr_gate;

        if snap {
            self.snap_position(world, key, p, current_mps, target, is_local);
        } else if !is_local && delta > 50 && doing == NpcDoing::None {
            // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md §2.3 (SendCommand(2)).
            let use_run = world.get(key).is_some_and(|e| e.run_mode);
            let cmd = if use_run {
                NpcCommand::Run {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                }
            } else {
                NpcCommand::Walk {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                }
            };
            self.send(world, key, cmd);
        }
        // Local <= 400 MPS without snap gates is a no-op (docs/evidence/stationary-camera-shake-reconciliation.md, 0x004e4dfe).

        // Alive-state discrepancy check.
        let is_alive_wire = p.flags1 & (1 << 4) != 0;
        let local_alive = !matches!(doing, NpcDoing::Death | NpcDoing::Corpse);
        if is_alive_wire != local_alive {
            if is_alive_wire {
                self.send(world, key, NpcCommand::Corpse { frames: Some(0) });
            } else {
                self.send(world, key, NpcCommand::Death { frames: Some(0x36) });
            }
        }

        // Camp is applied from flags1.
        if let Some(entity) = world.get_mut(key) {
            entity.camp = (p.flags1 & 0x7) as u8;
        }

        self.apply_player_sleep_signal(world, key, (p.flags1 & 0x08) != 0, false, current_tick);
    }

    fn apply_position_flags(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcPosMinSync,
        is_local: bool,
    ) {
        // Mode nibble ((flags2 >> 1) & 0xf) stored in mode_val.
        // Consumed by `visibility::can_see_concealed` (`0x004ae240`).
        if let Some(entity) = world.get_mut(key) {
            entity.mode_val = ((p.flags2 >> 1) & 0xf) as u8;
        }

        // Life, direction, and flags are applied to non-local entities.
        // Consumed by `visibility::evaluate_entity_visibility`, `relation.rs`, and `nameplate::build_overhead`.
        if !is_local {
            if let Some(entity) = world.get_mut(key) {
                entity.life_percent = p.position.life_percent;
                // `TODO(FEAT-11-05-05)`: attr 1 baseline implicit in percent life model.
                if !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
                    entity.dir = p.position.dir & 0x3F;
                }
                apply_pos_min_flag_trio(
                    entity,
                    (p.flags1 >> 6) & 1 != 0,
                    (p.flags1 >> 5) & 1 != 0,
                    (p.flags1 >> 7) & 1 != 0,
                );
                // Attribute 0xc1 flags: bit 0x2 from flags2 bit 0, bit 0x4000 from mode_val > 0.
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

        // Doing hint and auxiliary value.
        let hint = ((p.flags1 >> 12) & 0xf) as u8;
        let val8 = ((p.flags1 >> 8) & 0xf) as u8;
        if let Some(entity) = world.get_mut(key) {
            entity.doing_hint = hint;
            entity.hint_value = val8;
            if hint == 1 && entity.stall_state != val8 {
                entity.stall_state = val8;
            }
            if hint == 2 {
                entity.entity_flags |= 0x8000;
                entity.aux_33dc = u32::from(val8);
            }
        }
    }

    fn snap_position(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cNpcPosMinSync,
        current_mps: WorldMpsCoord,
        target: WorldMpsCoord,
        is_local: bool,
    ) {
        if let Err(error) = world.set_entity_mps_pos(key, target) {
            tracing::warn!(id = p.id, %error, "0x25 position snap rejected");
        }
        // Authoritative snap: drop predicted Walk/Run/Jump (see docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md).
        if is_local {
            world.halt_local_movement(key);
        }
        // The primed gate is consumed by the snap path.
        if let Some(entity) = world.get_mut(key) {
            entity.entity_flags &= !0x10;
        }
        self.reconcile_events.push(ReconcileEvent::hard_snap(
            p.id,
            (current_mps.x, current_mps.y),
            (target.x, target.y),
        ));
    }

    /// `0x6d` `S2C_NpcMinSync`: state-only sync for life, direction, flags, and camp.
    ///
    /// Consumed by `visibility::evaluate_entity_visibility`, `relation.rs`, and `nameplate::build_overhead`.
    pub(super) fn on_npc_min_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcMinSync,
        current_tick: u64,
    ) {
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
                apply_pos_min_flag_trio(entity, p.flags.flag2 != 0, p.flags.bit29, p.flags.bit30);
            }
            // Camp, stall state (bits 20..27), and snap flag (docs/evidence/trade-stall-screen-contract.md §4.2).
            entity.camp = p.flags.value3;
            entity.stall_state = p.flags.camp_raw;
            if p.flags.bit14 {
                entity.entity_flags |= 0x10;
            }
            entity.min_flags = p.flags;
        }

        // Alive-state correction for non-local entities.
        let is_alive_wire = p.flags.bit15;
        let local_alive = !matches!(
            world.get(key).map(|entity| entity.doing),
            Some(NpcDoing::Death | NpcDoing::Corpse)
        );
        if !is_local && is_alive_wire != local_alive {
            self.stats.unhandled_subcommands += 1;
        }
        self.apply_player_sleep_signal(world, key, p.flags.bit28, true, current_tick);
        self.stats.updated += 1;
    }

    /// Applies U-8 sleep-effect state (`0x25` `flags1` bit 3 at `0x004e4f3a..0x004e4ff0`,
    /// `0x6d` `bit28` at `0x004e4626..0x004e46dc`), stamping `current_tick` on clear (`0x004eed00`).
    fn apply_player_sleep_signal(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        sleep_bit: bool,
        from_min_sync: bool,
        current_tick: u64,
    ) {
        match world.counterpart_for(key) {
            crate::team::CounterpartLookup::Bound(cp) if cp.slot_index == 1 => {
                let _ = world.apply_local_sleep_bit_at(cp.dw_id, sleep_bit, current_tick);
            }
            crate::team::CounterpartLookup::VerifiedAbsent => {}
            crate::team::CounterpartLookup::Bound(_)
            | crate::team::CounterpartLookup::Unavailable => {
                if world.get(key).is_some_and(|e| e.kind == NpcKind::Player) {
                    if from_min_sync {
                        self.stats.unapplied_player_state_bit28 += 1;
                    } else {
                        self.stats.unapplied_player_state_bit3 += 1;
                    }
                }
            }
        }
    }

    /// `0x7e` `S2C_NpcMedSync`: skill-gated kind-14 spawn/update with linked owner, position, life, and dir.
    /// Also refreshes master for Pet/Kind13 entities and spawns (or refreshes while active) the
    /// NPC-linked missile via `KSkill::CreateMissle2` when `word_param` resolves to a missile skill.
    /// See docs/evidence/skill-vfx-systemic-remediation-audit.md (§2 Defect 4, `0x004e59d6..0x004e5b45`).
    pub(super) fn on_npc_med_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcMedSync,
        current_tick: u64,
    ) {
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

        let dir = p.dir & 0x3F;
        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.dir = dir;
            entity.linked = linked;
            // `0x004e5892..0x004e58fb`: `byte_param2` toggles bit `0x400` on NPC attr `0xc1`.
            if p.byte_param2 != 0 {
                entity.attr_c1 |= 0x400;
            } else {
                entity.attr_c1 &= !0x400;
            }
            // Refresh master identity for Pet and Kind13 entities.
            if matches!(entity.kind, NpcKind::Pet | NpcKind::Kind13) {
                entity.master = linked;
            }
        }
        self.stats.updated += 1;

        if let Some(row) = world.skills.combat_row(p.word_param).cloned() {
            if row.missile_id > 0 {
                if let Some(def) = world.missile_table.get_def(row.missile_id).cloned() {
                    let spatial = mps_to_map(mps);
                    if world.subworld.is_region_loaded(spatial.region) {
                        // Legacy `0x004e5a12..0x004e5a18`: skip respawning while the NPC's linked missile is active.
                        // See docs/evidence/skill-vfx-systemic-remediation-audit.md.
                        if p.id != 0
                            && world.missiles.refresh_linked_npc_missile_sync(
                                p.id,
                                spatial,
                                dir,
                                current_tick,
                            )
                        {
                            return;
                        }
                        let launcher_dw_id = if p.related_id != 0 {
                            p.related_id
                        } else {
                            p.id
                        };
                        let overrides =
                            world.resolve_skill_missile_overrides(p.word_param, p.byte_param1);
                        world.missiles.spawn(
                            &def,
                            jx2_combat::MissileSpawnParams {
                                net_id: None,
                                linked_npc_id: (p.id != 0).then_some(p.id),
                                skill_id: p.word_param,
                                skill_level: p.byte_param1,
                                launcher_dw_id,
                                target_dw_id: None,
                                wait_ticks: 0,
                                dir,
                                valid_object: row.valid_object,
                                life_time_override: overrides.life_time_override,
                                height_override: overrides.height_override,
                                speed_override: overrides.speed_override,
                                z_speed_override: overrides.z_speed_override,
                                z_acceleration_override: overrides.z_acceleration_override,
                                collid_range_w_override: overrides.collid_range_w_override,
                                collid_range_h_override: overrides.collid_range_h_override,
                                param1_override: overrides.param1_override,
                                param2_override: overrides.param2_override,
                                move_kind_override: overrides.move_kind_override,
                                valid_object_override: overrides.valid_object_override,
                                vanish_after_collide: overrides.vanish_after_collide,
                                damage_interval: overrides.damage_interval,
                                collide_skill_id: overrides.collide_skill_id,
                                vanish_skill_id: overrides.vanish_skill_id,
                                onfly_skill_id: overrides.onfly_skill_id,
                                onfly_interval: overrides.onfly_interval,
                                chain_depth: 0,
                                spatial,
                                last_sync_tick: if def.missile_type == 1 {
                                    current_tick
                                } else {
                                    0
                                },
                                spawn_tick: current_tick,
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }
    }

    /// `0x40` `S2C_NpcSyncWithoutPos`: creates kind-4 linked entity or updates life/duration.
    pub(super) fn on_npc_sync_without_pos(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcSyncWithoutPos,
    ) {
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
            // `TODO(FEAT-11-05B)`: state_raw unmapped tail.
        }
        self.stats.updated += 1;
    }

    /// `0x29` `S2C_NpcRemoveSync`: removes remote entities only.
    pub(super) fn on_npc_remove_sync(&mut self, world: &mut WorldState, p: &S2cNpcRemoveSync) {
        if world.remove_remote_by_dw_id(p.id).is_some() {
            self.stats.removed += 1;
            self.reconcile_events.push(ReconcileEvent::remove(p.id));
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

    /// Spawns a provisional entity that has no usable `npcs.txt` template.
    fn spawn_provisional(
        &mut self,
        world: &mut WorldState,
        dw_id: u32,
        setting_idx: u32,
        mps: WorldMpsCoord,
        kind: NpcKind,
    ) -> Option<EntityKey> {
        let mut entity = WorldEntity::new_baseline(dw_id);
        entity.template_id = (setting_idx >> 16) as u16;
        entity.level = (setting_idx & 0xFFFF) as u16;
        entity.kind = kind;
        entity.series = FiveElementSeries::Unknown;
        entity.walk_speed = 8;
        entity.run_speed = 12;
        entity.jump_speed = 20;
        entity.spatial = mps_to_map(mps);

        match world.spawn_entity(entity) {
            Ok(key) => Some(key),
            Err(error) => {
                tracing::warn!(dw_id, %error, "provisional entity spawn failed");
                None
            }
        }
    }
}
/// Applies player state flags word (entity flags, sex override, and alternate part-slot bit).
///
/// Visual reconciliation is pull-based in `WorldRenderBridge::reconcile_active_entities`
/// (no push callbacks needed). `hidden_by_state_flag` (`0x1000`, `KNpc+0x3a18`) is an
/// alternate part-slot selector (`0x005f1cc0`, `U-8-3`, `TODO(FEAT-14-EQUIP)`), not a visibility cull bit.
pub(super) fn apply_player_state_flags(entity: &mut WorldEntity, flags: u16) {
    set_flag(&mut entity.entity_flags, 0x4, flags & 0x0002 != 0);
    entity.set_run_mode(flags & 0x0004 != 0);
    if entity.kind == NpcKind::Player {
        entity.set_riding(flags & 0x0008 != 0);
    }
    // Flag 0x2000; reconciled pull-based by WorldRenderBridge::reconcile_active_entities.
    set_flag(&mut entity.entity_flags, 0x2000, flags & 0x0010 != 0);
    set_flag(&mut entity.entity_flags, 0x800, flags & 0x0020 != 0);
    set_flag(&mut entity.entity_flags, 0x4000, flags & 0x0040 != 0);
    set_flag(&mut entity.entity_flags, 0x20, flags & 0x0080 != 0);
    // Flag 0x8; reconciled pull-based by WorldRenderBridge::reconcile_active_entities.
    set_flag(&mut entity.entity_flags, 0x8, flags & 0x0100 != 0);
    set_flag(&mut entity.entity_flags, 0x40, flags & 0x0200 != 0);
    set_flag(&mut entity.entity_flags, 0x200000, flags & 0x0400 != 0);
    set_flag(&mut entity.entity_flags, 0x800000, flags & 0x0800 != 0);
    set_flag(&mut entity.entity_flags, 0x8000, flags & 0x2000 != 0);
    set_flag(&mut entity.entity_flags, 0x20000000, flags & 0x4000 != 0);
    // Bit 0x0001 overrides sex: 1 = male, 2 = female.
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
    if entity.kind == NpcKind::Player {
        // Bit 0x1000 alternate part-slot selector (KNpc+0x3a18, 0x005f1cc0, U-8-3, TODO(FEAT-14-EQUIP)).
        entity.hidden_by_state_flag = flags & 0x1000 != 0;
    }
}

fn apply_player_normal_world_attrs(
    world: &mut WorldState,
    key: EntityKey,
    p: &S2cPlayerNormalSync,
) {
    // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md §2.1.
    world.set_entity_attr(key, 0x38b0, i32::from(p.field_2f as i16));
    world.set_entity_attr(key, 0x38c4, i32::from(p.field_33 as i16));
    world.set_entity_attr(key, 0x38cc, p.stat_f9 as i32);
    world.set_entity_attr(key, 0x38d4, p.stat_101 as i32);
    world.set_entity_attr(key, 0x38d8, p.stat_109 as i32);
    world.set_global_feature_flags(p.feature_flags);
}

/// Copies decoded player sync fields onto an existing local entity.
///
/// Updates sex, figure, camp, names, and life. Preserves title from `0x24`.
/// Mirrors attribute payloads and tail stats into `player_normal_sync_mirror`.
fn apply_player_fields(entity: &mut WorldEntity, p: &S2cPlayerNormalSync) {
    entity.kind = NpcKind::Player;
    entity.level = u16::from(p.level);
    entity.sex = p.sex;
    entity.figure = p.figure;
    entity.camp = p.camp;
    entity.route = p.camp;
    entity.current_camp = current_camp_from_camp(p.camp);
    // Non-empty display name updates entity name; empty preserves existing.
    if !p.name.is_empty() {
        entity.name.clone_from(&p.name);
    }
    // Stall and secondary names are copied; title is preserved from 0x24.
    entity.stall_name.clone_from(&p.stall_name);
    entity.secondary_name.clone_from(&p.secondary_name);
    entity.tong_name.clone_from(&p.tong_name);
    entity.tong_title.clone_from(&p.tong_title);
    entity.life_percent = player_life_percent(p);
    // Apply state flags (overrides sex if bit 0x1 set).
    apply_player_state_flags(entity, p.state_flags);
    // Refresh authoritative +0x210, +0x25c, +0x260, and +0x264; preserve +0x211/+0x212 from 0x24/0x34.
    entity.relation_byte_210 = Some(p.aux_0c as i8);
    entity.tong_name_id = Some(p.tong_name_id);
    entity.tong_figure = p.tong_field;
    entity.tong_flag = p.tong_flag;
    // Attribute payloads and stat tail copied to mirror.
    entity.player_normal_sync_mirror = player_normal_sync_mirror_from(p);
    let initial_stats = initial_stats_from_player_sync(p);
    entity.stat_sync.confirmed_base = initial_stats;
    if entity.stat_sync.effective == [0; 5] {
        entity.stat_sync.effective = initial_stats;
    }
    entity.stat_sync.unspent_stat_points.get_or_insert(0);
    apply_player_vital_sync(&mut entity.vital_sync, p);
}

/// Builds the player normal sync tail mirror from decoded packet fields.
///
/// Net values of sequential writes (stat_101 and stat_109) are stored.
fn player_normal_sync_mirror_from(p: &S2cPlayerNormalSync) -> PlayerNormalSyncMirror {
    PlayerNormalSyncMirror {
        attr_2_payload: p.bag_silver as u32,
        attr_3_payload: p.storage_silver as u32,
        feature_flags: p.feature_flags,
        player_word_ee: p.player_word_ee,
        anti_addiction: p.anti_addiction,
        stat_f9: p.stat_f9,
        stat_d4: p.stat_101,
        stat_d8: p.stat_109,
        experience: (u64::from(p.exp_high) << 32) | u64::from(p.exp_low),
    }
}

/// Computes life percentage (0..=100) from player life and max life.
fn player_life_percent(p: &S2cPlayerNormalSync) -> u8 {
    if p.field_1f == 0 {
        return 100;
    }
    ((u64::from(p.life) * 100) / u64::from(p.field_1f)).min(100) as u8
}

/// Converts the wire paperdoll block into [`EntityEquipment`].
fn equipment_from_raw(raw: &NpcNormalEquipRaw) -> EntityEquipment {
    let s = raw.slots_19_21;
    let ids = PlayerEquipmentIds {
        head: s[0],
        coat_head: s[1],
        body: s[2],
        coat_body: s[3],
        weapon: if s[4] > 0 { s[4] & 0x1ff } else { 0 },
        weapon_hand_mode: raw.equip_byte_27,
        leg: raw.equip_word_28,
        coat_leg: raw.equip_word_2a,
        horse: raw.equip_word_2c.max(0),
        show_coat: true, // U-22-33B-1
    };
    EntityEquipment {
        slots_19_21: raw.slots_19_21,
        packed_23: raw.packed_23,
        param_25: raw.param_25,
        equip_byte_27: raw.equip_byte_27,
        equip_word_28: raw.equip_word_28,
        equip_word_2a: raw.equip_word_2a,
        equip_word_2c: raw.equip_word_2c,
        extra_slots: raw.extra_slots,
        is_riding: ids.horse > 0,
        ids,
    }
}
