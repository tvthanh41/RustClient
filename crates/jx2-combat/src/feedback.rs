/// Fixed circular ring capacity for overhead numeric feedback. Legacy anchor: `0x004f7cb0`.
pub const OVERHEAD_RING_CAPACITY: usize = 20;

/// Per-kind tick lifetimes for kinds `0..=12`. Legacy table VA: `0x00b7fc64`.
pub const OVERHEAD_KIND_LIFETIMES: [i32; 13] = [8, 28, 8, 7, 28, 54, 8, 8, 7, 7, 27, 54, 12];
pub const OVERHEAD_KIND_RED_MISS: u8 = 6;
pub const OVERHEAD_KIND_WHITE_MISS: u8 = 7;
pub const OVERHEAD_KIND_RED_DY: u8 = 8;
pub const OVERHEAD_KIND_WHITE_DY: u8 = 9;

const KIND_PREFIXES: [&str; 6] = ["red", "green", "white", "yellow", "blue", "exp"];
const FALLBACK_LIFETIME_TICKS: i32 = 54;
const KIND_11_MIN_REMAINING_EXCLUSIVE: i32 = -15;

/// Read-only view of an active overhead feedback slot at a given world tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverheadFeedbackView {
    pub slot_index: usize,
    pub amount: i32,
    pub kind: u8,
    pub horizontal_offset: i32, // +15 on even slot_index, -15 on odd
    pub remaining_ticks: i32,
    pub aliases: Vec<String>, // e.g. "(exp)", "(exp0)".. or "(red0)"..
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverheadFeedbackEntry {
    slot_index: usize,
    amount: i32,
    kind: u8,
    created_tick: u64,
}

/// Circular 20-slot overhead numeric feedback queue. Legacy anchor: `0x004f7cb0`.
#[derive(Debug, Clone, Default)]
pub struct OverheadFeedbackQueue {
    slots: [Option<OverheadFeedbackEntry>; OVERHEAD_RING_CAPACITY],
    write_idx: usize,
}

/// Returns the tick lifetime for overhead feedback `kind` (`0..=12` from table, `54` fallback).
pub fn lifetime_ticks(kind: u8) -> i32 {
    OVERHEAD_KIND_LIFETIMES
        .get(kind as usize)
        .copied()
        .unwrap_or(FALLBACK_LIFETIME_TICKS)
}

impl OverheadFeedbackQueue {
    /// Creates an empty 20-slot overhead feedback queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the tick lifetime for overhead feedback `kind` (`0..=12` from table, `54` fallback).
    pub fn lifetime_ticks(kind: u8) -> i32 {
        lifetime_ticks(kind)
    }

    /// Enqueues a strictly positive numeric feedback event at `current_tick`, wrapping modulo 20.
    pub fn push(&mut self, amount: i32, kind: u8, current_tick: u64) {
        if amount <= 0 {
            return;
        }
        let slot_index = self.write_idx;
        self.slots[slot_index] = Some(OverheadFeedbackEntry {
            slot_index,
            amount,
            kind,
            created_tick: current_tick,
        });
        self.write_idx = (self.write_idx + 1) % OVERHEAD_RING_CAPACITY;
    }

    /// Enqueues a non-numeric textual markup feedback event (`6..=9`) at `current_tick`, wrapping modulo 20.
    /// Legacy anchor: `z_unpacked.exe 0x0049de0b..0x0049e011` (`KNpcRes::AddOverheadMarkup` `0x004f7d40`).
    pub fn push_markup(&mut self, kind: u8, current_tick: u64) {
        if !(OVERHEAD_KIND_RED_MISS..=OVERHEAD_KIND_WHITE_DY).contains(&kind) {
            return;
        }
        let slot_index = self.write_idx;
        self.slots[slot_index] = Some(OverheadFeedbackEntry {
            slot_index,
            amount: 0,
            kind,
            created_tick: current_tick,
        });
        self.write_idx = (self.write_idx + 1) % OVERHEAD_RING_CAPACITY;
    }

    /// Collects active overhead feedback views at `current_tick` without mutating queue state.
    pub fn active_entries(&self, current_tick: u64) -> Vec<OverheadFeedbackView> {
        let mut views = Vec::new();
        for entry in self.slots.iter().flatten() {
            let remaining_ticks = compute_remaining_ticks(
                Self::lifetime_ticks(entry.kind),
                entry.created_tick,
                current_tick,
            );
            let min_exclusive = if entry.kind == 11 {
                KIND_11_MIN_REMAINING_EXCLUSIVE
            } else {
                0
            };
            if remaining_ticks <= min_exclusive {
                continue;
            }
            let horizontal_offset = if entry.slot_index % 2 == 0 { 15 } else { -15 };
            views.push(OverheadFeedbackView {
                slot_index: entry.slot_index,
                amount: entry.amount,
                kind: entry.kind,
                horizontal_offset,
                remaining_ticks,
                aliases: format_aliases(entry.kind, entry.amount),
            });
        }
        views
    }
}

fn compute_remaining_ticks(lifetime: i32, created_tick: u64, current_tick: u64) -> i32 {
    let lifetime_i64 = i64::from(lifetime);
    let remaining_i64 = if current_tick >= created_tick {
        let elapsed = (current_tick - created_tick).min(i64::MAX as u64) as i64;
        lifetime_i64 - elapsed
    } else {
        let lead = (created_tick - current_tick).min(i64::MAX as u64) as i64;
        lifetime_i64.saturating_add(lead)
    };
    remaining_i64.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn format_aliases(kind: u8, amount: i32) -> Vec<String> {
    // Textual markup aliases (`z_unpacked.exe 0x00873250..0x00873294`); see docs/evidence/combat-overhead-feedback.md.
    match kind {
        OVERHEAD_KIND_RED_MISS => return vec!["(redmiss)".to_string()],
        OVERHEAD_KIND_WHITE_MISS => return vec!["(whitemiss)".to_string()],
        OVERHEAD_KIND_RED_DY => return vec!["(reddy)".to_string()],
        OVERHEAD_KIND_WHITE_DY => return vec!["(whitedy)".to_string()],
        _ => {}
    }
    let Some(&prefix) = KIND_PREFIXES.get(kind as usize) else {
        return Vec::new();
    };
    let digits = amount.to_string();
    let mut aliases = Vec::with_capacity(digits.len() + usize::from(kind == 5));
    if kind == 5 {
        aliases.push("(exp)".to_string());
    }
    for ch in digits.chars() {
        aliases.push(format!("({prefix}{ch})"));
    }
    aliases
}
