use super::*;

/// Maps `KObj::m_nObstacle` (`0x005ae603` `> 0`, `0x005e1729` `< 6`) to an `ObstacleKind`.
/// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
fn kobj_obstacle_kind(obstacle: i32) -> Option<jx2_render::map_data::ObstacleKind> {
    (1..=5)
        .contains(&obstacle)
        .then(|| jx2_render::map_data::ObstacleKind::from_raw(obstacle))
}

impl WorldState {
    /// Installs or clears the terrain obstacle grid used for `Walk`/`Run` movement avoidance.
    /// Re-applies active blocking ground objects so dynamic obstacles survive grid replacement.
    pub fn set_obstacle_grid(&mut self, grid: Option<jx2_nav::ObstacleGrid>) {
        self.obstacle_grid = grid;
        if let Some(grid) = self.obstacle_grid.as_mut() {
            for obj in self.ground_objects.iter() {
                if let Some(kind) =
                    kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle)
                {
                    let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
                }
            }
        }
    }

    /// Applies `S2C 0x2c` and mirrors `KRegion::AddObj` (`0x005ae741`) dynamic obstacle into `ObstacleGrid`.
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    pub fn sync_ground_object_add(&mut self, pkt: &jx2_protocol::S2cObjSyncPayload) {
        self.ground_objects.apply_add(pkt);
        if let Some(obj) = self.ground_objects.get(pkt.obj_id) {
            if let (Some(kind), Some(grid)) = (
                kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle),
                self.obstacle_grid.as_mut(),
            ) {
                let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
            }
        }
    }

    /// Applies `S2C 0x2e` refresh and reconciles dynamic obstacle cell if position or obstacle kind changed.
    pub fn sync_ground_object_refresh(&mut self, pkt: &jx2_protocol::S2cObjSyncPayload) {
        let prev = self.ground_objects.get(pkt.obj_id).map(|o| {
            (
                o.mps_x,
                o.mps_y,
                self.ground_objects.visual_metrics_for(o).obstacle,
            )
        });
        self.ground_objects.apply_refresh(pkt);
        if let Some((old_x, old_y, _)) = prev.filter(|(_, _, o)| kobj_obstacle_kind(*o).is_some()) {
            self.reconcile_dynamic_obstacle_at(old_x, old_y);
        }
        if let Some(obj) = self.ground_objects.get(pkt.obj_id) {
            if let (Some(kind), Some(grid)) = (
                kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle),
                self.obstacle_grid.as_mut(),
            ) {
                let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
            }
        }
    }

    /// Applies `S2C 0x2f` remove and mirrors `KRegion::RemoveObj` (`0x005ae9be`) dynamic obstacle clear.
    pub fn sync_ground_object_remove(&mut self, obj_id: u32) {
        let removed = self.ground_objects.get(obj_id).map(|o| {
            (
                o.mps_x,
                o.mps_y,
                self.ground_objects.visual_metrics_for(o).obstacle,
            )
        });
        if self.ground_objects.remove(obj_id) {
            if let Some((mps_x, mps_y, _)) =
                removed.filter(|(_, _, o)| kobj_obstacle_kind(*o).is_some())
            {
                self.reconcile_dynamic_obstacle_at(mps_x, mps_y);
            }
        }
    }

    fn reconcile_dynamic_obstacle_at(&mut self, mps_x: i32, mps_y: i32) {
        let target =
            jx2_render::coords::mps_to_map(jx2_render::coords::WorldMpsCoord::new_2d(mps_x, mps_y));
        let remaining_kind = self
            .ground_objects
            .iter()
            .filter_map(|obj| {
                let cell = jx2_render::coords::mps_to_map(
                    jx2_render::coords::WorldMpsCoord::new_2d(obj.mps_x, obj.mps_y),
                );
                ((cell.region, cell.cell_x, cell.cell_y)
                    == (target.region, target.cell_x, target.cell_y))
                    .then(|| {
                        kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle)
                            .map(|k| (obj.obj_id, k))
                    })
                    .flatten()
            })
            .min_by_key(|(obj_id, _)| *obj_id)
            .map(|(_, kind)| kind);
        if let Some(grid) = self.obstacle_grid.as_mut() {
            match remaining_kind {
                Some(kind) => {
                    let _ = grid.set_dynamic_obstacle(mps_x, mps_y, kind);
                }
                None => {
                    let _ = grid.clear_dynamic_obstacle(mps_x, mps_y);
                }
            }
        }
    }
}
