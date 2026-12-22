//! Dàn trang văn bản: đo, ngắt dòng, căn lề và xếp dòng.
//!
//! # Mô hình độ rộng (quan trọng)
//!
//! Client gốc (`Shiina.dll`) đếm 1–2 đơn vị cho việc **đếm dòng**, nhưng nếu vẽ đúng
//! nửa-ô thì **57 glyph** của font 16 bị chồng lấn. Vì vậy mặc định dùng
//! [`AdvanceMode::InkFit`]: `advance = clamp(ink + 1, min, cell)`, khoảng trắng =
//! `round(cell * 0.4)`, glyph blank = độ rộng chữ gốc không dấu. Chế độ
//! [`AdvanceMode::HalfCell`] / [`AdvanceMode::Cell`] chỉ dùng để đối chứng.
//!
//! Layout làm việc trên **Unicode `char`** (sau khi giải mã bảng mã); việc ánh xạ
//! char → glyph `ASF` do [`crate::font::AsfMeasurer`] đảm nhiệm.

use crate::rich_text::{RichText, SpanKind};

/// Đơn vị đo độ rộng ký tự.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdvanceMode {
    /// `clamp(ink + 1, min, cell)` — mặc định, không chồng lấn.
    #[default]
    InkFit,
    /// ASCII = `cell/2`, byte ≥ 0x80 = `cell` (mô phỏng cách `Shiina` đếm; **chồng lấn**).
    HalfCell,
    /// Mọi ký tự = `cell` (monospace thuần).
    Cell,
}

/// Nguồn số đo ký tự cho layout.
pub trait TextMeasurer {
    /// Độ rộng (px) của codepoint.
    fn advance(&self, code: u32) -> f32;
    /// Chiều cao một dòng (px), chưa gồm `row_space`.
    fn line_height(&self) -> f32;
    /// `true` nếu codepoint có glyph để vẽ (khoảng trắng luôn `true`).
    fn glyph_present(&self, code: u32) -> bool;
}

/// Cách quy đổi `max_width` khi ngắt dòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrapMode {
    /// Ngắt theo **pixel** đo từ font (mặc định của crate).
    #[default]
    Pixels,
    /// Ngắt theo **đơn vị gốc Kingsoft** (`Shiina.dll`): ASCII = 1, byte ≥ 0x80 = 2,
    /// 1 đơn vị = `font_size / 2` pixel (ASCII nửa ô, byte cao full ô).
    KingsoftUnits,
}

/// Chuỗi thay thế khi cắt dòng — bản gốc dùng **hai dấu chấm** (`TGetLimitLenEncodedString`).
pub const ELLIPSIS_TEXT: &str = "..";

/// Ký tự không được đứng đầu dòng (bảng gốc `Shiina.dll` @ `0x101FC360`).
pub const FORBIDDEN_AT_LINE_HEAD: [char; 7] = ['!', ')', ',', ':', ';', '>', '?'];

/// `true` nếu ký tự không được đứng đầu dòng.
#[must_use]
pub fn is_forbidden_at_line_head(ch: char) -> bool {
    FORBIDDEN_AT_LINE_HEAD.contains(&ch)
}

/// Căn ngang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HAlign {
    /// Căn trái.
    #[default]
    Left,
    /// Căn giữa.
    Center,
    /// Căn phải.
    Right,
}

/// Căn dọc trong khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// Sát trên.
    #[default]
    Top,
    /// Giữa khung.
    Middle,
}

/// Căn lề toàn khối (khớp khóa `text_justification` của client).
///
/// Khi khác [`TextJustification::Left`], giá trị này **ưu tiên** hơn [`HAlign`]
/// (client cấu hình `text_justification=0` nên mặc định vẫn là `HAlign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextJustification {
    /// Trái.
    #[default]
    Left,
    /// Giữa.
    Center,
    /// Phải.
    Right,
}

/// Tùy chọn dàn trang.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    /// Chiều rộng tối đa (px). `None` = không ngắt dòng.
    pub max_width: Option<f32>,
    /// Số dòng tối đa.
    pub max_lines: Option<usize>,
    /// Bật tự động ngắt dòng theo từ.
    pub word_wrap: bool,
    /// Căn ngang.
    pub h_align: HAlign,
    /// Căn dọc (cần `box_height`).
    pub v_align: VAlign,
    /// Khoảng cách thêm giữa các dòng (px).
    pub row_space: f32,
    /// Căn lề toàn khối (`text_justification`).
    pub justification: TextJustification,
    /// Cắt và thêm `"..."` khi vượt `max_lines`.
    pub ellipsis: bool,
    /// Chiều cao khung (cho [`VAlign::Middle`]).
    pub box_height: Option<f32>,
    /// Chế độ đo (do measurer quyết định; giữ ở đây để API đối xứng).
    pub advance_mode: AdvanceMode,
    /// Cách quy đổi `max_width` khi ngắt dòng.
    pub wrap_mode: WrapMode,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            max_width: None,
            max_lines: None,
            word_wrap: true,
            h_align: HAlign::Left,
            v_align: VAlign::Top,
            row_space: 0.0,
            justification: TextJustification::Left,
            ellipsis: false,
            box_height: None,
            advance_mode: AdvanceMode::InkFit,
            wrap_mode: WrapMode::Pixels,
        }
    }
}

/// Một glyph đã đặt vị trí.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaidOutGlyph {
    /// Codepoint Unicode.
    pub code: u32,
    /// Tọa độ x trong dòng (đã cộng căn lề).
    pub x: f32,
    /// Tọa độ y của dòng.
    pub y: f32,
    /// Chỉ số span nguồn trong [`RichText`].
    pub span_index: usize,
}

/// Resolves natural `.spr` canvas `(width, height)` for `SpanKind::EmbeddedPic { index }`.
/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §3.1 (`KInlinePicSink 0x6260e0`/`0x626500`).
pub trait InlinePicMetrics {
    /// Returns `(width, height)` in pixels, or `None` for missing/out-of-range indices (`0 px` no-op).
    fn pic_size(&self, index: u16) -> Option<(f32, f32)>;
}

struct NoInlinePics;

impl InlinePicMetrics for NoInlinePics {
    fn pic_size(&self, _index: u16) -> Option<(f32, f32)> {
        None
    }
}

/// A positioned inline picture emitted from `SpanKind::EmbeddedPic`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaidOutInlinePic {
    pub span_index: usize,
    pub index: u16,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Một dòng đã dàn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutLine {
    /// Các glyph theo thứ tự.
    pub glyphs: Vec<LaidOutGlyph>,
    pub inline_pics: Vec<LaidOutInlinePic>,
    /// Bề rộng dòng (px).
    pub width: f32,
    /// Tọa độ y của dòng.
    pub y: f32,
    /// Chiều cao dòng (gồm `row_space`).
    pub height: f32,
}

/// Kết quả dàn trang.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextLayout {
    /// Các dòng.
    pub lines: Vec<LayoutLine>,
    /// Bề rộng lớn nhất (px).
    pub width: f32,
    /// Tổng chiều cao (px).
    pub height: f32,
    /// `true` nếu bị cắt do `max_lines`.
    pub truncated: bool,
    /// Số glyph không có trong font.
    pub missing_glyphs: u32,
}

impl TextLayout {
    /// Chữ thuần của layout (không gồm xuống dòng).
    #[must_use]
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            for glyph in &line.glyphs {
                if let Some(ch) = char::from_u32(glyph.code) {
                    out.push(ch);
                }
            }
        }
        out
    }
}

const EPS: f32 = 0.001;

enum PendingKind {
    Glyph { code: u32 },
    InlinePic { index: u16, height: f32 },
}

struct PendingItem {
    kind: PendingKind,
    span_index: usize,
    advance: f32,
    /// Đơn vị gốc Kingsoft (ASCII = 1, byte ≥ 0x80 = 2).
    units: f32,
    break_after: bool,
}

/// Dàn trang một [`RichText`].
#[must_use]
pub fn layout(rich: &RichText, measurer: &dyn TextMeasurer, options: &LayoutOptions) -> TextLayout {
    layout_with_inline_pics(rich, measurer, options, &NoInlinePics)
}

/// Lays out a [`RichText`] while reserving space for `SpanKind::EmbeddedPic` via `inline_pics`.
#[must_use]
pub fn layout_with_inline_pics(
    rich: &RichText,
    measurer: &dyn TextMeasurer,
    options: &LayoutOptions,
    inline_pics: &dyn InlinePicMetrics,
) -> TextLayout {
    let line_height = measurer.line_height() + options.row_space.max(0.0);
    // Đơn vị Kingsoft: 1 đơn vị = font_size / 2 pixel.
    let font_size = measurer.line_height().max(1.0);
    let units_per_px = 2.0 / font_size;

    let mut lines: Vec<LayoutLine> = Vec::new();
    let mut current: Vec<PendingItem> = Vec::new();
    let mut line_width = 0.0f32;
    let mut line_units = 0.0f32;
    let mut missing = 0u32;

    let wrap_line_if_needed = |current: &mut Vec<PendingItem>,
                               lines: &mut Vec<LayoutLine>,
                               line_width: &mut f32,
                               line_units: &mut f32,
                               advance: f32,
                               units: f32,
                               allow_break: bool| {
        if !options.word_wrap || !allow_break {
            return;
        }
        let Some(max_width) = options.max_width else {
            return;
        };
        let over = match options.wrap_mode {
            WrapMode::Pixels => *line_width + advance > max_width + EPS,
            WrapMode::KingsoftUnits => *line_units + units > max_width * units_per_px + EPS,
        };
        if !over {
            return;
        }
        let mut split_at = last_break(current).unwrap_or(current.len());
        // Không để dấu cấm (`! ) , : ; > ?`) đứng đầu dòng:
        // kéo nó về dòng hiện tại (chấp nhận tràn nhẹ).
        if split_at < current.len() {
            if let PendingKind::Glyph { code } = current[split_at].kind {
                if let Some(next) = char::from_u32(code) {
                    if is_forbidden_at_line_head(next) {
                        split_at += 1;
                    }
                }
            }
        }
        let rest = current.split_off(split_at);
        let mut finished = std::mem::take(current);
        trim_trailing_spaces(&mut finished);
        let finished_width = width_of(&finished);
        lines.push(finalize_line(finished, finished_width, line_height));
        *current = rest;
        *line_width = width_of(current);
        *line_units = units_of(current);
    };

    for (span_index, span) in rich.spans.iter().enumerate() {
        if let SpanKind::EmbeddedPic { index } = span.kind {
            if let Some((w, h)) = inline_pics.pic_size(index) {
                if w > 0.0 && h > 0.0 {
                    let advance = w;
                    let pic_height = h;
                    let units = (w * units_per_px).max(1.0);
                    wrap_line_if_needed(
                        &mut current,
                        &mut lines,
                        &mut line_width,
                        &mut line_units,
                        advance,
                        units,
                        true,
                    );
                    current.push(PendingItem {
                        kind: PendingKind::InlinePic {
                            index,
                            height: pic_height,
                        },
                        span_index,
                        advance,
                        units,
                        break_after: true,
                    });
                    line_width += advance;
                    line_units += units;
                }
            }
            continue;
        }

        for ch in span.text.chars() {
            let code = ch as u32;
            if ch == '\n' {
                lines.push(finalize_line(
                    std::mem::take(&mut current),
                    line_width,
                    line_height,
                ));
                line_width = 0.0;
                line_units = 0.0;
                continue;
            }

            if !measurer.glyph_present(code) {
                missing += 1;
            }
            let advance = measurer.advance(code).max(0.0);
            let units = if code < 0x80 { 1.0 } else { 2.0 };

            // Bản gốc không để các dấu `! ) , : ; > ?` đứng đầu dòng:
            // nếu ký tự kế tiếp thuộc nhóm này thì cho phép tràn nhẹ.
            wrap_line_if_needed(
                &mut current,
                &mut lines,
                &mut line_width,
                &mut line_units,
                advance,
                units,
                !is_forbidden_at_line_head(ch),
            );

            let break_after = ch == ' ' || is_cjk(ch);
            current.push(PendingItem {
                kind: PendingKind::Glyph { code },
                span_index,
                advance,
                units,
                break_after,
            });
            line_width += advance;
            line_units += units;
        }
    }

    if !current.is_empty() || lines.is_empty() {
        lines.push(finalize_line(current, line_width, line_height));
    }

    // Cắt theo max_lines + ellipsis
    let mut truncated = false;
    if let Some(max_lines) = options.max_lines {
        if lines.len() > max_lines {
            truncated = true;
            lines.truncate(max_lines.max(1));
            if options.ellipsis {
                if let Some(last) = lines.last_mut() {
                    append_ellipsis(last, measurer, options);
                }
            }
        }
    }

    // Căn lề + tọa độ y
    let container = options
        .max_width
        .unwrap_or_else(|| lines.iter().map(|l| l.width).fold(0.0f32, f32::max));
    let align = effective_align(options);
    let block_height: f32 = lines.iter().map(|l| l.height).sum();
    let y_offset = match (options.v_align, options.box_height) {
        (VAlign::Middle, Some(box_height)) => ((box_height - block_height) / 2.0).max(0.0),
        _ => 0.0,
    };

    let mut cursor_y = y_offset;
    for line in &mut lines {
        let offset = match align {
            HAlign::Left => 0.0,
            HAlign::Center => ((container - line.width) / 2.0).max(0.0),
            HAlign::Right => (container - line.width).max(0.0),
        };
        line.y = cursor_y;
        cursor_y += line.height;
        for glyph in &mut line.glyphs {
            glyph.x += offset;
            glyph.y = line.y;
        }
        for pic in &mut line.inline_pics {
            pic.x += offset;
            pic.y = line.y;
        }
    }

    let width = lines.iter().map(|l| l.width).fold(0.0f32, f32::max);
    let height = block_height;

    TextLayout {
        lines,
        width,
        height,
        truncated,
        missing_glyphs: missing,
    }
}

/// Đo kích thước khối văn bản.
#[must_use]
pub fn measure(
    rich: &RichText,
    measurer: &dyn TextMeasurer,
    options: &LayoutOptions,
) -> (f32, f32) {
    let result = layout(rich, measurer, options);
    (result.width, result.height)
}

fn finalize_line(items: Vec<PendingItem>, width: f32, base_line_height: f32) -> LayoutLine {
    let height = items
        .iter()
        .fold(base_line_height, |acc, it| match it.kind {
            PendingKind::InlinePic { height, .. } => acc.max(height),
            _ => acc,
        });
    let mut glyphs = Vec::new();
    let mut inline_pics = Vec::new();
    let mut cursor = 0.0f32;
    for item in items {
        let x = cursor;
        cursor += item.advance;
        match item.kind {
            PendingKind::Glyph { code } => glyphs.push(LaidOutGlyph {
                code,
                x,
                y: 0.0,
                span_index: item.span_index,
            }),
            PendingKind::InlinePic {
                index,
                height: pic_height,
            } => inline_pics.push(LaidOutInlinePic {
                span_index: item.span_index,
                index,
                x,
                y: 0.0,
                width: item.advance,
                height: pic_height,
            }),
        }
    }
    LayoutLine {
        glyphs,
        inline_pics,
        width,
        y: 0.0,
        height,
    }
}

fn effective_align(options: &LayoutOptions) -> HAlign {
    match options.justification {
        TextJustification::Left => options.h_align,
        TextJustification::Center => HAlign::Center,
        TextJustification::Right => HAlign::Right,
    }
}

fn width_of(items: &[PendingItem]) -> f32 {
    items.iter().map(|it| it.advance).sum()
}

fn units_of(items: &[PendingItem]) -> f32 {
    items.iter().map(|it| it.units).sum()
}

fn trim_trailing_spaces(items: &mut Vec<PendingItem>) {
    while items
        .last()
        .is_some_and(|it| matches!(it.kind, PendingKind::Glyph { code } if code == b' ' as u32))
    {
        items.pop();
    }
}

fn last_break(items: &[PendingItem]) -> Option<usize> {
    items
        .iter()
        .rposition(|it| it.break_after)
        .map(|index| index + 1)
}

fn is_cjk(ch: char) -> bool {
    crate::encoding::detect::is_cjk(ch)
}

/// Thêm [`ELLIPSIS_TEXT`] (`".."`, giống `TGetLimitLenEncodedString`) vào cuối dòng.
fn append_ellipsis(line: &mut LayoutLine, measurer: &dyn TextMeasurer, options: &LayoutOptions) {
    let dot = b'.' as u32;
    let dot_advance = measurer.advance(dot);
    let dot_count = ELLIPSIS_TEXT.chars().count() as f32;
    let ellipsis_width = dot_advance * dot_count;

    if let Some(max_width) = options.max_width {
        while !line.glyphs.is_empty() && line.width + ellipsis_width > max_width + EPS {
            if let Some(removed) = line.glyphs.pop() {
                let removed_advance = measurer.advance(removed.code);
                line.width -= removed_advance;
            }
        }
    }

    let span_index = line.glyphs.last().map_or(0, |g| g.span_index);
    let mut x = line.width;
    for _ in 0..ELLIPSIS_TEXT.chars().count() {
        line.glyphs.push(LaidOutGlyph {
            code: dot,
            x,
            y: line.y,
            span_index,
        });
        x += dot_advance;
    }
    line.width = x;
}
