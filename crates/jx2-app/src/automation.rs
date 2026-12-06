/// Minimum allowed interval between automatic `C2S 0x26/0x02` potion requests (anti-autoplay guard).
pub const MIN_POTION_COOLDOWN_MS: u64 = 500;

/// Opt-in client QoL settings (`enabled = false` by default; legacy client has no built-in bot
/// and enforces server anti-autoplay `C2S 0x49` / CAPTCHA `0x0094eeed`).
/// See docs/evidence/client-automation-and-pickup-seam.md §1, §3, and Addendum (2026-12-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationConfig {
    pub enabled: bool,
    /// `0` = disabled; `1..=99` triggers when local `life_percent < hp_threshold_pct`.
    pub hp_threshold_pct: u8,
    /// 0-based `QuickBarState` page (`0..=3`, where `0` is main bar `1..8`).
    pub hp_quickbar_page: u8,
    /// 0-based `QuickBarState` column (`0..=7`).
    pub hp_quickbar_slot: u8,
    /// `0` = disabled; `1..=99` triggers when local mana percentage `< mp_threshold_pct`.
    pub mp_threshold_pct: u8,
    /// 0-based `QuickBarState` page (`0..=3`, where `0` is main bar `1..8`).
    pub mp_quickbar_page: u8,
    /// 0-based `QuickBarState` column (`0..=7`).
    pub mp_quickbar_slot: u8,
    /// Clamped to `>= MIN_POTION_COOLDOWN_MS` (`500 ms`).
    pub potion_cooldown_ms: u64,
    /// Client-local `selected_entity` selection only (`0` packets).
    pub auto_target_hostile: bool,
    pub auto_target_radius_mps: i32,
}

impl Default for AutomationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            hp_threshold_pct: 0,
            hp_quickbar_page: 0,
            hp_quickbar_slot: 0,
            mp_threshold_pct: 0,
            mp_quickbar_page: 0,
            mp_quickbar_slot: 0,
            potion_cooldown_ms: MIN_POTION_COOLDOWN_MS,
            auto_target_hostile: false,
            auto_target_radius_mps: 800,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutomationOutcome {
    pub used_potion_item_id: Option<u32>,
    pub selected_target_dw_id: Option<u32>,
}

impl AutomationOutcome {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.used_potion_item_id.is_none() && self.selected_target_dw_id.is_none()
    }
}
