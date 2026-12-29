use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_screens::script_bridge::{
    classify_open_target, classify_switch_target, init_world_shortcuts,
    init_world_shortcuts_with_vfs, key_event_to_shortcut, mouse_event_to_shortcut,
    try_handle_slash_or_auto_command, OpenTarget, SlashCommandOutcome, SwitchTarget,
};
use jx2_script::{ScriptHostCommand, ShortcutKey, ShortcutRegistry};
use jx2_vfs::{FindFileMode, PakArchive, Vfs, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn item_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn mods(shift: bool, control: bool, alt: bool, super_key: bool) -> Modifiers {
    Modifiers {
        shift,
        control,
        alt,
        super_key,
    }
}

fn trigger(
    rt: &mut jx2_script::ShortcutRuntime,
    code: KeyCode,
    modifiers: Modifiers,
) -> Vec<ScriptHostCommand> {
    let key = key_event_to_shortcut(code, modifiers)
        .unwrap_or_else(|| panic!("expected shortcut key for {code:?}"));
    rt.trigger_key(key)
        .unwrap_or_else(|err| panic!("trigger_key failed for {code:?}: {err}"))
}

#[test]
fn key_event_to_shortcut_matches_registry_parse_key_and_rejects_modifiers_and_super() {
    let plain = Modifiers::default();
    let cases: &[(KeyCode, Modifiers, &str)] = &[
        (KeyCode::Escape, plain, "ESC"),
        (KeyCode::F3, plain, "F3"),
        (KeyCode::F4, plain, "F4"),
        (KeyCode::F5, plain, "F5"),
        (KeyCode::F11, plain, "F11"),
        (KeyCode::KeyP, plain, "P"),
        (KeyCode::KeyG, plain, "G"),
        (KeyCode::Space, plain, "Space"),
        (KeyCode::Tab, plain, "Tab"),
        (KeyCode::Enter, plain, "Enter"),
        (KeyCode::NumpadEnter, plain, "Enter"),
        (KeyCode::Num1, mods(true, false, false, false), "Shift + 1"),
        (KeyCode::Period, mods(false, true, false, false), "Ctrl + ."),
        (KeyCode::KeyX, mods(false, false, true, false), "Alt + X"),
        (
            KeyCode::Backquote,
            mods(true, false, false, false),
            "Shift + `",
        ),
        (
            KeyCode::NumpadAdd,
            mods(false, true, false, false),
            "Ctrl + Num+",
        ),
    ];

    for &(code, m, spec) in cases {
        let parsed = ShortcutRegistry::parse_key(spec)
            .unwrap_or_else(|| panic!("parse_key failed for {spec}"));
        assert_eq!(
            key_event_to_shortcut(code, m),
            Some(parsed),
            "mismatch for {code:?} + {m:?} ({spec})"
        );
    }

    for modifier_only in [
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ] {
        assert_eq!(key_event_to_shortcut(modifier_only, plain), None);
    }

    assert_eq!(
        key_event_to_shortcut(KeyCode::KeyP, mods(false, false, false, true)),
        None
    );
    assert_eq!(key_event_to_shortcut(KeyCode::Other(0), plain), None);
}

#[test]
fn key_and_mouse_event_to_shortcut_maps_legacy_vks_and_buttons() {
    let plain = Modifiers::default();

    let key_cases: &[(KeyCode, u8)] = &[
        (KeyCode::PrintScreen, 0x2C),
        (KeyCode::NumpadDecimal, 0x6E),
        (KeyCode::BracketLeft, 0xDB),
        (KeyCode::Backslash, 0xDC),
        (KeyCode::BracketRight, 0xDD),
        (KeyCode::Quote, 0xDE),
        (KeyCode::F13, 0x7C),
        (KeyCode::F14, 0x7D),
        (KeyCode::F15, 0x7E),
        (KeyCode::F16, 0x7F),
        (KeyCode::F17, 0x80),
        (KeyCode::F18, 0x81),
        (KeyCode::F19, 0x82),
        (KeyCode::F20, 0x83),
        (KeyCode::F21, 0x84),
        (KeyCode::F22, 0x85),
        (KeyCode::F23, 0x86),
        (KeyCode::F24, 0x87),
    ];
    for &(code, vk) in key_cases {
        assert_eq!(
            key_event_to_shortcut(code, plain),
            Some(ShortcutKey(u32::from(vk))),
            "plain VK mismatch for {code:?}"
        );
        assert_eq!(
            key_event_to_shortcut(code, mods(true, true, true, false)),
            Some(ShortcutKey(
                ((u32::from(
                    ShortcutKey::MOD_SHIFT | ShortcutKey::MOD_CTRL | ShortcutKey::MOD_ALT,
                )) << 16)
                    | u32::from(vk)
            )),
            "modified VK mismatch for {code:?}"
        );
        assert_eq!(
            key_event_to_shortcut(code, mods(false, false, false, true)),
            None,
            "super_key must reject {code:?}"
        );
    }

    assert_eq!(
        key_event_to_shortcut(KeyCode::BracketLeft, plain),
        ShortcutRegistry::parse_key("[").map(Some).unwrap_or(None)
    );
    assert_eq!(
        key_event_to_shortcut(KeyCode::NumpadDecimal, plain),
        ShortcutRegistry::parse_key("Num.")
            .map(Some)
            .unwrap_or(None)
    );

    let mouse_cases = [
        (MouseButton::Left, 0x01u32),
        (MouseButton::Right, 0x02u32),
        (MouseButton::Middle, 0x04u32),
    ];
    let mod_cases = [
        (mods(false, false, false, false), 0u32),
        (
            mods(true, false, false, false),
            u32::from(ShortcutKey::MOD_SHIFT),
        ),
        (
            mods(false, true, false, false),
            u32::from(ShortcutKey::MOD_CTRL),
        ),
        (
            mods(false, false, true, false),
            u32::from(ShortcutKey::MOD_ALT),
        ),
        (
            mods(true, true, true, false),
            u32::from(ShortcutKey::MOD_SHIFT | ShortcutKey::MOD_CTRL | ShortcutKey::MOD_ALT),
        ),
    ];
    for (button, vk) in mouse_cases {
        for (m, mod_bits) in mod_cases {
            assert_eq!(
                mouse_event_to_shortcut(button, m),
                Some(ShortcutKey((mod_bits << 16) | vk)),
                "mouse shortcut mismatch for {button:?} + {m:?}"
            );
        }
        assert_eq!(
            mouse_event_to_shortcut(button, mods(false, false, false, true)),
            None
        );
    }

    assert_eq!(
        mouse_event_to_shortcut(MouseButton::Left, plain),
        ShortcutRegistry::parse_key("LButton")
    );
    assert_eq!(
        mouse_event_to_shortcut(MouseButton::Middle, plain),
        ShortcutRegistry::parse_key("MButton")
    );
    assert_eq!(
        mouse_event_to_shortcut(MouseButton::Back, mods(false, false, false, false)),
        None
    );
    assert_eq!(
        mouse_event_to_shortcut(MouseButton::Forward, mods(false, false, false, false)),
        None
    );
}

#[test]
fn init_world_shortcuts_falls_back_to_default_autoexec_on_empty_vfs() {
    let mut rt = init_world_shortcuts(&Vfs::default());
    let plain = Modifiers::default();
    let shift = mods(true, false, false, false);
    let ctrl = mods(false, true, false, false);
    let alt = mods(false, false, true, false);

    assert_eq!(
        trigger(&mut rt, KeyCode::F3, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "status".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::F4, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "items".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::F5, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "skills".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::F11, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "tasknote".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::KeyP, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "team".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::KeyG, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "WorldMap".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Tab, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "map".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Space, plain),
        vec![ScriptHostCommand::PickNearest]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::KeyQ, plain),
        vec![ScriptHostCommand::ShortcutSkill(0)]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Num1, plain),
        vec![ScriptHostCommand::ShortcutUseItem(0)]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Num1, shift),
        vec![ScriptHostCommand::ShortcutUseItemByPage { slot: 0, page: 2 }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Num1, ctrl),
        vec![ScriptHostCommand::ShortcutUseItemByPage { slot: 0, page: 3 }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Escape, plain),
        vec![ScriptHostCommand::OpenWindow {
            target: "system".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::KeyX, alt),
        vec![ScriptHostCommand::ExitGame]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::KeyQ, alt),
        vec![ScriptHostCommand::ExitToLogin]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Period, ctrl),
        vec![ScriptHostCommand::TravelChatTab(0)]
    );
    assert_eq!(
        trigger(&mut rt, KeyCode::Comma, ctrl),
        vec![ScriptHostCommand::TravelChatTab(1)]
    );

    assert!(trigger(&mut rt, KeyCode::F10, plain).is_empty());
    assert!(trigger(&mut rt, KeyCode::F12, plain).is_empty());
    assert_eq!(
        rt.trigger_key(ShortcutKey::parse("F10").unwrap()).unwrap(),
        Vec::<ScriptHostCommand>::new()
    );

    assert_eq!(
        rt.exec_slash_command("Help").unwrap(),
        Some(vec![ScriptHostCommand::OpenWindow {
            target: "help".to_owned(),
            args: Vec::new(),
        }])
    );
    assert_eq!(
        rt.exec_slash_command("dw").unwrap(),
        Some(vec![ScriptHostCommand::OpenWindow {
            target: "team".to_owned(),
            args: Vec::new(),
        }])
    );
    assert_eq!(
        rt.exec_slash_command("yq Alice").unwrap(),
        Some(vec![ScriptHostCommand::SocialAction {
            fn_name: "InviteTeam".to_owned(),
            target: Some("Alice".to_owned())
        }])
    );
    assert_eq!(
        rt.exec_slash_command("3d").unwrap(),
        Some(vec![ScriptHostCommand::Set3D(true)])
    );
}

#[test]
fn classify_open_and_switch_targets_cover_all_variants_case_insensitively() {
    assert_eq!(classify_open_target("system"), OpenTarget::System);
    assert_eq!(classify_open_target("SYSTEM"), OpenTarget::System);
    assert_eq!(classify_open_target("Options"), OpenTarget::Options);
    assert_eq!(classify_open_target("STATUS"), OpenTarget::StatusF3);
    assert_eq!(classify_open_target("Items"), OpenTarget::ItemsF4);
    assert_eq!(classify_open_target("skills"), OpenTarget::SkillsF5);
    assert_eq!(classify_open_target("leftskill"), OpenTarget::LeftSkill);
    assert_eq!(classify_open_target("RightSkill"), OpenTarget::RightSkill);
    assert_eq!(classify_open_target("TaskNote"), OpenTarget::TaskNoteF11);
    assert_eq!(classify_open_target("TEAM"), OpenTarget::TeamParty);
    assert_eq!(
        classify_open_target("TongManager"),
        OpenTarget::GuildManager
    );
    assert_eq!(classify_open_target("worldmap"), OpenTarget::WorldMap);
    assert_eq!(classify_open_target("SceneMap"), OpenTarget::RegionalMap);
    assert_eq!(classify_open_target("MAP"), OpenTarget::RegionalMap);
    assert_eq!(classify_open_target("Fairy"), OpenTarget::NoopStub);
    assert_eq!(classify_open_target("neigua"), OpenTarget::NoopStub);
    assert_eq!(classify_open_target("NEIGUA"), OpenTarget::NoopStub);
    assert_eq!(classify_open_target("topscore"), OpenTarget::Battlefield);
    assert_eq!(classify_open_target("enhance"), OpenTarget::Enhance);
    assert_eq!(classify_open_target("crafting"), OpenTarget::Crafting);
    assert_eq!(classify_open_target("ibshop"), OpenTarget::IbShop);
    assert_eq!(classify_open_target("equipshop"), OpenTarget::Unsupported);
    assert_eq!(classify_open_target("meridian"), OpenTarget::Meridian);
    assert_eq!(classify_open_target("leftpearl"), OpenTarget::LeftPearl);
    assert_eq!(classify_open_target("paradeitem"), OpenTarget::ParadeItem);
    assert_eq!(classify_open_target("collection"), OpenTarget::Collection);
    assert_eq!(classify_open_target("friends"), OpenTarget::Friends);
    assert_eq!(
        classify_open_target("masterprentice"),
        OpenTarget::MasterPrentice
    );
    assert_eq!(classify_open_target("shitu"), OpenTarget::MasterPrentice);
    assert_eq!(classify_open_target("mail"), OpenTarget::Mail);
    assert_eq!(classify_open_target("battlefield"), OpenTarget::Battlefield);
    assert_eq!(classify_open_target("arena"), OpenTarget::Arena);
    assert_eq!(classify_open_target("bounty"), OpenTarget::Bounty);
    assert_eq!(classify_open_target("DiceWeave"), OpenTarget::Bounty);
    assert_eq!(classify_open_target("help"), OpenTarget::Help);
    assert_eq!(classify_open_target("alerts"), OpenTarget::Alerts);
    assert_eq!(
        classify_open_target("__unknown_open__"),
        OpenTarget::Unsupported
    );
    assert_eq!(classify_open_target(""), OpenTarget::Unsupported);

    assert_eq!(classify_switch_target("Run"), SwitchTarget::Run);
    assert_eq!(
        classify_switch_target("TRADE"),
        SwitchTarget::TradeAutoReject
    );
    assert_eq!(
        classify_switch_target("ShowPlayerName"),
        SwitchTarget::ShowPlayerName
    );
    assert_eq!(
        classify_switch_target("showplayerlife"),
        SwitchTarget::ShowPlayerLife
    );
    assert_eq!(classify_switch_target("sit"), SwitchTarget::Sit);
    assert_eq!(classify_switch_target("horse"), SwitchTarget::Horse);
    assert_eq!(classify_switch_target("pk"), SwitchTarget::Pk);
    assert_eq!(
        classify_switch_target("showplayermana"),
        SwitchTarget::ShowPlayerMana
    );
    assert_eq!(
        classify_switch_target("showplayernumber"),
        SwitchTarget::ShowPlayerNumber
    );
    assert_eq!(classify_switch_target("switch"), SwitchTarget::SwitchAssist);
    assert_eq!(classify_switch_target("combat"), SwitchTarget::Combat);
    assert_eq!(
        classify_switch_target("__unknown_switch__"),
        SwitchTarget::Unsupported
    );
}

#[test]
fn try_handle_slash_or_auto_command_covers_auto_aliases_and_fallthrough() {
    let vfs = item_vfs();
    let mut shortcuts = init_world_shortcuts(&vfs);
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    assert_eq!(
        try_handle_slash_or_auto_command("hello world", &mut shortcuts, &mut session),
        SlashCommandOutcome::FallthroughToChat
    );
    assert_eq!(
        try_handle_slash_or_auto_command("/Alice xin chao", &mut shortcuts, &mut session),
        SlashCommandOutcome::FallthroughToChat
    );

    assert_eq!(
        try_handle_slash_or_auto_command(" /team ", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: vec![ScriptHostCommand::OpenWindow {
                target: "team".to_owned(),
                args: Vec::new(),
            }],
            banner: None,
        }
    );

    assert_eq!(
        try_handle_slash_or_auto_command("/auto hp 50", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto HP set to 50%".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert_eq!(session.automation_config().hp_threshold_pct, 50);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto target on", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto target enabled".to_owned()),
        }
    );
    assert!(session.automation_config().auto_target_hostile);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto hp 0", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto HP disabled".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert_eq!(session.automation_config().hp_threshold_pct, 0);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto target off", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto target disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto mp 50", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto MP set to 50%".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert_eq!(session.automation_config().mp_threshold_pct, 50);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto mp 0", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto MP disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);
    assert_eq!(session.automation_config().mp_threshold_pct, 0);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto hp 100", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some(
                "Usage: /auto hp <0..99> | /auto mp <0..99> | /auto target on|off | /auto buff <skill_id|off> | /auto pickup on|off | /auto off"
                    .to_owned()
            ),
        }
    );

    assert_eq!(
        try_handle_slash_or_auto_command("/auto buff 105", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto buff set to skill 105".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert!(session.automation_config().auto_buff_enabled);
    assert_eq!(session.automation_config().auto_buff_skill_id, 105);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto buff 0", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto buff disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);
    assert!(!session.automation_config().auto_buff_enabled);
    assert_eq!(session.automation_config().auto_buff_skill_id, 0);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto buff 105", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto buff set to skill 105".to_owned()),
        }
    );
    assert_eq!(
        try_handle_slash_or_auto_command("/auto buff off", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto buff disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);
    assert!(!session.automation_config().auto_buff_enabled);
    assert_eq!(session.automation_config().auto_buff_skill_id, 0);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto buff bad", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some(
                "Usage: /auto hp <0..99> | /auto mp <0..99> | /auto target on|off | /auto buff <skill_id|off> | /auto pickup on|off | /auto off"
                    .to_owned()
            ),
        }
    );

    assert_eq!(
        try_handle_slash_or_auto_command("/auto pickup on", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto pickup enabled".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert!(session.automation_config().auto_pickup_enabled);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto pickup off", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto pickup disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);
    assert!(!session.automation_config().auto_pickup_enabled);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto pickup bad", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some(
                "Usage: /auto hp <0..99> | /auto mp <0..99> | /auto target on|off | /auto buff <skill_id|off> | /auto pickup on|off | /auto off"
                    .to_owned()
            ),
        }
    );

    let _ = try_handle_slash_or_auto_command("/auto buff 105", &mut shortcuts, &mut session);
    let _ = try_handle_slash_or_auto_command("/auto pickup on", &mut shortcuts, &mut session);
    assert!(session.automation_config().enabled);
    assert!(session.automation_config().auto_buff_enabled);
    assert!(session.automation_config().auto_pickup_enabled);
    assert_eq!(
        try_handle_slash_or_auto_command("/auto off", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto QoL disabled".to_owned()),
        }
    );
    assert!(!session.automation_config().enabled);
    assert!(!session.automation_config().auto_buff_enabled);
    assert_eq!(session.automation_config().auto_buff_skill_id, 0);
    assert!(!session.automation_config().auto_pickup_enabled);

    assert_eq!(
        try_handle_slash_or_auto_command("/auto\u{3000}hp\u{3000}40", &mut shortcuts, &mut session),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto HP set to 40%".to_owned()),
        }
    );
    assert!(session.automation_config().enabled);
    assert_eq!(session.automation_config().hp_threshold_pct, 40);

    assert_eq!(
        try_handle_slash_or_auto_command(
            "/auto\u{3000}buff\u{3000}105",
            &mut shortcuts,
            &mut session
        ),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto buff set to skill 105".to_owned()),
        }
    );
    assert!(session.automation_config().auto_buff_enabled);
    assert_eq!(session.automation_config().auto_buff_skill_id, 105);

    assert_eq!(
        try_handle_slash_or_auto_command(
            "/auto\u{3000}pickup\u{3000}on",
            &mut shortcuts,
            &mut session
        ),
        SlashCommandOutcome::Handled {
            commands: Vec::new(),
            banner: Some("Auto pickup enabled".to_owned()),
        }
    );
    assert!(session.automation_config().auto_pickup_enabled);
}

#[test]
fn init_world_shortcuts_with_vfs_binds_arc_vfs_for_tab_and_ini() {
    let tmp_dir =
        std::env::temp_dir().join(format!("jx2_task_18_12_01_bridge_{}", std::process::id()));
    let settings_dir = tmp_dir.join("settings");
    std::fs::create_dir_all(&settings_dir).expect("create temp settings dir");
    std::fs::write(
        settings_dir.join("sample.txt"),
        "Id\tName\tCost\n1\tSword\t350\n",
    )
    .expect("write sample.txt");
    std::fs::write(
        settings_dir.join("sample.ini"),
        "[Arena]\nEnabled=1\nTitle=SongJin\n",
    )
    .expect("write sample.ini");

    let vfs = Arc::new(VirtualFileSystem::new(&tmp_dir, FindFileMode::DiskFirst));
    let mut rt = init_world_shortcuts_with_vfs(&vfs);
    rt.exec_script(
        r#"
        assert(TabFile_Load("\\settings\\sample.txt") == 1)
        assert(TabFile_GetData("\\settings\\sample.txt", 2, 2) == "Sword")
        assert(TabFile_GetData("\\settings\\sample.txt", 2, "Cost") == "350")
        assert(IniFile_Load("\\settings\\sample.ini") == 1)
        assert(IniFile_GetData("\\settings\\sample.ini", "Arena", "Enabled") == "1")
        assert(IniFile_GetData("\\settings\\sample.ini", "Arena", "Title") == "SongJin")
        "#,
    )
    .expect("TabFile/IniFile should read live files from bound Arc<Vfs>");

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
