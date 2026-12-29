//! Tầng render giao diện: dựng draw list (CPU), nạp sprite vào atlas, và vẽ trên WGPU.

pub mod atlas;
pub mod draw_list;
pub mod inline_pics;
pub mod metrics;
pub mod renderer;
pub mod sprites;

pub use atlas::{AtlasDirtyRect, AtlasEntry, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
pub use draw_list::{
    append_edit_overlay, append_list_rows, append_matrix_cells, append_open_popups,
    append_scroll_thumb, append_solid_box, append_tooltip, build_draw_list, build_draw_list_at,
    build_draw_list_with_inline_pics, collect_sprite_keys, cooldown_sweep_fan_points, DrawItem,
    DrawList, DrawStats, ExternalTextureId, SpriteKey, UiCooldownSweep, UiQuad, UiTextCmd,
    DYNAMIC_VIEW_TEXTURE_ID_BASE, F3_PAPERDOLL_TEXTURE_ID, F3_PET_VIEW_TEXTURE_ID,
    IB_PREVIEW_TEXTURE_ID,
};
pub use inline_pics::{
    InlinePicAtlas, InlinePicEntry, InlinePicSizeTable, DYNAMIC_PIC_BASE_INDEX, INLINE_PIC_INI_HASH,
};
pub use metrics::FontMetrics;
pub use renderer::{
    quad_destination, Batch, BatchSource, PreparedDraw, RenderStats, UiRenderer, UiVertex,
    MAX_TEXT_CACHE_ENTRIES,
};
pub use sprites::{PakSpriteSource, SpriteDimensions, SpriteError, SpriteSource};
