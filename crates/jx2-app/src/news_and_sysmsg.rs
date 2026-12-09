use std::collections::{BTreeMap, VecDeque};

// See docs/evidence/chat-commands-itemlinks-and-news.md §4–§5.
pub const STRING_RESOURCE_VPATH: &str = "\\settings\\string_resource.txt";
pub const NEWS_SHOW_DURATION_MS: u64 = 10_000;
pub const NEWS_SCROLL_INTERVAL_MS: u64 = 250;
pub const NEWS_QUEUE_CAPACITY: usize = 16;

/// Strips `<color>`, `<color=...>`, and `</color>` tags case-insensitively.
#[must_use]
pub fn strip_color_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with('<') {
            if rest
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("</color>"))
            {
                i += 8;
                continue;
            }
            if rest
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("<color>"))
            {
                i += 7;
                continue;
            }
            if rest
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("<color="))
            {
                if let Some(close_rel) = rest[7..].find('>') {
                    i += 7 + close_rel + 1;
                    continue;
                }
            }
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Substitutes `%s`/`%d` in order (missing args become empty); stand-in for `sprintf` at `0x004bfa00`/`0x004bfb50`.
#[must_use]
pub fn format_sysmsg(template: &str, args: &[&str]) -> String {
    let (mut args, mut out) = (args.iter(), String::new());
    for (i, part) in template.replace("%d", "%s").split("%s").enumerate() {
        if i > 0 {
            out.push_str(args.next().copied().unwrap_or(""));
        }
        out.push_str(part);
    }
    out
}

/// Client system-message string table loaded from `\settings\string_resource.txt`.
#[derive(Debug, Clone, Default)]
pub struct StringResourceTable {
    entries: BTreeMap<u16, String>,
}

impl StringResourceTable {
    #[must_use]
    pub fn from_tsv_bytes(tcvn3_bytes: &[u8]) -> Self {
        let utf8 = jx2_data::tcvn3_to_utf8(tcvn3_bytes);
        let mut entries = BTreeMap::new();
        for raw_line in utf8.split('\n') {
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            let mut cols = line.split('\t');
            let Some(id_col) = cols.next() else {
                continue;
            };
            let Some(_max_col) = cols.next() else {
                continue;
            };
            let Some(text_col) = cols.next() else {
                continue;
            };
            let Ok(msg_id) = id_col.trim().parse::<u16>() else {
                continue;
            };
            let cleaned = text_col.replace('\0', "");
            if cleaned.is_empty() {
                continue;
            }
            entries.insert(msg_id, cleaned);
        }
        Self { entries }
    }

    pub fn from_vfs_optional(vfs: &jx2_vfs::Vfs) -> Self {
        match vfs.read_file(STRING_RESOURCE_VPATH) {
            Ok(bytes) => Self::from_tsv_bytes(&bytes),
            Err(_) => Self::default(),
        }
    }

    #[must_use]
    pub fn get(&self, msg_id: u16) -> Option<&str> {
        self.entries.get(&msg_id).map(String::as_str)
    }
}

/// Read-only marquee view consumed by top-banner UI (`KUiNewsMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsMarqueeView {
    pub text: String,
    pub scroll_char_offset: usize,
    pub remaining_ms: u64,
}

/// Bounded queue and active-display timer for `S2C 0x28` news marquee (`msg_type == 2..=4`).
#[derive(Debug, Clone, Default)]
pub struct NewsMarqueeState {
    active: Option<(String, u64)>,
    queue: VecDeque<String>,
}

impl NewsMarqueeState {
    pub fn push(&mut self, text: impl Into<String>, now_ms: u64) {
        let cleaned = strip_color_tags(&text.into().replace('\0', ""));
        if cleaned.trim().is_empty() {
            return;
        }
        self.tick(now_ms);
        if self.active.is_none() {
            self.active = Some((cleaned, now_ms));
        } else if self.queue.len() < NEWS_QUEUE_CAPACITY {
            self.queue.push_back(cleaned);
        }
    }

    pub fn tick(&mut self, now_ms: u64) {
        if let Some((_, started_ms)) = self.active {
            if now_ms.saturating_sub(started_ms) >= NEWS_SHOW_DURATION_MS {
                self.active = self.queue.pop_front().map(|text| (text, now_ms));
            }
        }
    }

    #[must_use]
    pub fn view(&self, now_ms: u64) -> Option<NewsMarqueeView> {
        let (text, started_ms) = self.active.as_ref()?;
        let elapsed = now_ms.saturating_sub(*started_ms);
        if elapsed >= NEWS_SHOW_DURATION_MS {
            return None;
        }
        Some(NewsMarqueeView {
            text: text.clone(),
            scroll_char_offset: (elapsed / NEWS_SCROLL_INTERVAL_MS) as usize,
            remaining_ms: NEWS_SHOW_DURATION_MS - elapsed,
        })
    }

    pub fn reset(&mut self) {
        self.active = None;
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_color_tags_removes_case_insensitive_tags_and_preserves_other_tags() {
        let input = "<Color=Gold>Hello</COLOR> <color>world<COLOR=255,0,0>!</color> <item=0,1,2>[Sword]</item>";
        assert_eq!(
            strip_color_tags(input),
            "Hello world! <item=0,1,2>[Sword]</item>"
        );
        assert_eq!(strip_color_tags("<color=unclosed"), "<color=unclosed");
    }

    #[test]
    fn marquee_queue_capacity_and_expiry() {
        let mut marquee = NewsMarqueeState::default();
        marquee.push("<color=Gold>First</color>", 100);
        for i in 0..(NEWS_QUEUE_CAPACITY + 5) {
            marquee.push(format!("Queued {i}"), 100);
        }
        assert_eq!(
            marquee.view(350),
            Some(NewsMarqueeView {
                text: "First".to_string(),
                scroll_char_offset: 1,
                remaining_ms: 9_750,
            })
        );
        assert_eq!(marquee.view(10_100), None);
        marquee.tick(10_100);
        assert_eq!(
            marquee.view(10_100),
            Some(NewsMarqueeView {
                text: "Queued 0".to_string(),
                scroll_char_offset: 0,
                remaining_ms: 10_000,
            })
        );
        marquee.reset();
        assert_eq!(marquee.view(10_100), None);
    }
}
