//! GPU text rendering: atlas glyph `R8Unorm`, pipeline alpha-blend và batch vertex.
//!
//! Kiến trúc (đồng bộ với quyết định ở `docs/tasks/FEAT-08/INDEX.md`): phần **dữ liệu**
//! (bảng mã, rich-text, font `ASF`, layout) nằm trong crate `jx2-text` không phụ thuộc
//! GPU; phần **GPU** nằm ở đây, trong `jx2-render/src/text/`.
//!
//! ```
//! use jx2_render::text::{build_glyph_atlas, build_text_vertices};
//! # let _ = (build_glyph_atlas, build_text_vertices);
//! ```
//!
//! Luồng điển hình:
//! 1. `FontSet::load_from_dir(data_dir, AsfAlphaMode::Exact)`.
//! 2. `RichText::parse(...)` + `layout(..., &AsfMeasurer::new(font, AdvanceMode::InkFit), ...)`.
//! 3. `TextRenderer::new(&GraphicsContext, &fonts)`.
//! 4. Mỗi frame: `renderer.draw(device, queue, &mut encoder, &view, &rich, &layout, origin, height)`.

pub mod atlas;
pub mod renderer;

pub use atlas::{build_glyph_atlas, GlyphAtlas, GlyphKey, GlyphSlot};
pub use jx2_text::rich_text::{KeyHintStyle, KEY_HINT_PADDING};
pub use renderer::{
    build_text_vertices, build_text_vertices_with_fallback, emit_text_vertices,
    emit_text_vertices_with_fallback, GpuTextVertex, TextRenderer,
};
