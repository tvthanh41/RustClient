//! Parser cho chuỗi rich-text dạng nguồn.

use super::palette::Rgba8;
use super::{
    is_known_tag, LinkTarget, ParseWarning, RichText, SpanKind, TagStats, TextContext, TextSpan,
    TextStyle, MAX_WARNINGS,
};

/// Một thẻ đã bóc tách.
struct Tag {
    closing: bool,
    name: String,
    raw_name: String,
    value: Option<String>,
    /// Chuỗi nguồn nguyên văn của thẻ (kể cả `<` `>`), dùng cho chính sách Literal.
    raw: String,
}

/// Phân tích chuỗi nguồn thành các span.
pub(crate) fn parse_source(src: &str, ctx: &TextContext) -> RichText {
    let mut builder = Builder::new(ctx);
    let mut index = 0usize;

    while index < src.len() {
        let rest = &src[index..];
        if rest.starts_with('<') {
            match parse_tag(src, index) {
                Ok((tag, next)) => {
                    builder.handle_tag(tag);
                    index = next;
                    continue;
                }
                Err(()) => {
                    builder.warn(ParseWarning::MalformedTag { at: index });
                    builder.push_char('<');
                    index += 1;
                    continue;
                }
            }
        }

        let ch = rest.chars().next().expect("chuỗi còn ký tự");
        builder.push_char(ch);
        index += ch.len_utf8();
    }

    builder.finish()
}

/// Bóc một thẻ tại `start` (trỏ vào `<`). Trả `(Tag, vị trí sau '>')`.
fn parse_tag(src: &str, start: usize) -> Result<(Tag, usize), ()> {
    let tail = src.get(start + 1..).ok_or(())?;
    let rel = tail.find('>').ok_or(())?;
    let body = &tail[..rel];
    if body.contains('<') || body.contains('>') {
        return Err(());
    }
    let next = start + 1 + rel + 1;

    let mut body = body.trim();
    if body.is_empty() {
        return Err(());
    }

    let closing = match body.strip_prefix('/') {
        Some(rest) => {
            body = rest.trim();
            true
        }
        None => false,
    };

    if let Some(rest) = body.strip_suffix('/') {
        body = rest.trim();
    }
    if body.is_empty() {
        return Err(());
    }

    let (name_part, value) = match body.split_once('=') {
        Some((name, value)) => (name.trim(), Some(value.trim().to_string())),
        None => (body, None),
    };

    if name_part.is_empty()
        || !name_part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(());
    }

    Ok((
        Tag {
            closing,
            name: name_part.to_ascii_lowercase(),
            raw_name: name_part.to_string(),
            value,
            raw: src[start..next].to_string(),
        },
        next,
    ))
}

struct Builder<'a> {
    ctx: &'a TextContext,
    spans: Vec<TextSpan>,
    warnings: Vec<ParseWarning>,
    warnings_truncated: bool,
    stats: TagStats,
    buffer: String,
    color_stack: Vec<Rgba8>,
    background_stack: Vec<Option<Rgba8>>,
    border: Option<Rgba8>,
    underlined: bool,
    kind: SpanKind,
    clickable: bool,
}

impl<'a> Builder<'a> {
    fn new(ctx: &'a TextContext) -> Self {
        Self {
            ctx,
            spans: Vec::new(),
            warnings: Vec::new(),
            warnings_truncated: false,
            stats: TagStats::default(),
            buffer: String::new(),
            color_stack: vec![ctx.default_color],
            background_stack: vec![ctx.default_background],
            border: None,
            underlined: false,
            kind: SpanKind::Text,
            clickable: false,
        }
    }

    fn style(&self) -> TextStyle {
        TextStyle {
            color: *self.color_stack.last().unwrap_or(&self.ctx.default_color),
            background: self.background_stack.last().copied().flatten(),
            border: self.border,
            underlined: self.underlined,
        }
    }

    fn warn(&mut self, warning: ParseWarning) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(warning);
        } else {
            self.warnings_truncated = true;
        }
    }

    fn push_char(&mut self, ch: char) {
        self.buffer.push(ch);
    }

    fn flush(&mut self) {
        if self.buffer.is_empty() {
            return;
        }
        self.spans.push(TextSpan {
            text: std::mem::take(&mut self.buffer),
            style: self.style(),
            kind: self.kind.clone(),
            clickable: self.clickable,
        });
    }

    fn push_special(&mut self, kind: SpanKind, text: String) {
        self.flush();
        self.spans.push(TextSpan {
            text,
            style: self.style(),
            kind,
            clickable: false,
        });
    }

    fn finish(mut self) -> RichText {
        self.flush();
        RichText {
            spans: self.spans,
            warnings: self.warnings,
            stats: self.stats,
            warnings_truncated: self.warnings_truncated,
        }
    }

    // Backwards-compatible stack resolves nested tooltip tags (`U-10-17-1`).
    // See docs/evidence/rich-text-typography-and-cjk-fallback.md §5.
    fn reset_color(&mut self) {
        if self.color_stack.len() > 1 {
            self.color_stack.pop();
        } else {
            self.color_stack.clear();
            self.color_stack.push(self.ctx.default_color);
        }
    }

    fn apply_named_color(&mut self, name: &str) {
        match self.ctx.palette.lookup(name) {
            Some(color) => self.color_stack.push(color),
            None => self.warn(ParseWarning::UnknownColor {
                name: name.to_string(),
            }),
        }
    }

    fn reset_background(&mut self) {
        if self.background_stack.len() > 1 {
            self.background_stack.pop();
        } else {
            self.background_stack.clear();
            self.background_stack.push(self.ctx.default_background);
        }
    }

    fn apply_background(&mut self, name: &str) {
        match self.ctx.palette.lookup(name) {
            Some(color) => self.background_stack.push(Some(color)),
            None => self.warn(ParseWarning::UnknownColor {
                name: name.to_string(),
            }),
        }
    }

    fn parse_border(&mut self, value: &str) {
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            self.warn(ParseWarning::InvalidValue {
                tag: "border".to_string(),
                value: value.to_string(),
            });
            return;
        }
        let rgb: Option<Vec<u8>> = parts.iter().map(|part| part.parse::<u8>().ok()).collect();
        match rgb.as_deref() {
            Some([r, g, b]) => self.border = Some(Rgba8::rgb(*r, *g, *b)),
            _ => self.warn(ParseWarning::InvalidValue {
                tag: "border".to_string(),
                value: value.to_string(),
            }),
        }
    }

    fn handle_tag(&mut self, tag: Tag) {
        if super::is_key_hint_tag(&tag.name) {
            self.stats.key_hint += 1;
            self.flush();
            // Nhãn phím được giữ làm text để layout cấp advance và renderer vẽ "key cap".
            let label = tag.raw_name;
            let mut style = self.style();
            style.background = self.ctx.key_hint.background.or(style.background);
            style.border = self.ctx.key_hint.border.or(style.border);
            self.spans.push(TextSpan {
                text: label.clone(),
                style,
                kind: SpanKind::KeyHint { label },
                clickable: false,
            });
            return;
        }

        if !is_known_tag(&tag.name) {
            self.stats.unknown += 1;
            let raw_name = tag.raw_name.clone();
            self.warn(ParseWarning::UnknownTag { tag: raw_name });
            // Bản gốc (`Shiina.dll` FUN_100e4080) chỉ hiểu enter/color/bclr/pic;
            // mọi thẻ khác được in nguyên văn — mặc định của crate cũng vậy.
            if matches!(
                self.ctx.unknown_tag_policy,
                crate::rich_text::UnknownTagPolicy::Literal
            ) {
                self.flush();
                self.buffer.push_str(&tag.raw);
            }
            return;
        }

        match tag.name.as_str() {
            "color" => {
                self.flush();
                if tag.closing
                    || tag
                        .value
                        .as_deref()
                        .is_none_or(|v| v.eq_ignore_ascii_case("restore"))
                {
                    self.stats.color_reset += 1;
                    self.reset_color();
                } else {
                    self.stats.color += 1;
                    if let Some(value) = tag.value {
                        self.apply_named_color(&value);
                    }
                }
            }
            "bclr" => {
                self.flush();
                if tag.closing || tag.value.is_none() {
                    self.stats.background_reset += 1;
                    self.reset_background();
                } else {
                    self.stats.background += 1;
                    if let Some(value) = tag.value {
                        self.apply_background(&value);
                    }
                }
            }
            "enter" => {
                self.stats.enter += 1;
                self.push_char('\n');
            }
            "sex" => {
                self.stats.sex += 1;
                let text = match self.ctx.sex {
                    super::Sex::Male => self.ctx.sex_text.male.clone(),
                    super::Sex::Female => self.ctx.sex_text.female.clone(),
                };
                self.push_special(SpanKind::SexAddress, text);
            }
            "actionpoint" => {
                self.flush();
                if tag.closing {
                    self.stats.action_point_end += 1;
                    self.kind = SpanKind::Text;
                    self.clickable = false;
                } else {
                    self.stats.action_point += 1;
                    let value = tag.value.unwrap_or_default();
                    let (name, kind) = match value.split_once(',') {
                        Some((name, kind)) => (name.trim().to_string(), kind.trim().to_string()),
                        None => {
                            self.warn(ParseWarning::MissingParameter {
                                tag: "actionpoint".to_string(),
                                parameter: "kind",
                            });
                            (value.trim().to_string(), String::new())
                        }
                    };
                    self.kind = SpanKind::Link {
                        target: LinkTarget::ActionPoint { name, kind },
                    };
                    self.clickable = true;
                }
            }
            "url" => {
                self.flush();
                if tag.closing {
                    self.stats.url_end += 1;
                    self.kind = SpanKind::Text;
                    self.clickable = false;
                    self.underlined = false;
                } else {
                    self.stats.url += 1;
                    let url = match tag.value {
                        Some(value) => value,
                        None => {
                            self.warn(ParseWarning::MissingParameter {
                                tag: "url".to_string(),
                                parameter: "url",
                            });
                            String::new()
                        }
                    };
                    self.kind = SpanKind::Link {
                        target: LinkTarget::Url { url },
                    };
                    self.clickable = true;
                    self.underlined = true;
                }
            }
            "border" => {
                self.flush();
                if tag.closing {
                    self.stats.border_end += 1;
                    self.border = None;
                } else {
                    self.stats.border += 1;
                    match tag.value {
                        Some(value) => self.parse_border(&value),
                        None => self.warn(ParseWarning::MissingParameter {
                            tag: "border".to_string(),
                            parameter: "rgb",
                        }),
                    }
                }
            }
            "item" => {
                self.flush();
                if tag.closing {
                    self.stats.item_end += 1;
                    self.kind = SpanKind::Text;
                    self.clickable = false;
                } else {
                    self.stats.item += 1;
                    let id = match tag.value {
                        Some(value) => value,
                        None => {
                            self.warn(ParseWarning::MissingParameter {
                                tag: "item".to_string(),
                                parameter: "id",
                            });
                            String::new()
                        }
                    };
                    self.kind = SpanKind::Link {
                        target: LinkTarget::Item { id },
                    };
                    self.clickable = true;
                }
            }
            "embedpic" | "pic" => {
                self.stats.embedpic += 1;
                let (index, invalid_value) = match tag.value.as_deref() {
                    Some(raw) => match raw.parse::<u16>() {
                        Ok(index) => (index, None),
                        Err(_) => (0, Some(raw.to_string())),
                    },
                    None => (0, None),
                };
                if tag.value.is_none() {
                    self.warn(ParseWarning::MissingParameter {
                        tag: tag.name.clone(),
                        parameter: "index",
                    });
                } else if let Some(value) = invalid_value {
                    self.warn(ParseWarning::InvalidValue {
                        tag: tag.name.clone(),
                        value,
                    });
                }
                self.push_special(SpanKind::EmbeddedPic { index }, String::new());
            }
            _ => unreachable!("is_known_tag đã lọc"),
        }
    }
}
