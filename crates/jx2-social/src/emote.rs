use std::collections::BTreeMap;

use jx2_data::{decode_text_with, tcvn3_to_utf8, TextEncoding};

pub const EMOTION_ACTION_TABLE_PATH: &str = r"\settings\npcres\情绪互动动作表.txt";
pub const FACE_CATALOG_INI_PATH: &str = r"\ui\表情大全.ini";
pub const GESTURE_CATALOG_INI_PATH: &str = r"\ui\肢体动作大全.ini";
pub const CHAT_ACTION_INI_PATH: &str = r"\ui\聊天动作.ini";

/// Verified GBK PAK hashes in shipped `shiina.pak` / `update_c.pak` / `ui.pak` / `settings.pak`.
pub const EMOTION_ACTION_TABLE_HASH: u32 = 0x8445_3009;
pub const FACE_CATALOG_INI_HASH: u32 = 0x02a3_9b43;
pub const GESTURE_CATALOG_INI_HASH: u32 = 0x5f81_df5e;
pub const CHAT_ACTION_INI_HASH: u32 = 0xca5d_a844;

/// One row from `\settings\npcres\情绪互动动作表.txt` (TSV: ID, DescName, AniName, FrameMan1..2, FrameWoman1..2, Distance, LevelLimit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmotionActionEntry {
    pub id: u32,
    pub desc_name: String,
    pub ani_name: String,
    pub frame_man1: i32,
    pub frame_man2: i32,
    pub frame_woman1: i32,
    pub frame_woman2: i32,
    pub distance: i32,
    pub level_limit: u32,
}

/// One `[Face1]..[FaceN]` entry from `\ui\表情大全.ini` (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceEmoteEntry {
    pub index: u32,
    pub tip: String,
    pub text: String,
    pub spr: String,
    /// Raw trimmed GBK bytes from `Spr=` for PAK hashing (`jx2_vfs::hash_bytes`) in `TASK-15-42-02`.
    pub spr_raw: Vec<u8>,
}

/// One `[Button0]..[ButtonN-1]` entry from `\ui\肢体动作大全.ini` (0-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GestureButtonEntry {
    pub button_index: u32,
    pub action_index: u32,
    pub tip: String,
    pub spr: String,
    /// Raw trimmed GBK bytes from `Spr=` for PAK hashing (`jx2_vfs::hash_bytes`) in `TASK-15-42-02`.
    pub spr_raw: Vec<u8>,
    pub need_other: bool,
}

/// One `i_Name`/`i_String`/`i_StringOnlyMe`/`i_Command` entry from `[Menu]` or `[Phrase]` in `\ui\聊天动作.ini`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatActionEntry {
    pub index: u32,
    pub name: String,
    pub text_with_target: String,
    pub text_only_me: String,
    pub command: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmoteCatalog {
    pub emotion_actions: Vec<EmotionActionEntry>,
    pub faces: Vec<FaceEmoteEntry>,
    pub gestures: Vec<GestureButtonEntry>,
    pub menu_actions: Vec<ChatActionEntry>,
    pub phrase_actions: Vec<ChatActionEntry>,
    pub my_name_color: String,
    pub target_color: String,
}

fn decode_gbk_or_utf8(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .unwrap_or_else(|_| decode_text_with(bytes, TextEncoding::Gbk))
}

fn raw_ini_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|&b| b == b'\n').filter_map(|raw| {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw).trim_ascii();
        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
            None
        } else {
            Some(line)
        }
    })
}

fn section_header(line: &[u8]) -> Option<&[u8]> {
    if !line.starts_with(b"[") {
        return None;
    }
    let close = line.iter().position(|&b| b == b']')?;
    Some(line[1..close].trim_ascii())
}

fn split_key_value(line: &[u8]) -> Option<(&[u8], &[u8])> {
    let eq = line.iter().position(|&b| b == b'=')?;
    let key = line[..eq].trim_ascii();
    if key.is_empty() {
        return None;
    }
    Some((key, line[eq + 1..].trim_ascii()))
}

fn parse_indexed_section(header: &[u8], prefix: &str, min_index: u32) -> Option<u32> {
    let name = std::str::from_utf8(header).ok()?;
    let idx = name.strip_prefix(prefix)?.trim().parse::<u32>().ok()?;
    (idx >= min_index).then_some(idx)
}

impl EmoteCatalog {
    #[must_use]
    pub fn parse_emotion_actions(bytes: &[u8]) -> Vec<EmotionActionEntry> {
        let mut out = Vec::new();
        for raw in bytes.split(|&b| b == b'\n') {
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let decoded = decode_gbk_or_utf8(raw);
            let trimmed = decoded.trim();
            if trimmed.is_empty() || trimmed.starts_with("ID\t") {
                continue;
            }
            let cols: Vec<&str> = trimmed.split('\t').collect();
            if cols.len() < 3 {
                continue;
            }
            let Ok(id) = cols[0].trim().parse::<u32>() else {
                continue;
            };
            let i32_col = |idx: usize| -> i32 {
                cols.get(idx)
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
            };
            let u32_col = |idx: usize| -> u32 {
                cols.get(idx)
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .unwrap_or(0)
            };
            out.push(EmotionActionEntry {
                id,
                desc_name: cols[1].trim().to_owned(),
                ani_name: cols[2].trim().to_owned(),
                frame_man1: i32_col(3),
                frame_man2: i32_col(4),
                frame_woman1: i32_col(5),
                frame_woman2: i32_col(6),
                distance: i32_col(7),
                level_limit: u32_col(8),
            });
        }
        out
    }

    #[must_use]
    pub fn parse_faces(bytes: &[u8]) -> Vec<FaceEmoteEntry> {
        let mut faces: BTreeMap<u32, FaceEmoteEntry> = BTreeMap::new();
        let mut current: Option<FaceEmoteEntry> = None;

        for line in raw_ini_lines(bytes) {
            if let Some(header) = section_header(line) {
                if let Some(entry) = current.take() {
                    faces.insert(entry.index, entry);
                }
                if let Some(index) = parse_indexed_section(header, "Face", 1) {
                    current = Some(FaceEmoteEntry {
                        index,
                        tip: String::new(),
                        text: String::new(),
                        spr: String::new(),
                        spr_raw: Vec::new(),
                    });
                }
                continue;
            }
            let Some(entry) = current.as_mut() else {
                continue;
            };
            let Some((key, val)) = split_key_value(line) else {
                continue;
            };
            match key {
                b"Tip" => entry.tip = tcvn3_to_utf8(val),
                b"Text" => entry.text = tcvn3_to_utf8(val),
                b"Spr" => {
                    entry.spr_raw = val.to_vec();
                    entry.spr = decode_gbk_or_utf8(val);
                }
                _ => {}
            }
        }
        if let Some(entry) = current.take() {
            faces.insert(entry.index, entry);
        }
        faces.into_values().collect()
    }

    #[must_use]
    pub fn parse_gestures(bytes: &[u8]) -> Vec<GestureButtonEntry> {
        struct PendingGesture {
            entry: GestureButtonEntry,
            has_index: bool,
        }

        let mut gestures: BTreeMap<u32, GestureButtonEntry> = BTreeMap::new();
        let mut current: Option<PendingGesture> = None;

        fn flush_gesture(
            cur: &mut Option<PendingGesture>,
            out: &mut BTreeMap<u32, GestureButtonEntry>,
        ) {
            if let Some(pending) = cur.take() {
                if pending.has_index {
                    out.insert(pending.entry.button_index, pending.entry);
                }
            }
        }

        for line in raw_ini_lines(bytes) {
            if let Some(header) = section_header(line) {
                flush_gesture(&mut current, &mut gestures);
                if let Some(button_index) = parse_indexed_section(header, "Button", 0) {
                    current = Some(PendingGesture {
                        entry: GestureButtonEntry {
                            button_index,
                            action_index: 0,
                            tip: String::new(),
                            spr: String::new(),
                            spr_raw: Vec::new(),
                            need_other: false,
                        },
                        has_index: false,
                    });
                }
                continue;
            }
            let Some(pending) = current.as_mut() else {
                continue;
            };
            let Some((key, val)) = split_key_value(line) else {
                continue;
            };
            match key {
                b"$Tip" => pending.entry.tip = tcvn3_to_utf8(val),
                b"Index" => {
                    let parsed = std::str::from_utf8(val)
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok());
                    pending.has_index = parsed.is_some();
                    pending.entry.action_index = parsed.unwrap_or(0);
                }
                b"Spr" => {
                    pending.entry.spr_raw = val.to_vec();
                    pending.entry.spr = decode_gbk_or_utf8(val);
                }
                b"NeedOther" => pending.entry.need_other = val == b"1",
                _ => {}
            }
        }
        flush_gesture(&mut current, &mut gestures);
        gestures.into_values().collect()
    }

    #[must_use]
    pub fn parse_chat_actions(
        bytes: &[u8],
    ) -> (String, String, Vec<ChatActionEntry>, Vec<ChatActionEntry>) {
        let mut my_name_color = String::new();
        let mut target_color = String::new();
        let mut menu: BTreeMap<u32, ChatActionEntry> = BTreeMap::new();
        let mut phrase: BTreeMap<u32, ChatActionEntry> = BTreeMap::new();

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Section {
            Main,
            Menu,
            Phrase,
            Other,
        }
        let mut section = Section::Other;

        for line in raw_ini_lines(bytes) {
            if let Some(header) = section_header(line) {
                section = match header {
                    b"Main" => Section::Main,
                    b"Menu" => Section::Menu,
                    b"Phrase" => Section::Phrase,
                    _ => Section::Other,
                };
                continue;
            }
            let Some((key, val)) = split_key_value(line) else {
                continue;
            };
            match section {
                Section::Main => match key {
                    b"MyNameColor" => my_name_color = tcvn3_to_utf8(val),
                    b"TargetColor" => target_color = tcvn3_to_utf8(val),
                    _ => {}
                },
                Section::Menu | Section::Phrase => {
                    let Some(underscore) = key.iter().position(|&b| b == b'_') else {
                        continue;
                    };
                    let Ok(prefix) = std::str::from_utf8(&key[..underscore]) else {
                        continue;
                    };
                    let Ok(index) = prefix.parse::<u32>() else {
                        continue;
                    };
                    let suffix = &key[underscore + 1..];
                    if !matches!(suffix, b"Name" | b"String" | b"StringOnlyMe" | b"Command") {
                        continue;
                    }
                    let target_map = if section == Section::Menu {
                        &mut menu
                    } else {
                        &mut phrase
                    };
                    let entry = target_map.entry(index).or_insert_with(|| ChatActionEntry {
                        index,
                        ..ChatActionEntry::default()
                    });
                    match suffix {
                        b"Name" => entry.name = tcvn3_to_utf8(val),
                        b"String" => entry.text_with_target = tcvn3_to_utf8(val),
                        b"StringOnlyMe" => entry.text_only_me = tcvn3_to_utf8(val),
                        b"Command" => entry.command = tcvn3_to_utf8(val),
                        _ => {}
                    }
                }
                Section::Other => {}
            }
        }

        (
            my_name_color,
            target_color,
            menu.into_values().collect(),
            phrase.into_values().collect(),
        )
    }

    #[must_use]
    pub fn from_table_bytes(
        emotion_actions: Option<&[u8]>,
        faces: Option<&[u8]>,
        gestures: Option<&[u8]>,
        chat_actions: Option<&[u8]>,
    ) -> Self {
        let (my_name_color, target_color, menu_actions, phrase_actions) = chat_actions
            .map(Self::parse_chat_actions)
            .unwrap_or_default();
        Self {
            emotion_actions: emotion_actions
                .map(Self::parse_emotion_actions)
                .unwrap_or_default(),
            faces: faces.map(Self::parse_faces).unwrap_or_default(),
            gestures: gestures.map(Self::parse_gestures).unwrap_or_default(),
            menu_actions,
            phrase_actions,
            my_name_color,
            target_color,
        }
    }

    #[must_use]
    pub fn emotion_action(&self, id: u32) -> Option<&EmotionActionEntry> {
        self.emotion_actions.iter().find(|e| e.id == id)
    }

    #[must_use]
    pub fn face_by_text(&self, text: &str) -> Option<&FaceEmoteEntry> {
        self.faces.iter().find(|e| e.text == text)
    }
}
