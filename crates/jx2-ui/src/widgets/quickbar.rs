use crate::geometry::RectI;
use crate::render::draw_list::{SpriteKey, UiCooldownSweep, UiQuad};
use crate::tree::WidgetId;
use jx2_combat::{QuickBarSlotView, QUICKBAR_COLS};

/// Presents the bound slot from the live combat session. Legacy anchor: 0x0067a720.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickBarHudModel {
    pub slot_rects: [RectI; QUICKBAR_COLS],
    pub widget: WidgetId,
}

impl QuickBarHudModel {
    /// Emits translucent `SpriteKey::SOLID` cooldown overlay `UiQuad`s scaled by `cooldown_fraction`.
    pub fn build_cooldown_quads(&self, views: &[QuickBarSlotView], scissor: RectI) -> Vec<UiQuad> {
        let mut quads = Vec::new();
        for view in views {
            if !view.cooldown_fraction.is_finite() || view.cooldown_fraction <= 0.0 {
                continue;
            }
            let Some(&rect) = self.slot_rects.get(usize::from(view.col)) else {
                continue;
            };
            let fraction = view.cooldown_fraction.clamp(0.0, 1.0);
            let height = ((rect.height as f32) * fraction).round() as i32;
            if height <= 0 || rect.width <= 0 {
                continue;
            }
            let dst = RectI::new(rect.x, rect.y + (rect.height - height), rect.width, height);
            quads.push(UiQuad {
                widget: self.widget,
                key: SpriteKey::SOLID,
                dst,
                tint: [0, 0, 0, 160],
                scissor,
                stretch: true,
                src: None,
            });
        }
        quads
    }

    /// Emits clockwise 12-o'clock `UiCooldownSweep` overlays (`0x80000000`) for active cooldowns.
    pub fn build_cooldown_sweeps(
        &self,
        views: &[QuickBarSlotView],
        scissors: &[RectI],
    ) -> Vec<UiCooldownSweep> {
        let mut sweeps = Vec::new();
        for view in views {
            if !view.cooldown_fraction.is_finite() || view.cooldown_fraction <= 0.0 {
                continue;
            }
            let col = usize::from(view.col);
            let Some(&rect) = self.slot_rects.get(col) else {
                continue;
            };
            let Some(&scissor) = scissors.get(col) else {
                continue;
            };
            if rect.is_empty() || scissor.is_empty() {
                continue;
            }
            let progress = (1.0 - view.cooldown_fraction).clamp(0.0, 1.0);
            sweeps.push(UiCooldownSweep {
                widget: self.widget,
                dst: rect,
                progress,
                tint: [0, 0, 0, 128],
                scissor,
            });
        }
        sweeps
    }
}
