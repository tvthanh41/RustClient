use super::*;

/// Maximum recursive depth for chained `OnCollision`/`OnVanish` child skills (`0x005993c0`).
const MAX_MISSILE_CHAIN_DEPTH: u8 = 4;

#[inline]
fn entity_occupies_cell(e: &WorldEntity, cell_x: i32, cell_y: i32) -> bool {
    (e.spatial.cell_x, e.spatial.cell_y) == (cell_x, cell_y)
        || (e.kind == NpcKind::Monster
            && (e.spatial.cell_x - cell_x).abs() <= 1
            && (e.spatial.cell_y - cell_y).abs() <= 1)
}

#[inline]
fn missile_valid_object_mask(valid_object: u32) -> Option<u32> {
    if valid_object == 0 {
        return None;
    }
    // See docs/evidence/skill-missile-spawn-collision-and-3e-parity.md §2 (`0x005e8dbe..0x005e8dda`).
    let mut mask = valid_object & 0x000e_203e;
    if (mask & 0x4) != 0 {
        mask |= 0x600;
    }
    Some(mask)
}

/// Zero-allocation missile occupancy adapter over `KSubWorld` and `WorldState::entities`.
pub(super) struct WorldMissileOccupancy<'a> {
    pub(super) subworld: &'a KSubWorld,
    pub(super) entities: &'a SlotMap<EntityKey, WorldEntity>,
    pub(super) by_dw_id: &'a HashMap<u32, EntityKey>,
    pub(super) custom_camps: &'a CustomCampTable,
    pub(super) local_pk_view: LocalPkRelationView,
    pub(super) local_counterpart: Option<PlayerCounterpart>,
    pub(super) remote_counterparts: &'a HashMap<EntityKey, PlayerCounterpart>,
    pub(super) local_team: &'a LocalTeamState,
    pub(super) verified_absent_counterparts: &'a HashSet<EntityKey>,
}

impl WorldMissileOccupancy<'_> {
    fn entity_matches_valid_mask(
        &self,
        launcher: Option<&WorldEntity>,
        candidate: &WorldEntity,
        valid_mask: Option<u32>,
    ) -> bool {
        let Some(mask) = valid_mask else {
            return true;
        };
        if mask == 0 {
            return false;
        }
        let relation_ctx = crate::relation::RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        let counterpart_unavailable = std::cell::Cell::new(false);
        let mut outcome = crate::relation::evaluate_verified_prefix_with_lookup(
            launcher,
            Some(candidate),
            &relation_ctx,
            |key| self.entities.get(key),
            self.custom_camps,
            |resolved_viewer, resolved_target| {
                if let Some(cp) = self
                    .local_counterpart
                    .filter(|cp| cp.entity_key == resolved_viewer.key)
                {
                    crate::relation::ViewerCounterpartView::Bound {
                        slot_index: cp.slot_index,
                        target_membership: self
                            .local_team
                            .query_member(cp.dw_id, resolved_target.dw_id),
                    }
                } else if let Some(cp) = self
                    .remote_counterparts
                    .get(&resolved_viewer.key)
                    .filter(|cp| cp.dw_id == resolved_viewer.dw_id)
                {
                    crate::relation::ViewerCounterpartView::Bound {
                        slot_index: cp.slot_index,
                        target_membership: TeamMembership::Unavailable,
                    }
                } else if self
                    .verified_absent_counterparts
                    .contains(&resolved_viewer.key)
                {
                    crate::relation::ViewerCounterpartView::VerifiedAbsent
                } else {
                    counterpart_unavailable.set(true);
                    crate::relation::ViewerCounterpartView::Unavailable
                }
            },
            self.local_pk_view,
        );
        if matches!(
            outcome,
            crate::relation::RelationOutcome::ConservativeUnknown { .. }
        ) && counterpart_unavailable.get()
        {
            outcome = crate::relation::evaluate_missile_pairwise_relation(
                launcher,
                candidate,
                &relation_ctx,
                |key| self.entities.get(key),
                self.custom_camps,
                self.local_pk_view,
            );
        }
        outcome.raw_value().is_some_and(|raw| (raw & mask) != 0)
    }
}

impl jx2_combat::MissileOccupancyQuery for WorldMissileOccupancy<'_> {
    fn find_hit_cell(&self, missile: &jx2_combat::ActiveMissile) -> Option<MapCellCoord> {
        // See docs/evidence/skill-missile-spawn-collision-and-3e-parity.md §2 (`0x005e8cf0..0x005e9484`).
        let valid_mask = missile_valid_object_mask(missile.valid_object);
        if valid_mask == Some(0) {
            return None;
        }
        let launcher = self
            .by_dw_id
            .get(&missile.launcher_dw_id)
            .copied()
            .and_then(|key| self.entities.get(key));

        let w = i32::from(missile.collid_range_w);
        let h = i32::from(missile.collid_range_h);
        let x_start = -w / 2;
        let x_end = (w + (w & 1)) / 2;
        let y_start = -h / 2;
        let y_end = (h + (h & 1)) / 2;

        let cos = f64::from(jx2_nav::dir64_cos_q10(missile.dir)) / 1024.0;
        let sin = f64::from(jx2_nav::dir64_sin_q10(missile.dir)) / 1024.0;

        for dx in x_start..x_end {
            for dy in y_start..y_end {
                let (off_x, off_y) = if missile.move_kind != 0 {
                    let fx = f64::from(dx) * cos + f64::from(dy) * sin;
                    let fy = f64::from(dy) * cos - f64::from(dx) * sin;
                    (fx as i32, fy as i32)
                } else {
                    (dx, dy)
                };

                let raw_x = missile.spatial.cell_x + off_x;
                let raw_y = missile.spatial.cell_y + off_y;
                let reg_dx = raw_x.div_euclid(REGION_CELL_WIDTH);
                let norm_x = raw_x.rem_euclid(REGION_CELL_WIDTH);
                let reg_dy = raw_y.div_euclid(REGION_CELL_HEIGHT);
                let norm_y = raw_y.rem_euclid(REGION_CELL_HEIGHT);
                let target_region = RegionCoord::new(
                    missile.spatial.region.rx + reg_dx,
                    missile.spatial.region.ry + reg_dy,
                );

                if self
                    .subworld
                    .cell_collision(target_region, norm_x, norm_y, true)
                    == 0
                {
                    continue;
                }
                let Some(reg) = self.subworld.get_region(target_region) else {
                    continue;
                };
                for &key in &reg.entities {
                    let Some(e) = self.entities.get(key) else {
                        continue;
                    };
                    if e.dw_id == missile.launcher_dw_id || !entity_occupies_cell(e, norm_x, norm_y)
                    {
                        continue;
                    }
                    if self.entity_matches_valid_mask(launcher, e, valid_mask) {
                        return Some(e.spatial);
                    }
                }
            }
        }
        None
    }
}

struct SkillMissileSpawnRequest {
    skill_id: u16,
    skill_level: u8,
    launcher_dw_id: u32,
    target_dw_id: Option<u32>,
    spawn_spatial: MapCellCoord,
    dir: u8,
    chain_depth: u8,
}

struct MissileFormSpec {
    missiles_form: i32,
    missile_num: i32,
    param1: i32,
    param2: i32,
    spawn_spatial: MapCellCoord,
    dir: u8,
    seed_tick: u64,
    skill_id: u16,
}

/// Deterministic splitmix64 mix for legacy random-cone (`MisslesForm == 2`, `param1 < 0`)
/// and sparse-grid (`MisslesForm == 4`, `count < cols * rows`) missile patterns.
fn deterministic_mix(seed_tick: u64, skill_id: u16, idx: i32) -> u64 {
    let mut z = seed_tick.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (u64::from(skill_id) << 32)
        ^ (idx as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Computes per-missile stagger delays from `MissleGenerateOrder` and `MissleGenerateData`
/// (`z_unpacked.exe 0x0059bf10`, jump table `0x0059c180`).
fn compute_generate_wait_offsets(
    gen_order: i32,
    gen_data: i32,
    order_indices: &[i32],
    seed_tick: u64,
    skill_id: u16,
) -> Vec<i32> {
    if gen_data <= 0 {
        return vec![0; order_indices.len()];
    }
    let total = order_indices.len() as i32;
    match gen_order {
        1 => vec![gen_data; order_indices.len()],
        2 => order_indices
            .iter()
            .map(|&idx| idx.saturating_mul(gen_data))
            .collect(),
        // `0x0059bffc`: `idx * gen_data ± rand(gen_data / 2)`.
        3 => {
            let half = gen_data / 2;
            order_indices
                .iter()
                .map(|&idx| {
                    let base = idx.saturating_mul(gen_data);
                    if half <= 0 {
                        return base;
                    }
                    let h = deterministic_mix(seed_tick, skill_id, idx);
                    let jitter = (h % (half as u64)) as i32;
                    let signed = if (h >> 8) & 1 != 0 { -jitter } else { jitter };
                    base.saturating_add(signed).max(0)
                })
                .collect()
        }
        // `0x0059c090`: uniform random slot in `0..gen_data`.
        4 => order_indices
            .iter()
            .map(|&idx| (deterministic_mix(seed_tick, skill_id, idx) % (gen_data as u64)) as i32)
            .collect(),
        5 => order_indices
            .iter()
            .map(|&idx| (total / 2 - idx).abs().saturating_mul(gen_data))
            .collect(),
        // `0x0059c0e1`: unique random slot in `0..gen_data` without replacement.
        6 => {
            let mut swaps: std::collections::HashMap<i32, i32> = std::collections::HashMap::new();
            order_indices
                .iter()
                .enumerate()
                .map(|(step_usize, &idx)| {
                    let step = step_usize as i32;
                    let h = deterministic_mix(seed_tick, skill_id, idx);
                    if step < gen_data {
                        let rem = (gen_data - step) as u64;
                        let pick = step + (h % rem) as i32;
                        let val_pick = swaps.get(&pick).copied().unwrap_or(pick);
                        let val_step = swaps.get(&step).copied().unwrap_or(step);
                        swaps.insert(pick, val_step);
                        val_pick
                    } else {
                        (h % (gen_data as u64)) as i32
                    }
                })
                .collect()
        }
        _ => vec![0; order_indices.len()],
    }
}

/// Computes `(spatial, dir, order_idx)` placements for all 5 legacy `MisslesForm` (`0..=4`)
/// multi-missile generators (`z_unpacked.exe 0x005999f0..0x0059a26c`).
fn build_missile_form_placements(spec: &MissileFormSpec) -> Vec<(MapCellCoord, u8, i32)> {
    let origin = map_to_mps(&spec.spawn_spatial);
    let base_dir = spec.dir & 63;
    let count = spec.missile_num.max(1);
    let mut out = Vec::with_capacity(count as usize);

    match spec.missiles_form {
        // 0: Wall / perpendicular line (`0x005999f0`).
        0 => place_wall(spec, origin, base_dir, count, &mut out),
        // 1: Line-forward (`0x00599b50`).
        1 => place_line(spec, origin, base_dir, count, &mut out),
        // 2: Spread / fan / random-cone (`0x00599c60`).
        2 => place_spread(spec, origin, base_dir, count, &mut out),
        // 3: Circle / ring (`0x00599f30`).
        3 => place_circle(spec, origin, base_dir, count, &mut out),
        // 4: Grid / rect (`0x0059a060`).
        4 => place_grid(spec, origin, base_dir, count, &mut out),
        _ => {
            out.push((spec.spawn_spatial, base_dir, 0));
        }
    }

    out
}

fn place_wall(
    spec: &MissileFormSpec,
    origin: WorldMpsCoord,
    base_dir: u8,
    count: i32,
    out: &mut Vec<(MapCellCoord, u8, i32)>,
) {
    let step = spec.param1;
    let line_dir = if spec.param2 == 0 {
        (base_dir + 16) & 63
    } else {
        base_dir
    };
    let mut offset = -step.saturating_mul(count / 2);
    for i in 0..count {
        let x = origin
            .x
            .saturating_add((jx2_nav::dir64_cos_q10(line_dir) * offset) >> 10);
        let y = origin
            .y
            .saturating_add((jx2_nav::dir64_sin_q10(line_dir) * offset) >> 10);
        if x >= 0 && y >= 0 {
            out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
        }
        offset = offset.saturating_add(step);
    }
}

fn place_line(
    spec: &MissileFormSpec,
    origin: WorldMpsCoord,
    base_dir: u8,
    count: i32,
    out: &mut Vec<(MapCellCoord, u8, i32)>,
) {
    let step = spec.param1;
    for i in 0..count {
        let dist = step.saturating_mul(i);
        let x = origin
            .x
            .saturating_add((dist * jx2_nav::dir64_cos_q10(base_dir)) >> 10);
        let y = origin
            .y
            .saturating_add((dist * jx2_nav::dir64_sin_q10(base_dir)) >> 10);
        if x >= 0 && y >= 0 {
            out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
        }
    }
}

fn place_spread(
    spec: &MissileFormSpec,
    origin: WorldMpsCoord,
    base_dir: u8,
    count: i32,
    out: &mut Vec<(MapCellCoord, u8, i32)>,
) {
    if count == 1 {
        let x = origin
            .x
            .saturating_add((jx2_nav::dir64_cos_q10(base_dir) * spec.param2) >> 10);
        let y = origin
            .y
            .saturating_add((jx2_nav::dir64_sin_q10(base_dir) * spec.param2) >> 10);
        if x >= 0 && y >= 0 {
            out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, 0));
        }
    } else if spec.param1 >= 0 {
        let angle_step = spec.param1;
        let mut rel_dir = -(angle_step.saturating_mul(count)) / 2
            + if count % 2 == 0 { angle_step / 2 } else { 0 };
        for i in 0..count {
            let m_dir = (i32::from(base_dir) + rel_dir).rem_euclid(64) as u8;
            let x = origin
                .x
                .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
            let y = origin
                .y
                .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
            if x >= 0 && y >= 0 {
                out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
            }
            rel_dir = rel_dir.saturating_add(angle_step);
        }
    } else {
        let cone_span = spec.param1.saturating_neg();
        let half_span = (cone_span / 2 + (cone_span % 2)).max(1);
        for i in 0..count {
            let h = deterministic_mix(spec.seed_tick, spec.skill_id, i);
            let mag = (h % (half_span as u64)) as i32;
            let delta = if (h >> 8) & 1 != 0 { -mag } else { mag };
            let m_dir = (i32::from(base_dir) + delta).rem_euclid(64) as u8;
            let x = origin
                .x
                .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
            let y = origin
                .y
                .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
            if x >= 0 && y >= 0 {
                out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
            }
        }
    }
}

fn place_circle(
    spec: &MissileFormSpec,
    origin: WorldMpsCoord,
    base_dir: u8,
    count: i32,
    out: &mut Vec<(MapCellCoord, u8, i32)>,
) {
    let angle_step = (64 / count).max(1);
    for i in 0..count {
        let m_dir = (i32::from(base_dir) + i.saturating_mul(angle_step)).rem_euclid(64) as u8;
        let x = origin
            .x
            .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
        let y = origin
            .y
            .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
        if x >= 0 && y >= 0 {
            out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
        }
    }
}

fn place_grid(
    spec: &MissileFormSpec,
    origin: WorldMpsCoord,
    base_dir: u8,
    count: i32,
    out: &mut Vec<(MapCellCoord, u8, i32)>,
) {
    let (cols, rows) = if spec.param1 > 0 && spec.param2 > 0 {
        (spec.param1, spec.param2)
    } else {
        let c = (f64::from(count).sqrt().ceil() as i32).max(1);
        let r = ((count + c - 1) / c).max(1);
        (c, r)
    };
    let start_x = if cols == 1 {
        origin.x
    } else {
        origin.x.saturating_sub((cols << 5) / 2)
    };
    let start_y = if rows == 1 {
        origin.y
    } else {
        origin.y.saturating_sub((rows << 5) / 2)
    };
    if count >= cols.saturating_mul(rows) {
        for cx in 0..cols {
            for cy in 0..rows {
                let x = start_x.saturating_add(cx << 5);
                let y = start_y.saturating_add(cy << 5);
                if x >= 0 && y >= 0 {
                    out.push((
                        mps_to_map(WorldMpsCoord::new_2d(x, y)),
                        base_dir,
                        cx * rows + cy,
                    ));
                }
            }
        }
    } else {
        if origin.x >= 0 && origin.y >= 0 {
            out.push((spec.spawn_spatial, base_dir, 0));
        }
        for i in 1..count {
            let h = deterministic_mix(spec.seed_tick, spec.skill_id, i);
            let cx = (h % (cols as u64)) as i32;
            let cy = ((h >> 16) % (rows as u64)) as i32;
            let x = start_x.saturating_add(cx << 5);
            let y = start_y.saturating_add(cy << 5);
            if x >= 0 && y >= 0 {
                out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
            }
        }
    }
}

impl WorldState {
    pub(crate) fn queue_cast_start_missile_spawn(&mut self, key: EntityKey) {
        let Some(entity) = self.entities.get(key) else {
            return;
        };
        let Some(cast) = entity.active_cast else {
            return;
        };
        if self.spawned_burst_missiles.get(&key) == Some(&(cast.skill_id, cast.cast_seq)) {
            return;
        }
        let dw_id = entity.dw_id;
        let entities = &self.entities;
        self.spawned_burst_missiles
            .retain(|k, _| entities.contains_key(*k));
        self.spawned_burst_missiles
            .insert(key, (cast.skill_id, cast.cast_seq));
        if self
            .skills
            .combat_row(cast.skill_id)
            .is_some_and(|row| row.missile_id != 0)
        {
            self.pending_missile_spawns.push(CastReleaseEvent {
                caster_dw_id: dw_id,
                skill_id: cast.skill_id,
                skill_level: cast.skill_level,
                target: cast.target,
                tick: self.current_tick,
            });
        }
    }

    pub(super) fn find_hit_entity_dw_id_for_missile(
        &self,
        missile: &jx2_combat::ActiveMissile,
    ) -> Option<u32> {
        self.find_hit_entity_dw_id_at_cell(missile.spatial, missile.launcher_dw_id)
    }

    pub(super) fn find_hit_entity_dw_id_at_cell(
        &self,
        spatial: MapCellCoord,
        launcher_dw_id: u32,
    ) -> Option<u32> {
        let reg = self.subworld.get_region(spatial.region)?;
        reg.entities.iter().find_map(|&key| {
            let e = self.entities.get(key)?;
            (e.dw_id != launcher_dw_id && entity_occupies_cell(e, spatial.cell_x, spatial.cell_y))
                .then_some(e.dw_id)
        })
    }

    pub(super) fn spawn_pending_missiles(&mut self) {
        let pending = std::mem::take(&mut self.pending_missile_spawns);
        for ev in pending {
            let Some(row) = self.skills.combat_row(ev.skill_id) else {
                continue;
            };
            if row.missile_id == 0 {
                let caster_mps = self
                    .by_dw_id
                    .get(&ev.caster_dw_id)
                    .and_then(|&k| self.entities.get(k))
                    .map(WorldEntity::mps_pos);
                let (anchor_dw_id, fallback_mps) = match ev.target {
                    jx2_protocol::WireAttackTarget::EntityId(target_id) => {
                        let mps = self
                            .by_dw_id
                            .get(&target_id)
                            .and_then(|&k| self.entities.get(k))
                            .map(WorldEntity::mps_pos)
                            .or(caster_mps)
                            .map_or((0, 0), |m| (m.x, m.y));
                        (Some(target_id), mps)
                    }
                    jx2_protocol::WireAttackTarget::GroundMps { x, y } => (None, (x, y)),
                    jx2_protocol::WireAttackTarget::CursorToken(_) => (
                        Some(ev.caster_dw_id),
                        caster_mps.map_or((0, 0), |m| (m.x, m.y)),
                    ),
                };
                self.spawn_target_sfx(ev.skill_id, anchor_dw_id, fallback_mps, self.current_tick);
                continue;
            }
            let Some(caster_key) = self.by_dw_id.get(&ev.caster_dw_id).copied() else {
                continue;
            };
            let Some(caster) = self.entities.get(caster_key) else {
                continue;
            };
            let caster_mps = caster.mps_pos();
            let caster_spatial = caster.spatial;
            let (target_dw_id, target_spatial, dir) = match ev.target {
                jx2_protocol::WireAttackTarget::EntityId(target_id) => {
                    let target_entity = self
                        .by_dw_id
                        .get(&target_id)
                        .copied()
                        .and_then(|k| self.entities.get(k));
                    let dir = target_entity
                        .map(WorldEntity::mps_pos)
                        .filter(|t_mps| t_mps.x != caster_mps.x || t_mps.y != caster_mps.y)
                        .map_or(caster.dir, |t_mps| {
                            crate::movement::dir64_from_delta(
                                t_mps.x - caster_mps.x,
                                t_mps.y - caster_mps.y,
                            )
                        });
                    (Some(target_id), target_entity.map(|t| t.spatial), dir)
                }
                jx2_protocol::WireAttackTarget::GroundMps { x, y } => {
                    let dx = x - caster_mps.x;
                    let dy = y - caster_mps.y;
                    let dir = if dx != 0 || dy != 0 {
                        crate::movement::dir64_from_delta(dx, dy)
                    } else {
                        caster.dir
                    };
                    let spatial = mps_to_map(WorldMpsCoord::new_2d(x, y));
                    (None, Some(spatial), dir)
                }
                jx2_protocol::WireAttackTarget::CursorToken(_) => (None, None, caster.dir),
            };
            // `MissleReferenceFrame == 1` spawns at target origin (`0x005998c9`).
            let spawn_spatial = if row.missle_reference_frame == 1 {
                target_spatial.unwrap_or(caster_spatial)
            } else {
                caster_spatial
            };
            self.spawn_skill_missiles(SkillMissileSpawnRequest {
                skill_id: ev.skill_id,
                skill_level: ev.skill_level,
                launcher_dw_id: ev.caster_dw_id,
                target_dw_id,
                spawn_spatial,
                dir,
                chain_depth: 0,
            });
        }
    }

    pub(crate) fn resolve_skill_missile_overrides(
        &mut self,
        skill_id: u16,
        skill_level: u8,
    ) -> jx2_combat::SkillMissileOverrides {
        let level_data = self.resolve_cached_skill_level(skill_id, skill_level);
        jx2_combat::SkillMissileOverrides::from_level_data(level_data.as_ref())
    }

    pub(crate) fn resolve_cached_skill_level(
        &mut self,
        skill_id: u16,
        skill_level: u8,
    ) -> Option<jx2_combat::SkillLevelData> {
        if let Some(cached) = self.skill_level_cache.get(&(skill_id, skill_level)) {
            return cached.clone();
        }
        let resolved = if let Some(vfs) = self.vfs.as_ref() {
            self.skills.resolve_level(vfs, skill_id, skill_level).ok()
        } else if let (Some(def), Some(row)) =
            (self.skills.get(skill_id), self.skills.combat_row(skill_id))
        {
            jx2_combat::resolve_level_from_script(skill_id, skill_level, def, row, None).ok()
        } else {
            None
        };
        self.skill_level_cache
            .insert((skill_id, skill_level), resolved.clone());
        resolved
    }

    /// Consumes chained `OnCollision`/`OnVanish`/`OnFly`/`Type == 4` child-skill requests emitted
    /// by `MissileEngine` (`0x005993c0`, `0x005e8a20..0x005e8b42`), bounded by [`MAX_MISSILE_CHAIN_DEPTH`].
    pub(crate) fn consume_chained_skill_events(&mut self) {
        let events = self.missiles.drain_chained_skill_events();
        for ev in events {
            if ev.chain_depth > MAX_MISSILE_CHAIN_DEPTH {
                continue;
            }
            self.spawn_skill_missiles(SkillMissileSpawnRequest {
                skill_id: ev.skill_id,
                skill_level: ev.skill_level,
                launcher_dw_id: ev.launcher_dw_id,
                target_dw_id: None,
                spawn_spatial: ev.spatial,
                dir: ev.dir,
                chain_depth: ev.chain_depth,
            });
        }
    }

    fn spawn_skill_missiles(&mut self, req: SkillMissileSpawnRequest) {
        let Some(row) = self.skills.combat_row(req.skill_id).cloned() else {
            return;
        };
        if row.missile_id == 0 {
            let mps = map_to_mps(&req.spawn_spatial);
            self.spawn_target_sfx(req.skill_id, None, (mps.x, mps.y), self.current_tick);
            return;
        }
        let Some(def) = self.missile_table.get_def(row.missile_id).cloned() else {
            return;
        };
        let level_data = self.resolve_cached_skill_level(req.skill_id, req.skill_level);
        let overrides = jx2_combat::SkillMissileOverrides::from_level_data(level_data.as_ref());
        let attr = |key: &str| level_data.as_ref().and_then(|d| d.attr_value(key));

        let launcher_entity = self
            .by_dw_id
            .get(&req.launcher_dw_id)
            .copied()
            .and_then(|k| self.entities.get(k));
        let initial_launcher_mps = launcher_entity.map(WorldEntity::mps_pos).map_or_else(
            || {
                let mps = map_to_mps(&req.spawn_spatial);
                (mps.x, mps.y)
            },
            |m| (m.x, m.y),
        );
        let launcher_mounted = launcher_entity
            .is_some_and(|e| (e.entity_flags & WorldEntity::ENTITY_FLAG_RIDE_HORSE) != 0);
        let launcher_burst_rate = launcher_entity.map_or(100, |e| {
            if e.kind == NpcKind::Kind14 || e.burst_speed_rate <= 0 {
                100
            } else {
                e.burst_speed_rate
            }
        });

        let missile_num = attr("skill_missle_num").unwrap_or(row.missile_num).max(1);
        let base_wait = attr("skill_missle_waittime").unwrap_or(row.missile_wait_time);
        let gen_data = attr("missle_generate_data").unwrap_or(row.missle_generate_data);
        let param1 = attr("skill_param1").unwrap_or(0);
        let param2 = attr("skill_param2").unwrap_or(0);

        let placements = build_missile_form_placements(&MissileFormSpec {
            missiles_form: row.missiles_form,
            missile_num,
            param1,
            param2,
            spawn_spatial: req.spawn_spatial,
            dir: req.dir,
            seed_tick: self.current_tick,
            skill_id: req.skill_id,
        });
        let order_indices: Vec<i32> = placements.iter().map(|&(_, _, idx)| idx).collect();
        let wait_offsets = compute_generate_wait_offsets(
            row.missle_generate_order,
            gen_data,
            &order_indices,
            self.current_tick,
            req.skill_id,
        );
        for ((spatial, m_dir, _), extra_wait) in placements.into_iter().zip(wait_offsets) {
            self.missiles.spawn(
                &def,
                jx2_combat::MissileSpawnParams {
                    net_id: None,
                    linked_npc_id: None,
                    skill_id: req.skill_id,
                    skill_level: req.skill_level,
                    launcher_dw_id: req.launcher_dw_id,
                    target_dw_id: req.target_dw_id,
                    wait_ticks: jx2_combat::scale_missile_wait_time(
                        base_wait.saturating_add(extra_wait),
                        launcher_burst_rate,
                    ),
                    dir: m_dir,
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
                    missle_reference_frame: row.missle_reference_frame,
                    // Unparsed `KSkill::GetAttr(9)` column; tracked as `U-22-72-2` in docs/evidence/skill-vfx-systemic-remediation-audit.md.
                    follow_launcher: false,
                    initial_launcher_mps,
                    launcher_mounted,
                    chain_depth: req.chain_depth,
                    spatial,
                    last_sync_tick: if def.missile_type == 1 {
                        self.current_tick
                    } else {
                        0
                    },
                    spawn_tick: self.current_tick,
                },
            );
        }
    }
}
