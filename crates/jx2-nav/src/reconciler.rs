//! Non-destructive visual position reconciliation (`S2C 0x25` / `0x22` / `0x29`).
//!
//! Tracks per-entity visual offset `(offset_x, offset_y)` in MPS space without mutating
//! authoritative simulation coordinates (`MapCellCoord`). Discrete snap thresholds remain
//! owned solely by `jx2-world::WorldSyncHandler::on_npc_pos_min_sync`
//! (`z_unpacked.exe` `0x004e4c3a..0x004e4e9d`).

use std::collections::HashMap;

/// Default exponential decay half-life in ms (`120.0`), snap epsilon (`0.5` MPS),
/// and per-axis drift clamp (`400.0` MPS, matching `z_unpacked.exe` `0x004e4d9b..0x004e4e9d`).
pub const DEFAULT_RECONCILE_HALF_LIFE_MS: f32 = 120.0;
pub const DEFAULT_RECONCILE_SNAP_EPSILON_MPS: f32 = 0.5;
pub const DEFAULT_RECONCILE_MAX_OFFSET_MPS: f32 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReconcileConfig {
    pub half_life_ms: f32,
    pub snap_epsilon_mps: f32,
    pub max_offset_mps: f32,
}

impl Default for ReconcileConfig {
    fn default() -> Self {
        Self {
            half_life_ms: DEFAULT_RECONCILE_HALF_LIFE_MS,
            snap_epsilon_mps: DEFAULT_RECONCILE_SNAP_EPSILON_MPS,
            max_offset_mps: DEFAULT_RECONCILE_MAX_OFFSET_MPS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcileKind {
    HardSnap,
    SmoothDrift,
    Remove,
    ClearAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconcileEvent {
    pub dw_id: u32,
    pub old_mps: (i32, i32),
    pub new_mps: (i32, i32),
    pub kind: ReconcileKind,
}

impl ReconcileEvent {
    #[must_use]
    pub const fn hard_snap(dw_id: u32, old_mps: (i32, i32), new_mps: (i32, i32)) -> Self {
        Self {
            dw_id,
            old_mps,
            new_mps,
            kind: ReconcileKind::HardSnap,
        }
    }

    /// Creates a `SmoothDrift` event.
    ///
    /// Invariant: may only be emitted when authoritative `WorldEntity.spatial` was already
    /// updated from `old_mps` to `new_mps` in the same operation.
    #[must_use]
    pub const fn smooth_drift(dw_id: u32, old_mps: (i32, i32), new_mps: (i32, i32)) -> Self {
        Self {
            dw_id,
            old_mps,
            new_mps,
            kind: ReconcileKind::SmoothDrift,
        }
    }

    #[must_use]
    pub const fn remove(dw_id: u32) -> Self {
        Self {
            dw_id,
            old_mps: (0, 0),
            new_mps: (0, 0),
            kind: ReconcileKind::Remove,
        }
    }

    #[must_use]
    pub const fn clear_all() -> Self {
        Self {
            dw_id: 0,
            old_mps: (0, 0),
            new_mps: (0, 0),
            kind: ReconcileKind::ClearAll,
        }
    }
}

/// Non-destructive per-entity visual offset smoother in MPS space.
#[derive(Debug, Clone)]
pub struct VisualPositionReconciler {
    config: ReconcileConfig,
    offsets: HashMap<u32, (f32, f32)>,
}

impl Default for VisualPositionReconciler {
    fn default() -> Self {
        Self::new()
    }
}

impl VisualPositionReconciler {
    /// Creates a reconciler with [`ReconcileConfig::default`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(ReconcileConfig::default())
    }

    /// Creates a reconciler with a custom [`ReconcileConfig`].
    #[must_use]
    pub fn with_config(config: ReconcileConfig) -> Self {
        Self {
            config,
            offsets: HashMap::new(),
        }
    }

    /// Returns the active configuration.
    #[must_use]
    pub const fn config(&self) -> ReconcileConfig {
        self.config
    }

    /// Returns the number of entities currently holding a non-zero visual offset.
    #[must_use]
    pub fn active_offset_count(&self) -> usize {
        self.offsets.len()
    }

    /// Returns `true` when no entity currently has a tracked visual offset.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// Returns the current visual offset `(ox, oy)` for `dw_id`, or `(0.0, 0.0)` if absent.
    #[must_use]
    pub fn offset(&self, dw_id: u32) -> (f32, f32) {
        self.offsets.get(&dw_id).copied().unwrap_or((0.0, 0.0))
    }

    /// Computes the smoothed visual MPS position for `dw_id` from `authoritative_mps`.
    #[must_use]
    pub fn visual_mps(&self, dw_id: u32, authoritative_mps: (i32, i32)) -> (f32, f32) {
        let (ox, oy) = self.offset(dw_id);
        (
            authoritative_mps.0 as f32 + ox,
            authoritative_mps.1 as f32 + oy,
        )
    }

    /// Removes any tracked offset for `dw_id`.
    pub fn remove_entity(&mut self, dw_id: u32) {
        self.offsets.remove(&dw_id);
    }

    /// Clears all tracked visual offsets.
    pub fn clear_all(&mut self) {
        self.offsets.clear();
    }

    /// Applies a single [`ReconcileEvent`] to the tracked offset state.
    ///
    /// Invariant for [`ReconcileKind::SmoothDrift`]: `SmoothDrift` may only be emitted when
    /// authoritative `WorldEntity.spatial` was already updated from `old_mps` to `new_mps` in
    /// the same operation.
    pub fn apply_event(&mut self, event: ReconcileEvent) {
        match event.kind {
            ReconcileKind::HardSnap | ReconcileKind::Remove => {
                self.offsets.remove(&event.dw_id);
            }
            ReconcileKind::ClearAll => {
                self.offsets.clear();
            }
            ReconcileKind::SmoothDrift => {
                let dx = (event.old_mps.0 as i64 - event.new_mps.0 as i64) as f32;
                let dy = (event.old_mps.1 as i64 - event.new_mps.1 as i64) as f32;
                let (cur_x, cur_y) = self.offset(event.dw_id);
                let mut ox = cur_x + dx;
                let mut oy = cur_y + dy;

                if self.config.max_offset_mps.is_finite() && self.config.max_offset_mps > 0.0 {
                    let limit = self.config.max_offset_mps;
                    ox = ox.clamp(-limit, limit);
                    oy = oy.clamp(-limit, limit);
                }

                let eps = effective_snap_epsilon(self.config.snap_epsilon_mps);
                ox = snap_axis(ox, eps);
                oy = snap_axis(oy, eps);

                if ox == 0.0 && oy == 0.0 {
                    self.offsets.remove(&event.dw_id);
                } else {
                    self.offsets.insert(event.dw_id, (ox, oy));
                }
            }
        }
    }

    /// Applies a sequence of [`ReconcileEvent`]s in order.
    pub fn apply_events<I: IntoIterator<Item = ReconcileEvent>>(&mut self, events: I) {
        for event in events {
            self.apply_event(event);
        }
    }

    /// Advances exponential decay by `dt_ms` milliseconds and prunes snapped-to-zero entries.
    pub fn advance(&mut self, dt_ms: f32) {
        if !dt_ms.is_finite() || dt_ms <= 0.0 {
            return;
        }
        if !self.config.half_life_ms.is_finite() || self.config.half_life_ms <= 0.0 {
            self.offsets.clear();
            return;
        }

        let factor = 0.5_f32.powf(dt_ms / self.config.half_life_ms);
        let eps = effective_snap_epsilon(self.config.snap_epsilon_mps);

        self.offsets.retain(|_, (ox, oy)| {
            *ox = snap_axis(*ox * factor, eps);
            *oy = snap_axis(*oy * factor, eps);
            *ox != 0.0 || *oy != 0.0
        });
    }
}

#[inline]
fn effective_snap_epsilon(snap_epsilon_mps: f32) -> f32 {
    if snap_epsilon_mps.is_finite() && snap_epsilon_mps > 0.0 {
        snap_epsilon_mps
    } else {
        0.0
    }
}

#[inline]
fn snap_axis(val: f32, eps: f32) -> f32 {
    if val.abs() < eps {
        0.0
    } else {
        val
    }
}
