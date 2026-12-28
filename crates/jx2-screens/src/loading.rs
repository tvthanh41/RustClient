//! Legacy `KUiLoading` map-transition overlay state (`z_unpacked.exe 0x6d76f5..0x6d7902`, RTTI `0x8fdcd8`).
//! See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.10.

use jx2_ui::{OpenScreen, RawValue};

/// Hash of `\ui\第三版\载入中.ini` (`KUiLoading`).
pub const LEGACY_LOADING_HASH: u32 = 0xf1a6_1d4b;

/// Runtime state for the `KUiLoading` map-transition overlay (`Main`/`Time`, `MapFrame`,
/// `TxtLoading`, `TxtLoadingTip`, `Processing`).
#[derive(Debug, Clone, PartialEq)]
pub struct KUiLoadingState {
    pub active: bool,
    pub elapsed_ms: u32,
    pub tip_interval_ms: u32,
    pub map_frame: u32,
    pub loading_text: String,
    pub tips: Vec<String>,
    pub tip_index: usize,
    pub processing_color: [u8; 4],
    pub processing_increase: f32,
    pub processing_progress: f32,
}

impl Default for KUiLoadingState {
    fn default() -> Self {
        Self {
            active: false,
            elapsed_ms: 0,
            tip_interval_ms: 3000,
            map_frame: 0,
            loading_text: String::new(),
            tips: Vec::new(),
            tip_index: 0,
            processing_color: [255, 215, 0, 255],
            processing_increase: 0.25,
            processing_progress: 0.0,
        }
    }
}

impl KUiLoadingState {
    /// Starts a map-transition loading overlay for `map_id`.
    pub fn begin_map_transition(&mut self, map_id: u32, map_name: &str) {
        self.active = true;
        self.elapsed_ms = 0;
        self.map_frame = map_id;
        self.loading_text = if map_name.is_empty() {
            format!("Loading map {map_id}...")
        } else {
            format!("Loading {map_name}...")
        };
        self.processing_progress = 0.0;
    }

    /// Advances elapsed time, `Processing` progress by `Increase`, and cycles tips every `Time` ms.
    pub fn tick(&mut self, dt_ms: u32) {
        if !self.active {
            return;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        let dt_sec = dt_ms as f32 * 0.001;
        let step = self.processing_increase.max(0.0) * dt_sec;
        self.processing_progress = (self.processing_progress + step).clamp(0.0, 1.0);
        if !self.tips.is_empty() && self.tip_interval_ms > 0 {
            self.tip_index = ((self.elapsed_ms / self.tip_interval_ms) as usize) % self.tips.len();
        }
    }

    /// Completes and hides the loading overlay.
    pub fn complete(&mut self) {
        self.processing_progress = 1.0;
        self.active = false;
    }

    /// Returns the currently selected tip string, if any tips are loaded.
    #[must_use]
    pub fn current_tip(&self) -> Option<&str> {
        self.tips.get(self.tip_index).map(String::as_str)
    }

    /// Reads `_TipTxtCount` and `_TipTxt0..` or 1-based `_TipTxt1..` from `TxtLoadingTip` or `[TxtLoadingTip_03]`.
    pub fn load_tips_from_screen(&mut self, screen: &OpenScreen) {
        let Some(w) = screen
            .tree
            .find("TxtLoadingTip")
            .and_then(|id| screen.tree.widget(id))
        else {
            return;
        };
        let Some(bag) = [&w.props]
            .into_iter()
            .chain(
                (0..3)
                    .rev()
                    .filter_map(|slot| w.resolution_variant_props(slot)),
            )
            .find(|b| {
                b.get_text("_TipTxtCount")
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .is_some_and(|n| n > 0)
            })
        else {
            return;
        };
        let count = bag
            .get_text("_TipTxtCount")
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let start = usize::from(bag.get_text("_TipTxt0").is_none());
        self.tips.clear();
        for i in start..start + count {
            if let Some(text) = bag
                .get_text(&format!("_TipTxt{i}"))
                .filter(|t| !t.is_empty())
            {
                self.tips.push(text.into_owned());
            }
        }
        self.tip_index = 0;
    }

    /// Synchronizes `TxtLoading`, `TxtLoadingTip`, and `Processing` widgets on an open `KUiLoading` screen.
    pub fn sync_widgets(&self, screen: &mut OpenScreen) {
        set_prop(screen, "TxtLoading", "$Text", &self.loading_text);
        if let Some(tip) = self.current_tip() {
            set_prop(screen, "TxtLoadingTip", "$Text", tip);
        }
        let pct = format!("{}%", (self.processing_progress * 100.0).round() as u32);
        set_prop(screen, "Processing", "$Text", &pct);
        let [r, g, b, _] = self.processing_color;
        set_prop(screen, "Processing", "Color", &format!("{r},{g},{b}"));
    }
}

fn set_prop(screen: &mut OpenScreen, name: &str, key: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some(w) = screen.tree.widget_mut(id) else {
        return;
    };
    w.props.insert(key, RawValue::text(value));
}
