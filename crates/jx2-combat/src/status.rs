use jx2_protocol::{CombatStatusPayload, S2cCombatStatus};

/// Maximum local status ID accepted by `0x4d` / `0x81` / `0x82` (`0x004ae5a0`).
pub const MAX_LOCAL_STATUS_ID: usize = 163;

/// Maximum number of active statuses returned by `active_snapshot` (`0x00421e80`).
pub const MAX_LISTED_STATUS_ENTRIES: usize = 20;

/// Inclusive local status ID range eligible for whole-second death preservation (`0x004a2d51..0x004a2e72`).
pub const DEATH_PRESERVED_STATUS_ID_RANGE: (u16, u16) = (0x96, 0xa3);

const TICKS_PER_SECOND: i64 = 18;

/// Snapshot entry produced by [`LocalStatusTable::active_snapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveStatusEntry {
    pub status_id: u16,
    /// Whole seconds `(deadline - now) / 18` clamped `>= 0` for positive deadlines, or `-1` for nonpositive deadlines.
    pub remaining_seconds: i32,
    pub payload: CombatStatusPayload,
}

impl ActiveStatusEntry {
    /// Returns `word_7` carried by `0x81` (`Param`) or `0x82` (`Tail`), or `None` for `0x4d` (`None`).
    // TODO(FEAT-13-23): consume word_9, tail_bytes, and LocalStatusTable::payload in status tints / KUiRoleStatus tooltips (R-02).
    #[must_use]
    pub const fn word_7(&self) -> Option<u16> {
        match self.payload {
            CombatStatusPayload::None => None,
            CombatStatusPayload::Param { word_7, .. }
            | CombatStatusPayload::Tail { word_7, .. } => Some(word_7),
        }
    }

    /// Returns `word_9` carried by `0x81` (`Param`), if present.
    #[must_use]
    pub const fn word_9(&self) -> Option<u16> {
        match self.payload {
            CombatStatusPayload::Param { word_9, .. } => Some(word_9),
            CombatStatusPayload::None | CombatStatusPayload::Tail { .. } => None,
        }
    }

    /// Returns the 32-byte tail carried by `0x82` (`Tail`), if present.
    #[must_use]
    pub const fn tail_bytes(&self) -> Option<&[u8; 32]> {
        match &self.payload {
            CombatStatusPayload::Tail { bytes, .. } => Some(bytes),
            CombatStatusPayload::None | CombatStatusPayload::Param { .. } => None,
        }
    }
}

/// Applies local status sync and the verified death preservation rule. Legacy anchor: 0x00421e80.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalStatusTable {
    active: [bool; MAX_LOCAL_STATUS_ID + 1],
    deadlines: [i64; MAX_LOCAL_STATUS_ID + 1], // <= 0 yields -1 (indefinite/nonpositive) in active_snapshot
    payloads: [CombatStatusPayload; MAX_LOCAL_STATUS_ID + 1],
}

impl Default for LocalStatusTable {
    fn default() -> Self {
        Self {
            active: [false; MAX_LOCAL_STATUS_ID + 1],
            deadlines: [0; MAX_LOCAL_STATUS_ID + 1],
            payloads: [CombatStatusPayload::None; MAX_LOCAL_STATUS_ID + 1],
        }
    }
}

impl LocalStatusTable {
    /// Applies a `0x4d` / `0x81` / `0x82` local status update (`0x004ae5a0`).
    pub fn apply_update(&mut self, msg: &S2cCombatStatus, now_tick: u64) {
        let idx = usize::from(msg.status_id);
        if idx > MAX_LOCAL_STATUS_ID {
            return;
        }
        if msg.active {
            self.active[idx] = true;
            self.deadlines[idx] = if msg.duration_ticks >= 0 {
                (now_tick as i64).saturating_add(i64::from(msg.duration_ticks))
            } else {
                -1
            };
            self.payloads[idx] = msg.payload;
        } else {
            self.active[idx] = false;
            self.deadlines[idx] = 0;
            self.payloads[idx] = CombatStatusPayload::None;
        }
    }

    /// Scans ascending IDs `0..=163`, stops at 20 active entries, and never clears `active` (`0x00421e80`).
    #[must_use]
    pub fn active_snapshot(&self, now_tick: u64) -> Vec<ActiveStatusEntry> {
        let mut entries = Vec::with_capacity(MAX_LISTED_STATUS_ENTRIES);
        let now = now_tick as i64;
        for id in 0..=MAX_LOCAL_STATUS_ID {
            if !self.active[id] {
                continue;
            }
            let deadline = self.deadlines[id];
            let remaining_seconds = if deadline <= 0 {
                -1
            } else {
                let whole_secs = deadline.saturating_sub(now) / TICKS_PER_SECOND;
                i32::try_from(whole_secs.max(0)).unwrap_or(i32::MAX)
            };
            entries.push(ActiveStatusEntry {
                status_id: id as u16,
                remaining_seconds,
                payload: self.payloads[id],
            });
            if entries.len() == MAX_LISTED_STATUS_ENTRIES {
                break;
            }
        }
        entries
    }

    /// Snapshots up to 20 active entries, clears all 164 slots, and reinserts only
    /// `0x96..=0xa3` entries with `remaining_seconds > 0` at `now_tick + remaining_seconds * 18`.
    pub fn apply_death_preservation(&mut self, now_tick: u64) {
        let snapshot = self.active_snapshot(now_tick);
        self.clear();
        let (min_id, max_id) = DEATH_PRESERVED_STATUS_ID_RANGE;
        let now = now_tick as i64;
        for entry in snapshot {
            if (min_id..=max_id).contains(&entry.status_id) && entry.remaining_seconds > 0 {
                let idx = usize::from(entry.status_id);
                self.active[idx] = true;
                self.deadlines[idx] =
                    now.saturating_add(i64::from(entry.remaining_seconds) * TICKS_PER_SECOND);
                self.payloads[idx] = entry.payload;
            }
        }
    }

    /// Clears all 164 local status slots (`0x0040a510`).
    pub fn clear(&mut self) {
        self.active.fill(false);
        self.deadlines.fill(0);
        self.payloads.fill(CombatStatusPayload::None);
    }

    /// Returns `true` if `status_id` is currently active in the table.
    #[must_use]
    pub fn is_active(&self, status_id: u16) -> bool {
        let idx = usize::from(status_id);
        idx <= MAX_LOCAL_STATUS_ID && self.active[idx]
    }

    /// Returns the stored deadline (`-1` for indefinite) when `status_id` is active.
    #[must_use]
    pub fn deadline(&self, status_id: u16) -> Option<i64> {
        let idx = usize::from(status_id);
        if idx <= MAX_LOCAL_STATUS_ID && self.active[idx] {
            Some(self.deadlines[idx])
        } else {
            None
        }
    }

    /// Returns the stored `CombatStatusPayload` (`0x81` `word_7`/`word_9` or `0x82` `word_7`/`tail`)
    /// when `status_id` is active.
    #[must_use]
    pub fn payload(&self, status_id: u16) -> Option<CombatStatusPayload> {
        let idx = usize::from(status_id);
        if idx <= MAX_LOCAL_STATUS_ID && self.active[idx] {
            Some(self.payloads[idx])
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_msg(
        status_id: u16,
        active: bool,
        duration_ticks: i32,
        payload: CombatStatusPayload,
    ) -> S2cCombatStatus {
        S2cCombatStatus {
            status_id,
            active,
            duration_ticks,
            payload,
        }
    }

    #[test]
    fn apply_update_ignores_out_of_bounds_status_id() {
        let mut table = LocalStatusTable::default();
        table.apply_update(
            &status_msg(
                MAX_LOCAL_STATUS_ID as u16 + 1,
                true,
                36,
                CombatStatusPayload::None,
            ),
            100,
        );
        table.apply_update(
            &status_msg(u16::MAX, true, 36, CombatStatusPayload::None),
            100,
        );

        assert!(!table.is_active(MAX_LOCAL_STATUS_ID as u16 + 1));
        assert_eq!(table.deadline(MAX_LOCAL_STATUS_ID as u16 + 1), None);
        assert!(table.active_snapshot(100).is_empty());
    }

    #[test]
    fn active_snapshot_caps_at_20_and_death_drops_overflow_eligible_status() {
        let mut table = LocalStatusTable::default();
        for id in 0..MAX_LISTED_STATUS_ENTRIES as u16 {
            table.apply_update(&status_msg(id, true, 54, CombatStatusPayload::None), 100);
        }
        // 21st active status is in the death-preserved range `0x96..=0xa3`,
        // so it must be excluded from the 20-entry snapshot and dropped on death.
        table.apply_update(&status_msg(0x96, true, 54, CombatStatusPayload::None), 100);

        let snapshot = table.active_snapshot(100);
        assert_eq!(snapshot.len(), MAX_LISTED_STATUS_ENTRIES);
        assert!(snapshot.iter().all(|entry| entry.status_id < 20));
        assert!(table.is_active(0x96));

        table.apply_death_preservation(100);
        assert!(!table.is_active(0x96));
        assert!(table.active_snapshot(100).is_empty());
    }

    #[test]
    fn apply_update_inactive_clears_bit_deadline_and_payload() {
        let mut table = LocalStatusTable::default();
        let payload = CombatStatusPayload::Param {
            word_7: 0x1111,
            word_9: 0x2222,
        };
        table.apply_update(&status_msg(0x10, true, 36, payload), 100);
        assert!(table.is_active(0x10));
        assert_eq!(table.deadline(0x10), Some(136));
        assert_eq!(table.active_snapshot(100).len(), 1);

        table.apply_update(&status_msg(0x10, false, 0, payload), 110);
        assert!(!table.is_active(0x10));
        assert_eq!(table.deadline(0x10), None);
        assert!(table.active_snapshot(110).is_empty());

        table.apply_update(&status_msg(0x10, true, 18, CombatStatusPayload::None), 120);
        assert_eq!(
            table.active_snapshot(120),
            vec![ActiveStatusEntry {
                status_id: 0x10,
                remaining_seconds: 1,
                payload: CombatStatusPayload::None,
            }]
        );
    }

    #[test]
    fn active_snapshot_returns_minus_one_for_nonpositive_deadline() {
        let mut table = LocalStatusTable::default();
        // `now_tick = 0` with `duration_ticks = 0` yields `deadline == 0`.
        table.apply_update(&status_msg(0x96, true, 0, CombatStatusPayload::None), 0);
        table.apply_update(&status_msg(0x97, true, -1, CombatStatusPayload::None), 0);
        assert_eq!(table.deadline(0x96), Some(0));
        assert_eq!(table.deadline(0x97), Some(-1));

        assert_eq!(
            table.active_snapshot(0),
            vec![
                ActiveStatusEntry {
                    status_id: 0x96,
                    remaining_seconds: -1,
                    payload: CombatStatusPayload::None,
                },
                ActiveStatusEntry {
                    status_id: 0x97,
                    remaining_seconds: -1,
                    payload: CombatStatusPayload::None,
                },
            ]
        );

        // Nonpositive deadlines report `-1` and are not preserved across death.
        table.apply_death_preservation(0);
        assert!(!table.is_active(0x96));
        assert!(!table.is_active(0x97));
    }

    #[test]
    fn payload_accessors_expose_param_word_7_word_9_and_tail_bytes() {
        let mut table = LocalStatusTable::default();
        let tail = [0x5au8; 32];
        table.apply_update(
            &status_msg(
                10,
                true,
                36,
                CombatStatusPayload::Param {
                    word_7: 0x1234,
                    word_9: 0x5678,
                },
            ),
            100,
        );
        table.apply_update(
            &status_msg(
                11,
                true,
                36,
                CombatStatusPayload::Tail {
                    word_7: 0x9abc,
                    bytes: tail,
                },
            ),
            100,
        );

        assert_eq!(
            table.payload(10),
            Some(CombatStatusPayload::Param {
                word_7: 0x1234,
                word_9: 0x5678,
            })
        );
        let snap = table.active_snapshot(100);
        assert_eq!(snap.len(), 2);
        assert_eq!(snap[0].word_7(), Some(0x1234));
        assert_eq!(snap[0].word_9(), Some(0x5678));
        assert_eq!(snap[0].tail_bytes(), None);
        assert_eq!(snap[1].word_7(), Some(0x9abc));
        assert_eq!(snap[1].word_9(), None);
        assert_eq!(snap[1].tail_bytes(), Some(&tail));
    }
}
