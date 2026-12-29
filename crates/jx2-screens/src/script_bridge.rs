use jx2_app::input::{Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{AutomationConfig, GameSession};
use jx2_script::{ScriptHostCommand, ShortcutKey, ShortcutRuntime};
use jx2_vfs::Vfs;

/// Embedded fallback for `\Ui\autoexec.lua` when the VFS archive omits or fails to load it.
/// See `docs/evidence/shortcut-key-centre-and-esc.md` §2.
pub const DEFAULT_AUTOEXEC_LUA: &str = r#"
AddCommand("LButton", "", "Mouse_Action()")
AddCommand("RButton", "", "Mouse_Force1()")
AddCommand("Shift + LButton", "", "Mouse_Force0()")
AddCommand("Shift + RButton", "", "Mouse_Force1()")
AddCommand("Ctrl + LButton", "", "Mouse_Say()")
AddCommand("Ctrl + RButton", "", "Mouse_Menu()")
AddCommand("Alt + RButton", "", "Mouse_Emote_Menu()")

AddCommand("ESC", "", "Open([[system]])")
AddCommand("Tab", "", "Open([[map]])")
AddCommand("Enter", "", "Focus([[commandline]])")
AddCommand("Delete", "", "ClearMessage()")
AddCommand("PrintScreen", "", "PrintScreen()")
AddCommand("Insert", "", "SwitchPrivateMsgMode()")
AddCommand("Alt + Enter", "", "SwitchScreen()")
AddCommand("L", "", "HoldCursor()")

AddCommand("F1", "", "Open([[help]])")
AddCommand("", "Help", "Open([[help]])")
AddCommand("", "bz", "Open([[help]])")
AddCommand("F2", "", "Open([[options]])")
AddCommand("F3", "", "Open([[status]])")
AddCommand("F4", "", "Open([[items]])")
AddCommand("F5", "", "Open([[skills]])")
AddCommand("F6", "", "Open([[friend]])")
AddCommand("F7", "", "Switch([[showplayername]])")
AddCommand("F8", "", "Switch([[showplayerlife]])")
AddCommand("F9", "", "Switch([[pk]])")
AddCommand("Ctrl + H", "", "Switch([[pk]])")
AddCommand("F11", "", "Open([[tasknote]])")

AddCommand("P", "", "Open([[team]])")
AddCommand("", "team", "Open([[team]])")
AddCommand("", "dw", "Open([[team]])")

AddCommand("Q", "", "ShortcutSkill(0)")
AddCommand("W", "", "ShortcutSkill(1)")
AddCommand("E", "", "ShortcutSkill(2)")
AddCommand("A", "", "ShortcutSkill(3)")
AddCommand("S", "", "ShortcutSkill(4)")
AddCommand("D", "", "ShortcutSkill(5)")
AddCommand("Z", "", "ShortcutSkill(6)")
AddCommand("X", "", "ShortcutSkill(7)")
AddCommand("C", "", "ShortcutSkill(8)")

AddCommand("1", "", "ShortcutUseItem(0)")
AddCommand("2", "", "ShortcutUseItem(1)")
AddCommand("3", "", "ShortcutUseItem(2)")
AddCommand("4", "", "ShortcutUseItem(3)")
AddCommand("5", "", "ShortcutUseItem(4)")
AddCommand("6", "", "ShortcutUseItem(5)")
AddCommand("7", "", "ShortcutUseItem(6)")
AddCommand("8", "", "ShortcutUseItem(7)")

AddCommand("Shift + 1", "", "ShortcutUseItemByPage(0, 2)")
AddCommand("Shift + 2", "", "ShortcutUseItemByPage(1, 2)")
AddCommand("Shift + 3", "", "ShortcutUseItemByPage(2, 2)")
AddCommand("Shift + 4", "", "ShortcutUseItemByPage(3, 2)")
AddCommand("Shift + 5", "", "ShortcutUseItemByPage(4, 2)")
AddCommand("Shift + 6", "", "ShortcutUseItemByPage(5, 2)")
AddCommand("Shift + 7", "", "ShortcutUseItemByPage(6, 2)")
AddCommand("Shift + 8", "", "ShortcutUseItemByPage(7, 2)")

AddCommand("Ctrl + 1", "", "ShortcutUseItemByPage(0, 3)")
AddCommand("Ctrl + 2", "", "ShortcutUseItemByPage(1, 3)")
AddCommand("Ctrl + 3", "", "ShortcutUseItemByPage(2, 3)")
AddCommand("Ctrl + 4", "", "ShortcutUseItemByPage(3, 3)")
AddCommand("Ctrl + 5", "", "ShortcutUseItemByPage(4, 3)")
AddCommand("Ctrl + 6", "", "ShortcutUseItemByPage(5, 3)")
AddCommand("Ctrl + 7", "", "ShortcutUseItemByPage(6, 3)")
AddCommand("Ctrl + 8", "", "ShortcutUseItemByPage(7, 3)")

AddCommand("R", "", "Switch([[run]])")
AddCommand("M", "", "Switch([[horse]])")
AddCommand("V", "", "Switch([[sit]])")
AddCommand("T", "", "Switch([[trade]])")
AddCommand("O", "", "Switch([[trade]])")
AddCommand("F", "", "WeaponEffectActive()")
AddCommand("G", "", "Open([[WorldMap]])")
AddCommand("H", "", "Open([[SceneMap]])")
AddCommand("B", "", "Open('topscore')")
AddCommand("Shift + `", "", "ShowTopScore()")
AddCommand("J", "", "Open('meridian')")
AddCommand("K", "", "Open('3v3')")
AddCommand("Ctrl + K", "", "Open('XvxRank')")
AddCommand("Space", "", "PickNearest()")

AddCommand("Num2", "", "MoveTo(0, 0)")
AddCommand("Num1", "", "MoveTo(8, 0)")
AddCommand("Num4", "", "MoveTo(16, 0)")
AddCommand("Num7", "", "MoveTo(24, 0)")
AddCommand("Num8", "", "MoveTo(32, 0)")
AddCommand("Num9", "", "MoveTo(40, 0)")
AddCommand("Num6", "", "MoveTo(48, 0)")
AddCommand("Num3", "", "MoveTo(56, 0)")
AddCommand("Left", "", "TurnTo(0)")
AddCommand("Right", "", "TurnTo(1)")
AddCommand("=", "", "Zoom([[in]])")
AddCommand("-", "", "Zoom([[out]])")

AddCommand("Ctrl + .", "", "TravelChatTab(0)")
AddCommand("Ctrl + ,", "", "TravelChatTab(1)")
AddCommand("Alt + .", "", "TravelChannel(0)")
AddCommand("Alt + ,", "", "TravelChannel(1)")

AddCommand("Alt + 0", "", "SayPhrase(9)")
AddCommand("Alt + 1", "", "SayPhrase(0)")
AddCommand("Alt + 2", "", "SayPhrase(1)")
AddCommand("Alt + 3", "", "SayPhrase(2)")
AddCommand("Alt + 4", "", "SayPhrase(3)")
AddCommand("Alt + 5", "", "SayPhrase(4)")
AddCommand("Alt + 6", "", "SayPhrase(5)")
AddCommand("Alt + 7", "", "SayPhrase(6)")
AddCommand("Alt + 8", "", "SayPhrase(7)")
AddCommand("Alt + 9", "", "SayPhrase(8)")

AddCommand("Alt + X", "exit", "ExitGame()")
AddCommand("Alt + Q", "quit", "Exit()")

AddCommand("", "3d", "Set3D(1)")
AddCommand("", "2d", "Set3D(0)")
AddCommand("", "fullwindow", "SetFullWindow(1)")
AddCommand("", "window", "SetFullWindow(0)")

RegisterFunctionAlias("invite", "InviteTeam", 0)
RegisterFunctionAlias("yq", "InviteTeam", 0)
RegisterFunctionAlias("join", "JoinTeam", 0)
RegisterFunctionAlias("jr", "JoinTeam", 0)
RegisterFunctionAlias("create", "CreateTeam", 0)
RegisterFunctionAlias("zd", "CreateTeam", 0)
RegisterFunctionAlias("trade", "Trade", 0)
RegisterFunctionAlias("jy", "Trade", 0)
"#;

/// Canonical screen targets for `Open(target)` (`z_unpacked.exe` `0x008fbba0`, `0x0064b250`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenTarget {
    System,
    Options,
    StatusF3,
    ItemsF4,
    SkillsF5,
    LeftSkill,
    RightSkill,
    TaskNoteF11,
    TeamParty,
    GuildManager,
    WorldMap,
    RegionalMap,
    Enhance,
    Crafting,
    IbShop,
    Meridian,
    Fair,
    Charm,
    Momentum,
    PetBook,
    PetCompose,
    LeftPearl,
    ParadeItem,
    Collection,
    Friends,
    MasterPrentice,
    Mail,
    Battlefield,
    Arena,
    Bounty,
    Help,
    Alerts,
    Chat,
    Stall,
    Trade,
    Storage,
    GmConsole,
    NoopStub, // "Fairy", "neigua" (0x0064bfe7)
    Unsupported,
}

/// Canonical toggle targets for `Switch(target)` (`z_unpacked.exe` `0x008fbcb8`, `0x00641630`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchTarget {
    Run,
    Sit,
    Horse,
    Pk,
    TradeAutoReject,
    ShowPlayerName,
    ShowPlayerLife,
    ShowPlayerMana,
    ShowPlayerNumber,
    SwitchAssist,
    Combat,
    Unsupported, // unknown targets
}

const OPEN_TARGET_TABLE: &[(&str, OpenTarget)] = &[
    ("system", OpenTarget::System),
    ("options", OpenTarget::Options),
    ("status", OpenTarget::StatusF3),
    ("items", OpenTarget::ItemsF4),
    ("skills", OpenTarget::SkillsF5),
    ("leftskill", OpenTarget::LeftSkill),
    ("rightskill", OpenTarget::RightSkill),
    ("tasknote", OpenTarget::TaskNoteF11),
    ("task", OpenTarget::TaskNoteF11),
    ("team", OpenTarget::TeamParty),
    ("teaminfo", OpenTarget::TeamParty),
    ("tongmanager", OpenTarget::GuildManager),
    ("tong", OpenTarget::GuildManager),
    ("worldmap", OpenTarget::WorldMap),
    ("scenemap", OpenTarget::RegionalMap),
    ("map", OpenTarget::RegionalMap),
    ("enhance", OpenTarget::Enhance),
    ("itemenhance", OpenTarget::Enhance),
    ("enhance2", OpenTarget::Enhance),
    ("enhanceitem2", OpenTarget::Enhance),
    ("commonenhanceitem", OpenTarget::Enhance),
    ("equipevolution", OpenTarget::Enhance),
    ("equiprecycle", OpenTarget::Enhance),
    ("equrate", OpenTarget::Enhance),
    ("stoneepurate", OpenTarget::Enhance),
    ("stuffepurate", OpenTarget::Enhance),
    ("lingshi", OpenTarget::Enhance),
    ("ling_shi", OpenTarget::Enhance),
    ("beset", OpenTarget::Enhance),
    ("compose", OpenTarget::Crafting),
    ("crafting", OpenTarget::Crafting),
    ("lifeskill", OpenTarget::Crafting),
    ("lifeskillui", OpenTarget::Crafting),
    ("gather", OpenTarget::Crafting),
    ("newgather", OpenTarget::Crafting),
    ("bagua", OpenTarget::Crafting),
    ("swordcollector", OpenTarget::Crafting),
    ("siling", OpenTarget::Crafting),
    ("ibshop", OpenTarget::IbShop),
    ("ib", OpenTarget::IbShop),
    ("shop", OpenTarget::IbShop),
    ("newshop", OpenTarget::IbShop),
    ("treasure", OpenTarget::IbShop),
    ("gacha", OpenTarget::IbShop),
    ("luckybox", OpenTarget::IbShop),
    ("meridian", OpenTarget::Meridian),
    ("jingmai", OpenTarget::Meridian),
    ("bookpractice", OpenTarget::Meridian),
    ("bookcompose", OpenTarget::Meridian),
    ("miji", OpenTarget::Meridian),
    ("fair", OpenTarget::Fair),
    ("momentum", OpenTarget::Momentum),
    ("leftpearl", OpenTarget::LeftPearl),
    ("leftpearlbag", OpenTarget::LeftPearl),
    ("leftpearlfilter", OpenTarget::LeftPearl),
    ("pearl", OpenTarget::LeftPearl),
    ("paradeitem", OpenTarget::ParadeItem),
    ("parade", OpenTarget::ParadeItem),
    ("viewequip", OpenTarget::ParadeItem),
    ("equipinspect", OpenTarget::ParadeItem),
    ("charm", OpenTarget::Charm),
    ("collection", OpenTarget::Collection),
    ("collectionbook", OpenTarget::Collection),
    ("tujian", OpenTarget::Collection),
    ("illustrated", OpenTarget::Collection),
    ("seriesplate", OpenTarget::Collection),
    ("petbook", OpenTarget::PetBook),
    ("petcompose", OpenTarget::PetCompose),
    ("friends", OpenTarget::Friends),
    ("friend", OpenTarget::Friends),
    ("relation", OpenTarget::Friends),
    ("social", OpenTarget::Friends),
    ("masterprentice", OpenTarget::MasterPrentice),
    ("shitu", OpenTarget::MasterPrentice),
    ("tongcreate", OpenTarget::Friends),
    ("mail", OpenTarget::Mail),
    ("mailbox", OpenTarget::Mail),
    ("post", OpenTarget::Mail),
    ("battlefield", OpenTarget::Battlefield),
    ("battle", OpenTarget::Battlefield),
    ("topscore", OpenTarget::Battlefield),
    ("songjin", OpenTarget::Battlefield),
    ("wlzb", OpenTarget::Battlefield),
    ("chess", OpenTarget::Battlefield),
    ("pvp", OpenTarget::Battlefield),
    ("arena", OpenTarget::Arena),
    ("gest", OpenTarget::Arena),
    ("gestconvention", OpenTarget::Arena),
    ("rank", OpenTarget::Arena),
    ("biwu", OpenTarget::Arena),
    ("3v3", OpenTarget::Arena),
    ("xvxrank", OpenTarget::Arena),
    ("nvnhall", OpenTarget::Arena),
    ("nvnroom", OpenTarget::Arena),
    ("fightteam", OpenTarget::Arena),
    ("bounty", OpenTarget::Bounty),
    ("randomtask", OpenTarget::Bounty),
    ("tongtask", OpenTarget::Bounty),
    ("yunbiao", OpenTarget::Bounty),
    ("dailyguide", OpenTarget::Bounty),
    ("monthlygoals", OpenTarget::Bounty),
    ("newtaskinfo", OpenTarget::Bounty),
    ("taskface", OpenTarget::Bounty),
    ("taskcancel", OpenTarget::Bounty),
    ("diceweave", OpenTarget::Bounty), // 0x008fbba0[0x15] ("DiceWeave")
    ("help", OpenTarget::Help),
    ("helper", OpenTarget::Help),
    ("faq", OpenTarget::Help),
    ("newplayer", OpenTarget::Help),
    ("trusteeship", OpenTarget::Help),
    ("cdkey", OpenTarget::Help),
    ("activecode", OpenTarget::Help),
    ("equipguide", OpenTarget::Help),
    ("alerts", OpenTarget::Alerts),
    ("notice", OpenTarget::Alerts),
    ("countdown", OpenTarget::Alerts),
    ("antiaddiction", OpenTarget::Alerts),
    ("newsmessage", OpenTarget::Alerts),
    ("largemsg", OpenTarget::Alerts),
    ("sysnotice", OpenTarget::Alerts),
    ("pop", OpenTarget::Alerts),
    ("messagebox", OpenTarget::Alerts),
    ("chatroom", OpenTarget::Chat),
    ("chat", OpenTarget::Chat),
    ("stall", OpenTarget::Stall),
    ("playersale", OpenTarget::Stall),
    ("trade", OpenTarget::Trade),
    ("playertrade", OpenTarget::Trade),
    ("store", OpenTarget::Storage),
    ("storage", OpenTarget::Storage),
    ("storebox", OpenTarget::Storage),
    ("storebox2", OpenTarget::Storage),
    ("box", OpenTarget::Storage),
    ("jbzbox", OpenTarget::Storage),
    ("gm", OpenTarget::GmConsole),
    ("gmconsole", OpenTarget::GmConsole),
    ("fairy", OpenTarget::NoopStub),
    ("neigua", OpenTarget::NoopStub),
];

const SWITCH_TARGET_TABLE: &[(&str, SwitchTarget)] = &[
    ("run", SwitchTarget::Run),
    ("sit", SwitchTarget::Sit),
    ("horse", SwitchTarget::Horse),
    ("pk", SwitchTarget::Pk),
    ("trade", SwitchTarget::TradeAutoReject),
    ("showplayername", SwitchTarget::ShowPlayerName),
    ("showplayerlife", SwitchTarget::ShowPlayerLife),
    ("showplayermana", SwitchTarget::ShowPlayerMana),
    ("showplayernumber", SwitchTarget::ShowPlayerNumber),
    ("switch", SwitchTarget::SwitchAssist),
    ("combat", SwitchTarget::Combat),
];

/// Translates `(KeyCode, Modifiers)` to `KShortcutKeyCentre`'s packed `ShortcutKey` (`0x00644c25`).
/// See `docs/evidence/shortcut-key-centre-and-esc.md` §1.2.
pub fn key_event_to_shortcut(code: KeyCode, mods: Modifiers) -> Option<ShortcutKey> {
    if mods.super_key {
        return None;
    }

    let vk: u8 = match code {
        KeyCode::F1 => 0x70,
        KeyCode::F2 => 0x71,
        KeyCode::F3 => 0x72,
        KeyCode::F4 => 0x73,
        KeyCode::F5 => 0x74,
        KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76,
        KeyCode::F8 => 0x77,
        KeyCode::F9 => 0x78,
        KeyCode::F10 => 0x79,
        KeyCode::F11 => 0x7A,
        KeyCode::F12 => 0x7B,

        KeyCode::KeyA => 0x41,
        KeyCode::KeyB => 0x42,
        KeyCode::KeyC => 0x43,
        KeyCode::KeyD => 0x44,
        KeyCode::KeyE => 0x45,
        KeyCode::KeyF => 0x46,
        KeyCode::KeyG => 0x47,
        KeyCode::KeyH => 0x48,
        KeyCode::KeyI => 0x49,
        KeyCode::KeyJ => 0x4A,
        KeyCode::KeyK => 0x4B,
        KeyCode::KeyL => 0x4C,
        KeyCode::KeyM => 0x4D,
        KeyCode::KeyN => 0x4E,
        KeyCode::KeyO => 0x4F,
        KeyCode::KeyP => 0x50,
        KeyCode::KeyQ => 0x51,
        KeyCode::KeyR => 0x52,
        KeyCode::KeyS => 0x53,
        KeyCode::KeyT => 0x54,
        KeyCode::KeyU => 0x55,
        KeyCode::KeyV => 0x56,
        KeyCode::KeyW => 0x57,
        KeyCode::KeyX => 0x58,
        KeyCode::KeyY => 0x59,
        KeyCode::KeyZ => 0x5A,

        KeyCode::Num0 => 0x30,
        KeyCode::Num1 => 0x31,
        KeyCode::Num2 => 0x32,
        KeyCode::Num3 => 0x33,
        KeyCode::Num4 => 0x34,
        KeyCode::Num5 => 0x35,
        KeyCode::Num6 => 0x36,
        KeyCode::Num7 => 0x37,
        KeyCode::Num8 => 0x38,
        KeyCode::Num9 => 0x39,

        KeyCode::Escape => 0x1B,
        KeyCode::Space => 0x20,
        KeyCode::Enter | KeyCode::NumpadEnter => 0x0D,
        KeyCode::Backspace => 0x08,
        KeyCode::Tab => 0x09,
        KeyCode::Insert => 0x2D,
        KeyCode::Delete => 0x2E,
        KeyCode::Home => 0x24,
        KeyCode::End => 0x23,
        KeyCode::PageUp => 0x21,
        KeyCode::PageDown => 0x22,
        KeyCode::ArrowLeft => 0x25,
        KeyCode::ArrowUp => 0x26,
        KeyCode::ArrowRight => 0x27,
        KeyCode::ArrowDown => 0x28,

        KeyCode::Numpad0 => 0x60,
        KeyCode::Numpad1 => 0x61,
        KeyCode::Numpad2 => 0x62,
        KeyCode::Numpad3 => 0x63,
        KeyCode::Numpad4 => 0x64,
        KeyCode::Numpad5 => 0x65,
        KeyCode::Numpad6 => 0x66,
        KeyCode::Numpad7 => 0x67,
        KeyCode::Numpad8 => 0x68,
        KeyCode::Numpad9 => 0x69,
        KeyCode::NumpadMultiply => 0x6A,
        KeyCode::NumpadAdd => 0x6B,
        KeyCode::NumpadSubtract => 0x6D,
        KeyCode::NumpadDivide => 0x6F,

        KeyCode::Semicolon => 0xBA,
        KeyCode::Equal => 0xBB,
        KeyCode::Comma => 0xBC,
        KeyCode::Minus => 0xBD,
        KeyCode::Period => 0xBE,
        KeyCode::Slash => 0xBF,
        KeyCode::Backquote => 0xC0,

        KeyCode::PrintScreen => 0x2C,
        KeyCode::NumpadDecimal => 0x6E,
        KeyCode::F13 => 0x7C,
        KeyCode::F14 => 0x7D,
        KeyCode::F15 => 0x7E,
        KeyCode::F16 => 0x7F,
        KeyCode::F17 => 0x80,
        KeyCode::F18 => 0x81,
        KeyCode::F19 => 0x82,
        KeyCode::F20 => 0x83,
        KeyCode::F21 => 0x84,
        KeyCode::F22 => 0x85,
        KeyCode::F23 => 0x86,
        KeyCode::F24 => 0x87,
        KeyCode::BracketLeft => 0xDB,
        KeyCode::Backslash => 0xDC,
        KeyCode::BracketRight => 0xDD,
        KeyCode::Quote => 0xDE,

        KeyCode::ShiftLeft
        | KeyCode::ShiftRight
        | KeyCode::ControlLeft
        | KeyCode::ControlRight
        | KeyCode::AltLeft
        | KeyCode::AltRight
        | KeyCode::SuperLeft
        | KeyCode::SuperRight
        | KeyCode::Other(_) => return None,
    };

    let mut mod_bits = 0u32;
    if mods.shift {
        mod_bits |= ShortcutKey::MOD_SHIFT as u32;
    }
    if mods.control {
        mod_bits |= ShortcutKey::MOD_CTRL as u32;
    }
    if mods.alt {
        mod_bits |= ShortcutKey::MOD_ALT as u32;
    }

    Some(ShortcutKey((mod_bits << 16) | (vk as u32)))
}

/// Translates `(MouseButton, Modifiers)` to `KShortcutKeyCentre`'s packed `ShortcutKey` (`0x008fc080`).
/// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §6.
pub fn mouse_event_to_shortcut(button: MouseButton, mods: Modifiers) -> Option<ShortcutKey> {
    if mods.super_key {
        return None;
    }
    let vk: u8 = match button {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x04,
        _ => return None,
    };
    let mut mod_bits = 0u32;
    if mods.shift {
        mod_bits |= ShortcutKey::MOD_SHIFT as u32;
    }
    if mods.control {
        mod_bits |= ShortcutKey::MOD_CTRL as u32;
    }
    if mods.alt {
        mod_bits |= ShortcutKey::MOD_ALT as u32;
    }
    Some(ShortcutKey((mod_bits << 16) | (vk as u32)))
}

/// Classifies `Open(target)` string targets case-insensitively (`0x008fbba0`).
pub fn classify_open_target(target: &str) -> OpenTarget {
    OPEN_TARGET_TABLE
        .iter()
        .find(|&&(name, _)| name.eq_ignore_ascii_case(target))
        .map_or(OpenTarget::Unsupported, |&(_, variant)| variant)
}

/// Classifies `Switch(target)` string targets case-insensitively (`0x008fbcb8`).
pub fn classify_switch_target(target: &str) -> SwitchTarget {
    SWITCH_TARGET_TABLE
        .iter()
        .find(|&&(name, _)| name.eq_ignore_ascii_case(target))
        .map_or(SwitchTarget::Unsupported, |&(_, variant)| variant)
}

/// Rich-text link payload emitted by `jx2_ui::widgets::rich_text::link_target_script`.
/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §4.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RichTextLinkCommand {
    OpenTarget(String),
    ActionPoint {
        npc_name: String,
        action: String,
    },
    InspectItem {
        genre: u8,
        detail: u8,
        particular: u16,
    },
}

/// Parses a rich-text link payload before Lua evaluation.
#[must_use]
pub fn parse_rich_text_link_script(script: &str) -> Option<RichTextLinkCommand> {
    let trimmed = script.trim();
    if let Some(inner) = trimmed
        .strip_prefix("Open([[")
        .and_then(|s| s.strip_suffix("]])"))
    {
        if inner.contains("]]") || inner.ends_with(']') {
            return None;
        }
        let target = inner.trim();
        return (!target.is_empty()).then(|| RichTextLinkCommand::OpenTarget(target.to_owned()));
    }
    if let Some(inner) = trimmed
        .strip_prefix("ActionPoint('")
        .and_then(|s| s.strip_suffix("')"))
    {
        let mut escaped = false;
        for ch in inner.chars() {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '\'' {
                return None;
            }
        }
        if escaped {
            return None;
        }
        let (npc, action) = match inner.split_once(',') {
            Some((name, kind)) => (name.trim(), kind.trim()),
            None => (inner.trim(), ""),
        };
        return (!npc.is_empty()).then(|| RichTextLinkCommand::ActionPoint {
            npc_name: npc.to_owned(),
            action: action.to_owned(),
        });
    }
    if let Some(inner) = trimmed
        .strip_prefix("InspectItem(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut parts = inner.split(',').map(str::trim);
        let genre = parts.next()?.parse::<u8>().ok()?;
        let detail = parts.next()?.parse::<u8>().ok()?;
        let particular = parts.next()?.parse::<u16>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        return Some(RichTextLinkCommand::InspectItem {
            genre,
            detail,
            particular,
        });
    }
    None
}

/// Result of evaluating a submitted chat line against local `/auto` and `KShortcutKeyCentre` commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlashCommandOutcome {
    /// Local command handled (`commands` should be applied to `ScreenHost`; `banner` sets `chat_ui.status_banner`).
    Handled {
        commands: Vec<ScriptHostCommand>,
        banner: Option<String>,
    },
    /// Not a local command or alias — fall through to `/Target message` whisper parsing.
    FallthroughToChat,
}

const AUTO_USAGE_BANNER: &str =
    "Usage: /auto hp <0..99> | /auto mp <0..99> | /auto target on|off | /auto buff <skill_id|off> | /auto pickup on|off | /auto off";

fn handle_auto_command(parts: &[&str], cfg: &mut AutomationConfig) -> String {
    let refresh_enabled = |cfg: &AutomationConfig| {
        cfg.hp_threshold_pct > 0
            || cfg.mp_threshold_pct > 0
            || cfg.auto_target_hostile
            || (cfg.auto_buff_enabled && cfg.auto_buff_skill_id > 0)
            || cfg.auto_pickup_enabled
    };

    match parts {
        [_, sub] if sub.eq_ignore_ascii_case("off") => {
            cfg.enabled = false;
            cfg.hp_threshold_pct = 0;
            cfg.mp_threshold_pct = 0;
            cfg.auto_target_hostile = false;
            cfg.auto_buff_enabled = false;
            cfg.auto_buff_skill_id = 0;
            cfg.auto_pickup_enabled = false;
            "Auto QoL disabled".to_owned()
        }
        [_, sub, val] if sub.eq_ignore_ascii_case("hp") => match val.parse::<u8>() {
            Ok(n) if n <= 99 => {
                cfg.hp_threshold_pct = n;
                cfg.enabled = refresh_enabled(cfg);
                if n == 0 {
                    "Auto HP disabled".to_owned()
                } else {
                    format!("Auto HP set to {n}%")
                }
            }
            _ => AUTO_USAGE_BANNER.to_owned(),
        },
        [_, sub, val] if sub.eq_ignore_ascii_case("mp") => match val.parse::<u8>() {
            Ok(n) if n <= 99 => {
                cfg.mp_threshold_pct = n;
                cfg.enabled = refresh_enabled(cfg);
                if n == 0 {
                    "Auto MP disabled".to_owned()
                } else {
                    format!("Auto MP set to {n}%")
                }
            }
            _ => AUTO_USAGE_BANNER.to_owned(),
        },
        [_, sub, val] if sub.eq_ignore_ascii_case("target") => {
            if val.eq_ignore_ascii_case("on") {
                cfg.auto_target_hostile = true;
                cfg.enabled = refresh_enabled(cfg);
                "Auto target enabled".to_owned()
            } else if val.eq_ignore_ascii_case("off") {
                cfg.auto_target_hostile = false;
                cfg.enabled = refresh_enabled(cfg);
                "Auto target disabled".to_owned()
            } else {
                AUTO_USAGE_BANNER.to_owned()
            }
        }
        [_, sub, val] if sub.eq_ignore_ascii_case("buff") => {
            if val.eq_ignore_ascii_case("off") || val.parse::<u16>() == Ok(0) {
                cfg.auto_buff_enabled = false;
                cfg.auto_buff_skill_id = 0;
                cfg.enabled = refresh_enabled(cfg);
                "Auto buff disabled".to_owned()
            } else if let Ok(skill_id) = val.parse::<u16>() {
                cfg.auto_buff_enabled = true;
                cfg.auto_buff_skill_id = skill_id;
                cfg.enabled = refresh_enabled(cfg);
                format!("Auto buff set to skill {skill_id}")
            } else {
                AUTO_USAGE_BANNER.to_owned()
            }
        }
        [_, sub, val] if sub.eq_ignore_ascii_case("pickup") => {
            if val.eq_ignore_ascii_case("on") {
                cfg.auto_pickup_enabled = true;
                cfg.enabled = refresh_enabled(cfg);
                "Auto pickup enabled".to_owned()
            } else if val.eq_ignore_ascii_case("off") {
                cfg.auto_pickup_enabled = false;
                cfg.enabled = refresh_enabled(cfg);
                "Auto pickup disabled".to_owned()
            } else {
                AUTO_USAGE_BANNER.to_owned()
            }
        }
        _ => AUTO_USAGE_BANNER.to_owned(),
    }
}

/// Evaluates leading `/` chat input (`0x0075afc0 -> 0x00647020`) before whisper parsing.
/// Handles local `/auto` QoL commands and `ShortcutRuntime::exec_slash_command`.
pub fn try_handle_slash_or_auto_command(
    raw_text: &str,
    shortcuts: &mut ShortcutRuntime,
    session: &mut GameSession,
) -> SlashCommandOutcome {
    let trimmed = raw_text.trim();
    if !trimmed.starts_with('/') {
        return SlashCommandOutcome::FallthroughToChat;
    }

    let normalized = trimmed[1..].replace('\u{3000}', " ");
    let after_slash = normalized.trim();
    let parts: Vec<&str> = after_slash.split_ascii_whitespace().collect();
    if parts
        .first()
        .is_some_and(|p| p.eq_ignore_ascii_case("auto"))
    {
        let banner = handle_auto_command(&parts, session.automation_config_mut());
        return SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some(banner),
        };
    }

    match shortcuts.exec_slash_command(after_slash) {
        Ok(Some(commands)) => SlashCommandOutcome::Handled {
            commands,
            banner: None,
        },
        Ok(None) => SlashCommandOutcome::FallthroughToChat,
        Err(err) => SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some(format!("Script error: {err}")),
        },
    }
}

/// Initializes a world `ShortcutRuntime` from `\Ui\autoexec.lua` in `vfs`,
/// falling back to `DEFAULT_AUTOEXEC_LUA` when missing or failing to load.
pub fn init_world_shortcuts(vfs: &Vfs) -> ShortcutRuntime {
    let mut runtime = ShortcutRuntime::new().expect("ShortcutRuntime::new should initialize");
    if let Err(err) = runtime.load_autoexec_from_vfs(vfs) {
        tracing::debug!(
            error = %err,
            "failed to load \\Ui\\autoexec.lua from VFS; falling back to DEFAULT_AUTOEXEC_LUA"
        );
        if let Err(fallback_err) = runtime.load_autoexec_bytes(DEFAULT_AUTOEXEC_LUA.as_bytes()) {
            tracing::warn!(error = %fallback_err, "embedded DEFAULT_AUTOEXEC_LUA failed");
        }
    }
    runtime
}

/// Initializes a world `ShortcutRuntime` with a bound `Arc<Vfs>` so `TabFile_*`, `IniFile_*`,
/// and `Include` execute against live PAKs. See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §3.
pub fn init_world_shortcuts_with_vfs(vfs: &std::sync::Arc<Vfs>) -> ShortcutRuntime {
    let mut runtime = ShortcutRuntime::new().expect("ShortcutRuntime::new should initialize");
    runtime.bind_vfs(std::sync::Arc::clone(vfs));
    if let Err(err) = runtime.load_autoexec_from_vfs(vfs.as_ref()) {
        tracing::debug!(
            error = %err,
            "failed to load \\Ui\\autoexec.lua from VFS; falling back to DEFAULT_AUTOEXEC_LUA"
        );
        if let Err(fallback_err) = runtime.load_autoexec_bytes(DEFAULT_AUTOEXEC_LUA.as_bytes()) {
            tracing::warn!(error = %fallback_err, "embedded DEFAULT_AUTOEXEC_LUA failed");
        }
    }
    runtime
}
