/// Minimum allowed interval between automatic `C2S 0x26/0x02` potion requests (anti-autoplay guard).
pub const MIN_POTION_COOLDOWN_MS: u64 = 500;
/// Minimum allowed interval between automatic buff skill casts (`TODO(FEAT-23-STAGE2)`).
pub const MIN_BUFF_COOLDOWN_MS: u64 = 1_000;
/// Minimum allowed interval between automatic ground-item pickup requests (`TODO(FEAT-23-STAGE2)`).
pub const MIN_PICKUP_COOLDOWN_MS: u64 = 500;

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
    /// Opt-in self-buff skill automation (`false` by default).
    pub auto_buff_enabled: bool,
    /// Skill ID to cast when `auto_buff_enabled` is true (`0` = disabled).
    pub auto_buff_skill_id: u16,
    /// Clamped to `>= MIN_BUFF_COOLDOWN_MS` (`1000 ms`).
    pub auto_buff_cooldown_ms: u64,
    /// Opt-in nearby ground-item pickup (`false` by default).
    pub auto_pickup_enabled: bool,
    pub auto_pickup_radius_mps: i32,
    /// Clamped to `>= MIN_PICKUP_COOLDOWN_MS` (`500 ms`).
    pub auto_pickup_cooldown_ms: u64,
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
            auto_buff_enabled: false,
            auto_buff_skill_id: 0,
            auto_buff_cooldown_ms: MIN_BUFF_COOLDOWN_MS,
            auto_pickup_enabled: false,
            auto_pickup_radius_mps: 400,
            auto_pickup_cooldown_ms: MIN_PICKUP_COOLDOWN_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutomationOutcome {
    pub used_potion_item_id: Option<u32>,
    pub selected_target_dw_id: Option<u32>,
    pub cast_buff_skill_id: Option<u16>,
    pub picked_obj_id: Option<u32>,
}

impl AutomationOutcome {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.used_potion_item_id.is_none()
            && self.selected_target_dw_id.is_none()
            && self.cast_buff_skill_id.is_none()
            && self.picked_obj_id.is_none()
    }
}

// TODO(FEAT-23-STAGE2): Wire into `game_session.rs:1520` `step_automation`.
/// Pure evaluator returning the buff `skill_id` to cast when enabled, unblocked, inactive, and off cooldown.
#[must_use]
pub fn evaluate_auto_buff(
    cfg: &AutomationConfig,
    now_ms: u64,
    last_buff_ms: Option<u64>,
    buff_active: bool,
    busy: bool,
) -> Option<u16> {
    if !cfg.enabled || !cfg.auto_buff_enabled || cfg.auto_buff_skill_id == 0 || busy || buff_active
    {
        return None;
    }
    let cooldown = cfg.auto_buff_cooldown_ms.max(MIN_BUFF_COOLDOWN_MS);
    let ready = last_buff_ms.is_none_or(|prev| now_ms.saturating_sub(prev) >= cooldown);
    ready.then_some(cfg.auto_buff_skill_id)
}

// TODO(FEAT-23-STAGE2): Wire into `game_session.rs:1520` `step_automation`.
/// Pure evaluator selecting the nearest ground object ID within `auto_pickup_radius_mps`.
#[must_use]
pub fn evaluate_auto_pickup(
    cfg: &AutomationConfig,
    now_ms: u64,
    last_pickup_ms: Option<u64>,
    local_mps: (i32, i32),
    candidates: &[(u32, (i32, i32))],
    busy: bool,
) -> Option<u32> {
    if !cfg.enabled || !cfg.auto_pickup_enabled || cfg.auto_pickup_radius_mps <= 0 || busy {
        return None;
    }
    let cooldown = cfg.auto_pickup_cooldown_ms.max(MIN_PICKUP_COOLDOWN_MS);
    if !last_pickup_ms.is_none_or(|prev| now_ms.saturating_sub(prev) >= cooldown) {
        return None;
    }
    let radius = i64::from(cfg.auto_pickup_radius_mps);
    let max_dist_sq = radius.saturating_mul(radius);
    candidates
        .iter()
        .filter_map(|&(obj_id, pos)| {
            let dx = i64::from(pos.0) - i64::from(local_mps.0);
            let dy = i64::from(pos.1) - i64::from(local_mps.1);
            let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
            (obj_id != 0 && dist_sq <= max_dist_sq).then_some((dist_sq, obj_id))
        })
        .min()
        .map(|(_, obj_id)| obj_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_disables_buff_and_pickup_and_outcome_is_empty() {
        let cfg = AutomationConfig::default();
        assert!(!cfg.enabled);
        assert!(!cfg.auto_buff_enabled);
        assert_eq!(cfg.auto_buff_skill_id, 0);
        assert!(!cfg.auto_pickup_enabled);
        assert!(AutomationOutcome::default().is_empty());

        let outcome_buff = AutomationOutcome {
            cast_buff_skill_id: Some(42),
            ..Default::default()
        };
        assert!(!outcome_buff.is_empty());

        let outcome_pick = AutomationOutcome {
            picked_obj_id: Some(77),
            ..Default::default()
        };
        assert!(!outcome_pick.is_empty());
    }

    #[test]
    fn evaluate_auto_buff_enforces_cooldown_and_gates() {
        let cfg = AutomationConfig {
            enabled: true,
            auto_buff_enabled: true,
            auto_buff_skill_id: 105,
            auto_buff_cooldown_ms: 100, // clamped to MIN_BUFF_COOLDOWN_MS
            ..Default::default()
        };
        assert_eq!(evaluate_auto_buff(&cfg, 100, None, false, false), Some(105));
        assert_eq!(evaluate_auto_buff(&cfg, 500, Some(100), false, false), None);
        assert_eq!(
            evaluate_auto_buff(&cfg, 1100, Some(100), false, false),
            Some(105)
        );
        assert_eq!(evaluate_auto_buff(&cfg, 1100, Some(100), true, false), None);
        assert_eq!(evaluate_auto_buff(&cfg, 1100, Some(100), false, true), None);
    }

    #[test]
    fn evaluate_auto_pickup_picks_nearest_in_radius_and_respects_cooldown() {
        let cfg = AutomationConfig {
            enabled: true,
            auto_pickup_enabled: true,
            auto_pickup_radius_mps: 300,
            auto_pickup_cooldown_ms: 50, // clamped to MIN_PICKUP_COOLDOWN_MS
            ..Default::default()
        };
        let candidates = [(10, (1250, 1000)), (20, (1100, 1000)), (30, (1500, 1000))];
        assert_eq!(
            evaluate_auto_pickup(&cfg, 100, None, (1000, 1000), &candidates, false),
            Some(20)
        );
        assert_eq!(
            evaluate_auto_pickup(&cfg, 300, Some(100), (1000, 1000), &candidates, false),
            None
        );
        assert_eq!(
            evaluate_auto_pickup(&cfg, 600, Some(100), (1000, 1000), &candidates, false),
            Some(20)
        );
        assert_eq!(
            evaluate_auto_pickup(&cfg, 600, Some(100), (1000, 1000), &candidates, true),
            None
        );
    }
}
