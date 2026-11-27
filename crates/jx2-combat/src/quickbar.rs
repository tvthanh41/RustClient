use crate::{CombatCooldowns, SkillMutexTable};

pub const QUICKBAR_PAGES: usize = 4;
pub const QUICKBAR_COLS: usize = 8;

/// Single entry stored in a QuickBar slot.
///
/// Legacy anchors: `0x0041808f` (skill type 4), `0x00417e37` (clear type 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickBarSlotEntry {
    pub entry_type: u8, // 4 = skill (0x0041808f), 0 = clear
    pub sub_param: u8,
    pub entry_id: i32,
}

/// Read-only view of one QuickBar slot with its live cooldown fraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuickBarSlotView {
    pub page: u8,
    pub col: u8,
    pub entry: Option<QuickBarSlotEntry>,
    pub cooldown_fraction: f32,
}

/// Client-side 4-page x 8-column QuickBar state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickBarState {
    slots: [[Option<QuickBarSlotEntry>; QUICKBAR_COLS]; QUICKBAR_PAGES],
}

impl QuickBarState {
    /// Creates an empty 4x8 QuickBar state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns (or clears when `entry.entry_type == 0`) a slot at `(page, col)`.
    ///
    /// Returns `false` if `page >= QUICKBAR_PAGES` or `col >= QUICKBAR_COLS`.
    pub fn assign(&mut self, page: u8, col: u8, entry: QuickBarSlotEntry) -> bool {
        let Some(slot) = self
            .slots
            .get_mut(usize::from(page))
            .and_then(|row| row.get_mut(usize::from(col)))
        else {
            return false;
        };
        *slot = if entry.entry_type == 0 {
            None
        } else {
            Some(entry)
        };
        true
    }

    /// Clears a slot at `(page, col)`.
    ///
    /// Returns `false` if `page >= QUICKBAR_PAGES` or `col >= QUICKBAR_COLS`.
    pub fn clear(&mut self, page: u8, col: u8) -> bool {
        let Some(slot) = self
            .slots
            .get_mut(usize::from(page))
            .and_then(|row| row.get_mut(usize::from(col)))
        else {
            return false;
        };
        *slot = None;
        true
    }

    /// Returns the entry at `(page, col)`, or `None` if empty or out of bounds.
    pub fn get(&self, page: u8, col: u8) -> Option<QuickBarSlotEntry> {
        self.slots
            .get(usize::from(page))
            .and_then(|row| row.get(usize::from(col)))
            .copied()
            .flatten()
    }

    /// Clears all QuickBar slots across all pages.
    pub fn clear_all(&mut self) {
        self.slots = Default::default();
    }

    /// Returns the 8 slot views for `page`, computing `cooldown_fraction` for skill entries (`entry_type == 4`).
    ///
    /// Returns an empty `Vec` if `page >= QUICKBAR_PAGES`.
    pub fn page_views(
        &self,
        page: u8,
        cooldowns: &CombatCooldowns,
        mutex: &SkillMutexTable,
        now_tick: u64,
    ) -> Vec<QuickBarSlotView> {
        let Some(row) = self.slots.get(usize::from(page)) else {
            return Vec::new();
        };

        row.iter()
            .enumerate()
            .map(|(col_idx, &entry)| {
                let cooldown_fraction = match entry {
                    Some(e) if e.entry_type == 4 => u16::try_from(e.entry_id)
                        .map_or(0.0, |skill_id| {
                            cooldowns.cooldown_fraction(skill_id, now_tick, mutex)
                        }),
                    _ => 0.0,
                };
                QuickBarSlotView {
                    page,
                    col: col_idx as u8,
                    entry,
                    cooldown_fraction,
                }
            })
            .collect()
    }
}
