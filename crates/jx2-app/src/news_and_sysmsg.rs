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

/// Side-effect classification for `S2C 0x28` (`S2cPlayerShowChat`) `msg_type 5..=8`
/// (`z_unpacked.exe 0x004e5390..0x004e547c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowChatSideEffect {
    /// `msg_type == 5`: legacy no-op jump target (`0x004e5452`).
    Noop,
    /// `msg_type == 6`: `PlayMusic(path, loop_flag)` (`flag1 != 0`, raw path).
    PlayMusic { path: String, loop_flag: bool },
    /// `msg_type == 7`: `PlaySound(path)` (raw path).
    PlaySound { path: String },
    /// `msg_type == 8`: `CoreDataChanged(0x8d, text, 0)` UI notice.
    CoreNoticeCdc8d { text: String },
}

/// Classifies `S2C 0x28` `msg_type 5..=8` into typed client side effects.
#[must_use]
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): route from GameSession::feed_network_frame S2C 0x28 5..=8
pub fn classify_show_chat_side_effect(
    msg_type: u8,
    flag1: u8,
    raw_msg: &str,
) -> Option<ShowChatSideEffect> {
    let raw_cstr = raw_msg.split('\0').next().unwrap_or("");
    match msg_type {
        5 => Some(ShowChatSideEffect::Noop),
        6 => Some(ShowChatSideEffect::PlayMusic {
            path: raw_cstr.to_string(),
            loop_flag: flag1 != 0,
        }),
        7 => Some(ShowChatSideEffect::PlaySound {
            path: raw_cstr.to_string(),
        }),
        8 => Some(ShowChatSideEffect::CoreNoticeCdc8d {
            text: strip_color_tags(raw_cstr),
        }),
        _ => None,
    }
}

/// Classified client action decoded from `S2C 0x7a` (`S2cDoScript`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoScriptAction {
    OpenEquipShop { shop_id: u32, title: String },
    OpenWindow { target: String },
    CloseWindow { target: String },
    PlaySound { sound_id: String },
    SystemMessage { text: String },
    RunScript { script: String },
}

fn extract_single_call_arg(trimmed: &str, fn_name: &str) -> Option<String> {
    let prefix = trimmed.get(..fn_name.len())?;
    if !prefix.eq_ignore_ascii_case(fn_name) {
        return None;
    }
    let rest = trimmed[fn_name.len()..].trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?.trim();
    if let Some(s) = inner.strip_prefix("[[").and_then(|v| v.strip_suffix("]]")) {
        return Some(s.to_string());
    }
    if let Some(s) = inner.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return Some(s.to_string());
    }
    if let Some(s) = inner.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return Some(s.to_string());
    }
    (!inner.is_empty()).then(|| inner.to_string())
}

/// Parses `S2C 0x7a DoScript` Lua command payloads into typed host actions.
#[must_use]
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): dispatch non-EquipShop actions from GameSession::feed_network_frame
pub fn parse_do_script_command(script: &str) -> Option<DoScriptAction> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((shop_id, title)) = crate::shop::parse_equip_shop_open_script(trimmed) {
        return Some(DoScriptAction::OpenEquipShop { shop_id, title });
    }
    let no_semi = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if let Some(target) = extract_single_call_arg(no_semi, "Open")
        .or_else(|| extract_single_call_arg(no_semi, "OpenWindow"))
    {
        return Some(DoScriptAction::OpenWindow { target });
    }
    if let Some(target) = extract_single_call_arg(no_semi, "Close")
        .or_else(|| extract_single_call_arg(no_semi, "CloseWindow"))
    {
        return Some(DoScriptAction::CloseWindow { target });
    }
    if let Some(sound_id) = extract_single_call_arg(no_semi, "PlaySound")
        .or_else(|| extract_single_call_arg(no_semi, "PlayMusic"))
    {
        return Some(DoScriptAction::PlaySound { sound_id });
    }
    if let Some(text) = extract_single_call_arg(no_semi, "SystemMessage")
        .or_else(|| extract_single_call_arg(no_semi, "Msg2Player"))
        .or_else(|| extract_single_call_arg(no_semi, "AddLocalNews"))
    {
        return Some(DoScriptAction::SystemMessage { text });
    }
    Some(DoScriptAction::RunScript {
        script: trimmed.to_string(),
    })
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

    #[test]
    fn show_chat_side_effect_classifies_types_5_to_8() {
        assert_eq!(
            classify_show_chat_side_effect(5, 0, "ignored"),
            Some(ShowChatSideEffect::Noop)
        );
        assert_eq!(
            classify_show_chat_side_effect(6, 1, "\\music\\<color>bgm.mp3\0"),
            Some(ShowChatSideEffect::PlayMusic {
                path: r"\music\<color>bgm.mp3".to_string(),
                loop_flag: true,
            })
        );
        assert_eq!(
            classify_show_chat_side_effect(6, 0, "\\music\\once.mp3\0"),
            Some(ShowChatSideEffect::PlayMusic {
                path: r"\music\once.mp3".to_string(),
                loop_flag: false,
            })
        );
        assert_eq!(
            classify_show_chat_side_effect(7, 0, "\\sound\\<color>click.wav\0"),
            Some(ShowChatSideEffect::PlaySound {
                path: r"\sound\<color>click.wav".to_string(),
            })
        );
        assert_eq!(
            classify_show_chat_side_effect(8, 0, "<color=red>Alert</color>\0"),
            Some(ShowChatSideEffect::CoreNoticeCdc8d {
                text: "Alert".to_string(),
            })
        );
        assert_eq!(classify_show_chat_side_effect(1, 0, "say"), None);
    }

    #[test]
    fn parse_do_script_command_routes_equip_shop_open_close_sound_msg_and_fallback() {
        assert_eq!(
            parse_do_script_command(r#"Open("EquipShop", 42, "Badge Shop");"#),
            Some(DoScriptAction::OpenEquipShop {
                shop_id: 42,
                title: "Badge Shop".to_string(),
            })
        );
        assert_eq!(
            parse_do_script_command("Open([[tasknote]])"),
            Some(DoScriptAction::OpenWindow {
                target: "tasknote".to_string(),
            })
        );
        assert_eq!(
            parse_do_script_command("Close([[tasknote]]);"),
            Some(DoScriptAction::CloseWindow {
                target: "tasknote".to_string(),
            })
        );
        assert_eq!(
            parse_do_script_command(r#"PlaySound("12")"#),
            Some(DoScriptAction::PlaySound {
                sound_id: "12".to_string(),
            })
        );
        assert_eq!(
            parse_do_script_command(r#"Msg2Player("Quest updated")"#),
            Some(DoScriptAction::SystemMessage {
                text: "Quest updated".to_string(),
            })
        );
        assert_eq!(
            parse_do_script_command("CustomFunc(1, 2)"),
            Some(DoScriptAction::RunScript {
                script: "CustomFunc(1, 2)".to_string(),
            })
        );
        assert_eq!(parse_do_script_command("   "), None);
    }
}
