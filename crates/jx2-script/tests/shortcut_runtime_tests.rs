use std::fs;
use std::path::{Path, PathBuf};

use jx2_script::{ScriptHostCommand, ShortcutKey, ShortcutRegistry, ShortcutRuntime};
use jx2_vfs::{FindFileMode, VfsConfig, VirtualFileSystem};

fn key(spec: &str) -> ShortcutKey {
    ShortcutRegistry::parse_key(spec).unwrap_or_else(|| panic!("invalid key spec: {spec}"))
}

#[test]
fn synthetic_autoexec_binds_defaults_and_leaves_f10_f12_unbound() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    let script = br#"
        AddCommand("Esc", "", "Open([[system]])")
        AddCommand("F3", "", "Open([[status]])")
        AddCommand("F4", "", "Open([[items]])")
        AddCommand("F5", "", "Open([[skills]])")
        AddCommand("F11", "", "Open([[tasknote]])")
        AddCommand("Space", "", "PickNearest()")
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
        -- Raw single-byte TCVN3 command name ("Gi\xF3p \xAE\xEC") must load without UTF-8 errors.
        AddCommand("", "Gi\xF3p \xAE\xEC", "Open([[help]])")
    "#;
    rt.load_autoexec_bytes(script)
        .expect("synthetic autoexec should execute");

    assert_eq!(
        rt.trigger_key(key("Esc")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "system".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F3")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "status".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F4")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "items".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F5")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "skills".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F11")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "tasknote".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("Space")).unwrap(),
        vec![ScriptHostCommand::PickNearest]
    );

    for (idx, k) in ["Q", "W", "E", "A", "S", "D", "Z", "X", "C"]
        .iter()
        .enumerate()
    {
        assert_eq!(
            rt.trigger_key(key(k)).unwrap(),
            vec![ScriptHostCommand::ShortcutSkill(idx as u8)],
            "skill hotkey {k}"
        );
    }

    for (idx, k) in ["1", "2", "3", "4", "5", "6", "7", "8"].iter().enumerate() {
        assert_eq!(
            rt.trigger_key(key(k)).unwrap(),
            vec![ScriptHostCommand::ShortcutUseItem(idx as u8)],
            "item hotkey {k}"
        );
    }

    assert!(rt.trigger_key(key("F10")).unwrap().is_empty());
    assert!(rt.trigger_key(key("F12")).unwrap().is_empty());
}

#[test]
fn slash_commands_execute_named_commands_aliases_and_fall_through_on_whispers() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.load_autoexec_bytes(
        br#"
        AddCommand("P", "team", "Open([[team]])")
        RegisterFunctionAlias("invite", "InviteTeam", 0)
        RegisterFunctionAlias("88", "SayEmote", 3, "GetRecentPlayerName()", "GetCurrentChannelName()", "7")
        BanChannel("World")
        "#,
    )
    .expect("autoexec should register slash commands and aliases");

    assert!(rt.registry().is_channel_banned("world"));

    assert_eq!(
        rt.exec_slash_command("team").unwrap(),
        Some(vec![ScriptHostCommand::OpenWindow {
            target: "team".to_owned(),
            args: Vec::new(),
        }])
    );
    assert_eq!(
        rt.exec_slash_command("invite Alice").unwrap(),
        Some(vec![ScriptHostCommand::SocialAction {
            fn_name: "InviteTeam".to_owned(),
            target: Some("Alice".to_owned()),
        }])
    );
    assert_eq!(
        rt.exec_slash_command("88").unwrap(),
        Some(vec![ScriptHostCommand::SayEmote {
            target: String::new(),
            channel: String::new(),
            emote_id: 7,
        }])
    );
    assert_eq!(rt.exec_slash_command("Alice hello").unwrap(), None);
}

#[test]
fn script_auto_ini_applies_rebinds_respects_version_and_round_trips() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.load_autoexec_bytes(
        br#"
        AddCommand("F3", "", "Open([[status]])")
        AddCommand("F4", "", "Open([[items]])")
        "#,
    )
    .unwrap();

    let low_ver_ini = "[ScriptAuto]\nVersion=0\n0=AddCommand(\"F3\", \"\", \"Open([[skills]])\")\n";
    assert!(!rt.apply_script_auto_ini(low_ver_ini).unwrap());
    // Defaults must remain untouched when Version < min_version.
    assert_eq!(
        rt.trigger_key(key("F3")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "status".to_owned(),
            args: Vec::new(),
        }]
    );

    let valid_ini = "\
[ScriptAuto]
Version=5
0=AddCommand(\"F3\", \"\", \"Open([[options]])\")
1=AddCommand(\"ESC\", \"\", \"Open([[system]])\")
2=RegisterFunctionAlias(\"88\", \"SayEmote\", 3, \"GetRecentPlayerName()\", \"GetCurrentChannelName()\", \"7\")
3=SetEmote(\"0\", \"/88\", \"hello\")
4=SetChannelTextColor(\"World\", 255, 255, 255)
5=ShowWindow(\"Chat\", 1)
6=SetPhrase(0, \"Follow me!\")
";
    assert!(rt.apply_script_auto_ini(valid_ini).unwrap());

    // Old F4 default was cleared before applying [ScriptAuto].
    assert!(rt.trigger_key(key("F4")).unwrap().is_empty());
    assert_eq!(
        rt.trigger_key(key("F3")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "options".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("ESC")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "system".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(rt.registry().phrase(0), Some("Follow me!"));

    let exported = rt.export_script_auto_ini();
    let mut fresh = ShortcutRuntime::new().expect("fresh runtime init");
    assert!(fresh.apply_script_auto_ini(&exported).unwrap());
    assert_eq!(
        fresh.trigger_key(key("F3")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "options".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        fresh.trigger_key(key("ESC")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "system".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(fresh.registry().phrase(0), Some("Follow me!"));
    assert_eq!(
        fresh.exec_slash_command("88").unwrap(),
        Some(vec![ScriptHostCommand::SayEmote {
            target: String::new(),
            channel: String::new(),
            emote_id: 7,
        }])
    );
}

#[test]
fn apply_script_auto_ini_bytes_preserves_tcvn3_byte_length_and_round_trips() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    let raw_ini = b"[ScriptAuto]\r\nVersion=5\r\n0=SetPhrase(0, \"\xB5\xE9\")\r\n1=assert(strlen(\"\xB5\xE9\") == 2)\r\n2=AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")\r\n";

    assert!(rt
        .apply_script_auto_ini_bytes(raw_ini)
        .expect("raw TCVN3 [ScriptAuto] should execute without UTF-8 expansion"));
    assert_eq!(rt.registry().phrase(0), Some("\u{00B5}\u{00E9}"));

    let exported = rt.export_script_auto_ini_bytes();
    assert!(exported
        .windows(b"SetPhrase(0, \"\xB5\xE9\")".len())
        .any(|w| w == b"SetPhrase(0, \"\xB5\xE9\")"));
    assert!(exported
        .windows(b"AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")".len())
        .any(|w| w == b"AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")"));

    let mut fresh = ShortcutRuntime::new().expect("fresh runtime init");
    assert!(fresh
        .apply_script_auto_ini_bytes(&exported)
        .expect("exported raw bytes should round-trip"));
    assert_eq!(fresh.registry().phrase(0), Some("\u{00B5}\u{00E9}"));
    assert_eq!(
        fresh
            .exec_slash_command("Gi\u{00F3}p \u{00AE}\u{00EC}")
            .unwrap(),
        Some(vec![ScriptHostCommand::OpenWindow {
            target: "help".to_owned(),
            args: Vec::new(),
        }])
    );
}

#[test]
fn real_client_autoexec_and_uiconfig_smoke_test_when_present() {
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_dir.join("data").is_dir() {
        return;
    }

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: client_dir.to_path_buf(),
        package_ini_name: "package.ini".to_owned(),
        find_mode: FindFileMode::PakFirst,
    })
    .expect("mount real client package.ini");

    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.load_autoexec_from_vfs(&vfs)
        .expect("real \\Ui\\autoexec.lua should execute cleanly");

    assert_eq!(
        rt.trigger_key(key("Esc")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "system".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F3")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "status".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F4")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "items".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F5")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "skills".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("F11")).unwrap(),
        vec![ScriptHostCommand::OpenWindow {
            target: "tasknote".to_owned(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        rt.trigger_key(key("Space")).unwrap(),
        vec![ScriptHostCommand::PickNearest]
    );

    let mut ui_config_path: Option<PathBuf> = None;
    if let Ok(entries) = fs::read_dir(client_dir.join("UserData")) {
        for entry in entries.flatten() {
            let candidate = entry.path().join("UiConfig.ini");
            if candidate.is_file() {
                ui_config_path = Some(candidate);
                break;
            }
        }
    }

    if let Some(ini_path) = ui_config_path {
        let raw_bytes = fs::read(&ini_path).expect("read real UiConfig.ini");
        assert!(
            rt.apply_script_auto_ini_bytes(&raw_bytes)
                .expect("real [ScriptAuto] should execute with zero Lua errors"),
            "expected [ScriptAuto] to apply for {}",
            ini_path.display()
        );
        assert_eq!(
            rt.trigger_key(key("ESC")).unwrap(),
            vec![ScriptHostCommand::OpenWindow {
                target: "system".to_owned(),
                args: Vec::new(),
            }]
        );
    }
}
