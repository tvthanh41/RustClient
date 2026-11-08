//! Tầng render giao diện: dựng draw list (CPU), nạp sprite vào atlas, và vẽ trên WGPU.

pub mod atlas;
pub mod draw_list;
pub mod metrics;
pub mod renderer;
pub mod sprites;

pub use atlas::{AtlasEntry, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
pub use draw_list::{
    append_edit_overlay, append_jigsaw, append_list_rows, append_matrix_cells, append_scroll_thumb,
    build_draw_list, build_draw_list_at, collect_sprite_keys, DrawItem, DrawList, DrawStats,
    SpriteKey, UiQuad, UiTextCmd,
};
pub use metrics::FontMetrics;
pub use renderer::{Batch, PreparedDraw, RenderStats, UiRenderer, UiVertex};
pub use sprites::{PakSpriteSource, SpriteError, SpriteSource};
