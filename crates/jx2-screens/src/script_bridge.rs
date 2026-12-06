use jx2_app::input::Modifiers;
use jx2_app::keycodes::KeyCode;
use jx2_script::{ShortcutKey, ShortcutRuntime};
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
    TaskNoteF11,
    TeamParty,
    GuildManager,
    WorldMap,
    RegionalMap,
    NoopStub, // "Fairy", "neigua" (0x0064bfe7)
    Unsupported,
}

/// Canonical toggle targets for `Switch(target)` (`z_unpacked.exe` `0x008fbcb8`, `0x00641630`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchTarget {
    Run,
    TradeAutoReject,
    ShowPlayerName,
    ShowPlayerLife,
    Unsupported, // sit, horse, pk, etc. (no wire sender yet)
}

const OPEN_TARGET_TABLE: &[(&str, OpenTarget)] = &[
    ("system", OpenTarget::System),
    ("options", OpenTarget::Options),
    ("status", OpenTarget::StatusF3),
    ("items", OpenTarget::ItemsF4),
    ("skills", OpenTarget::SkillsF5),
    ("tasknote", OpenTarget::TaskNoteF11),
    ("team", OpenTarget::TeamParty),
    ("tongmanager", OpenTarget::GuildManager),
    ("worldmap", OpenTarget::WorldMap),
    ("scenemap", OpenTarget::RegionalMap),
    ("map", OpenTarget::RegionalMap),
    ("fairy", OpenTarget::NoopStub),
    ("neigua", OpenTarget::NoopStub),
];

const SWITCH_TARGET_TABLE: &[(&str, SwitchTarget)] = &[
    ("run", SwitchTarget::Run),
    ("trade", SwitchTarget::TradeAutoReject),
    ("showplayername", SwitchTarget::ShowPlayerName),
    ("showplayerlife", SwitchTarget::ShowPlayerLife),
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

        KeyCode::ShiftLeft
        | KeyCode::ShiftRight
        | KeyCode::ControlLeft
        | KeyCode::ControlRight
        | KeyCode::AltLeft
        | KeyCode::AltRight
        | KeyCode::SuperLeft
        | KeyCode::SuperRight
        | KeyCode::BracketLeft
        | KeyCode::BracketRight
        | KeyCode::Backslash
        | KeyCode::Quote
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
