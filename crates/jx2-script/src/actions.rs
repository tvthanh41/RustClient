/// Mouse binding kinds emitted by `Mouse_*` Lua functions in `KShortcutKeyCentre` (`0x008fbce8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBindingKind {
    Action,
    Force0,
    Force1,
    MoveTo,
    Menu,
    EmoteMenu,
    Say,
}

/// Typed host commands emitted by executing `0x008fbce8` `KShortcutKeyCentre` Lua bindings.
/// See `docs/evidence/shortcut-key-centre-and-esc.md` §2 and `docs/evidence/lua-vm-and-script-bindings.md` §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptHostCommand {
    OpenWindow {
        target: String,
        args: Vec<String>,
    },
    FocusCommandLine,
    SwitchToggle {
        target: String,
        mode: Option<i32>,
    },
    ShortcutSkill(u8),
    DirectShortcutSkill(u8),
    ShortcutUseItem(u8),
    ShortcutUseItemByPage {
        slot: u8,
        page: u8,
    },
    MouseAction(MouseBindingKind),
    PickNearest,
    MoveTo {
        dir64: u8,
        mode: i32,
    },
    TurnTo(u8),
    ZoomIn,
    ZoomOut,
    ClearMessage,
    PrintScreen,
    HoldCursor,
    SwitchPrivateMsgMode,
    TravelChatTab(i32),
    TravelChannel(i32),
    SayPhrase(u8),
    SayEmote {
        target: String,
        channel: String,
        emote_id: i32,
    },
    SocialAction {
        fn_name: String,
        target: Option<String>,
    },
    SwitchScreen,
    SetFullWindow(bool),
    Set3D(bool),
    WeaponEffectActive,
    ExitGame,
    ExitToLogin,
}
