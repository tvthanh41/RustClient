use jx2_script::{
    parse_script_auto_ini, parse_script_auto_ini_bytes, CommandSetting, FunctionAlias,
    ScriptAutoBytesSection, ScriptAutoSection, ScriptVm, ShortcutKey, ShortcutRegistry,
    MAX_COMMAND_NAME_BYTES, MAX_COMMAND_SCRIPT_BYTES,
};

#[test]
fn key_parser_round_trips_and_rejects_invalid_specs() {
    let cases = [
        ("ESC", 0x0000_001Bu32, "ESC"),
        ("Esc", 0x0000_001Bu32, "ESC"),
        ("Shift + LButton", 0x0001_0001u32, "Shift + LButton"),
        ("Shift + 1", 0x0001_0031u32, "Shift + 1"),
        ("Ctrl + .", 0x0002_00BEu32, "Ctrl + ."),
        ("Ctrl + ,", 0x0002_00BCu32, "Ctrl + ,"),
        ("Alt + Enter", 0x0004_000Du32, "Alt + Enter"),
        ("Shift + `", 0x0001_00C0u32, "Shift + `"),
        ("+", 0x0000_00BBu32, "="),
        ("-", 0x0000_00BDu32, "-"),
        ("_", 0x0000_00BDu32, "-"),
        ("Del", 0x0000_002Eu32, "Delete"),
        ("Delete", 0x0000_002Eu32, "Delete"),
        ("Num2", 0x0000_0062u32, "Num2"),
        ("F11", 0x0000_007Au32, "F11"),
        (
            "alt + ctrl + shift + F1",
            0x0007_0070u32,
            "Shift + Ctrl + Alt + F1",
        ),
        ("PrintScreen", 0x0000_002Cu32, "PrintScreen"),
        ("Insert", 0x0000_002Du32, "Insert"),
        ("Space", 0x0000_0020u32, "Space"),
        ("Tab", 0x0000_0009u32, "Tab"),
        ("RButton", 0x0000_0002u32, "RButton"),
        ("MButton", 0x0000_0004u32, "MButton"),
        ("Left", 0x0000_0025u32, "Left"),
        ("Right", 0x0000_0027u32, "Right"),
        ("Up", 0x0000_0026u32, "Up"),
        ("Down", 0x0000_0028u32, "Down"),
        (";", 0x0000_00BAu32, ";"),
        ("/", 0x0000_00BFu32, "/"),
        ("Shift + +", 0x0001_00BBu32, "Shift + ="),
        ("Num+", 0x0000_006Bu32, "Num+"),
        ("[", 0x0000_00DBu32, "["),
        ("\\", 0x0000_00DCu32, "\\"),
        ("]", 0x0000_00DDu32, "]"),
        ("'", 0x0000_00DEu32, "'"),
        ("Shift + [", 0x0001_00DBu32, "Shift + ["),
        ("Ctrl + '", 0x0002_00DEu32, "Ctrl + '"),
    ];

    for (input, expected_raw, expected_canonical) in cases {
        let parsed = ShortcutRegistry::parse_key(input)
            .unwrap_or_else(|| panic!("expected valid key spec for '{input}'"));
        assert_eq!(parsed.0, expected_raw, "uKey mismatch for '{input}'");
        assert_eq!(parsed.mods(), (expected_raw >> 16) as u16);
        assert_eq!(parsed.vk(), (expected_raw & 0xFF) as u8);
        let formatted = parsed.format_key();
        assert_eq!(
            formatted, expected_canonical,
            "format mismatch for '{input}'"
        );
        let reparsed = ShortcutKey::parse(&formatted)
            .unwrap_or_else(|| panic!("failed to reparse canonical '{formatted}'"));
        assert_eq!(reparsed, parsed, "round-trip mismatch for '{input}'");
    }

    for invalid in [
        "",
        "   ",
        "Ctrl+",
        "Shift + ",
        "Ctrl",
        "A + B",
        "UnknownKey",
        "Shift + Shift + A",
        "ctrl + CTRL + F1",
        "Alt + Shift + Alt + 1",
    ] {
        assert_eq!(
            ShortcutRegistry::parse_key(invalid),
            None,
            "expected None for invalid spec '{invalid}'"
        );
    }
}

#[test]
fn add_and_remove_command_truncates_upserts_and_clears() {
    let mut reg = ShortcutRegistry::new();

    // Empty key + empty name is rejected (matches z_unpacked.exe 0x00644dbb..0x00644dc2).
    reg.add_command(None, "", "Open([[noop]])");
    assert!(reg.commands().is_empty());

    let long_name = format!("{}é", "a".repeat(30)); // 30 + 2 = 32 bytes -> truncates to 30
    let long_script = format!("{}é", "x".repeat(126)); // 126 + 2 = 128 bytes -> truncates to 126
    let esc = ShortcutRegistry::parse_key("ESC").unwrap();

    reg.add_command(Some(esc), &long_name, &long_script);
    assert_eq!(reg.commands().len(), 1);
    let stored = &reg.commands()[0];
    assert!(stored.name().len() <= MAX_COMMAND_NAME_BYTES);
    assert!(stored.script().len() <= MAX_COMMAND_SCRIPT_BYTES);
    assert_eq!(stored.name(), "a".repeat(30));
    assert_eq!(stored.script(), "x".repeat(126));
    assert_eq!(stored.key(), Some(esc));

    // Upsert by key overwrites in place.
    reg.add_command(Some(esc), "", "Open([[system]])");
    assert_eq!(reg.commands().len(), 1);
    assert_eq!(
        reg.find_by_key(esc),
        Some(&CommandSetting {
            key: Some(esc),
            name: String::new(),
            script: "Open([[system]])".to_owned(),
        })
    );
    assert_eq!(reg.find_by_name(""), None);

    // Console-only named command upserts case-insensitively when uKey == 0.
    reg.add_command(None, "Team", "Open([[old_team]])");
    reg.add_command(None, "TEAM", "Open([[team]])");
    assert_eq!(reg.commands().len(), 2);
    assert_eq!(
        reg.find_by_name("team").map(CommandSetting::script),
        Some("Open([[team]])")
    );

    reg.remove_command(None, "team");
    assert_eq!(reg.commands().len(), 1);
    assert_eq!(reg.find_by_name("team"), None);

    reg.add_command(ShortcutRegistry::parse_key("Tab"), "", "Open([[map]])");
    assert_eq!(reg.commands().len(), 2);

    reg.remove_command(None, "");
    assert!(reg.commands().is_empty());
}

#[test]
fn translate_slash_command_handles_commands_aliases_defaults_and_whispers() {
    let mut reg = ShortcutRegistry::new();
    let p_key = ShortcutRegistry::parse_key("P");
    reg.add_command(p_key, "team", "Open([[team]])");

    reg.register_alias("invite", "InviteTeam", vec![]);
    reg.register_alias(
        "88",
        "SayEmote",
        vec![
            "GetRecentPlayerName()".to_owned(),
            "GetCurrentChannelName()".to_owned(),
            "7".to_owned(),
        ],
    );

    assert_eq!(reg.aliases().len(), 2);
    assert_eq!(
        reg.aliases()[1],
        FunctionAlias {
            alias: "88".to_owned(),
            fn_name: "SayEmote".to_owned(),
            default_args: vec![
                "GetRecentPlayerName()".to_owned(),
                "GetCurrentChannelName()".to_owned(),
                "7".to_owned(),
            ],
        }
    );
    assert_eq!(reg.aliases()[1].alias(), "88");
    assert_eq!(reg.aliases()[1].fn_name(), "SayEmote");
    assert_eq!(reg.aliases()[1].default_args().len(), 3);

    assert_eq!(
        reg.translate_slash_command("TEAM"),
        Some("Open([[team]])".to_owned())
    );
    assert_eq!(
        reg.translate_slash_command("\u{3000}team\u{3000}"),
        Some("Open([[team]])".to_owned())
    );
    assert_eq!(
        reg.translate_slash_command("invite\u{3000}Alice"),
        Some("InviteTeam(\"Alice\")".to_owned())
    );
    assert_eq!(
        reg.translate_slash_command("88"),
        Some("SayEmote(GetRecentPlayerName(), GetCurrentChannelName(), 7)".to_owned())
    );
    assert_eq!(
        reg.translate_slash_command("88 Bob"),
        Some("SayEmote(\"Bob\", GetCurrentChannelName(), 7)".to_owned())
    );
    assert_eq!(
        reg.translate_slash_command("invite \"Bob\"\\1"),
        Some("InviteTeam(\"\\\"Bob\\\"\\\\1\")".to_owned())
    );
    assert_eq!(reg.translate_slash_command("Alice hello"), None);
    assert_eq!(reg.translate_slash_command("\u{3000}  "), None);
}

#[test]
fn script_auto_ini_parses_serializes_and_round_trips_into_lua_vm() {
    let sample_ini = "\
[Main]
Version=99
0=IgnoredMainStatement()

[ShortcutSet]
Version=4

[QuickBar]
0=IgnoredQuickBar()

[ScriptAuto]
; comment line
Version=5
2=SetPhrase(0, \"Hello!\")
0=AddCommand(\"ESC\", \"\", \"Open([[system]])\")
1=RegisterFunctionAlias(\"invite\", \"InviteTeam\", 0)
";

    let parsed: ScriptAutoSection = parse_script_auto_ini(sample_ini);
    assert_eq!(parsed.version(), Some(5));
    assert_eq!(parsed.min_version(), 4);
    assert!(parsed.is_applicable());
    assert_eq!(
        parsed.statements(),
        &[
            "AddCommand(\"ESC\", \"\", \"Open([[system]])\")".to_owned(),
            "RegisterFunctionAlias(\"invite\", \"InviteTeam\", 0)".to_owned(),
            "SetPhrase(0, \"Hello!\")".to_owned(),
        ]
    );

    let mut reg = ShortcutRegistry::new();
    reg.add_command(ShortcutRegistry::parse_key("ESC"), "", "Open([[system]])");
    reg.add_command(None, "team", "Open([[team]])");
    reg.register_alias("invite", "InviteTeam", vec![]);
    reg.register_alias(
        "88",
        "SayEmote",
        vec![
            "GetRecentPlayerName()".to_owned(),
            "GetCurrentChannelName()".to_owned(),
            "7".to_owned(),
        ],
    );
    assert!(reg.set_phrase(0, "Hello \"JX2\"\\!"));
    assert!(reg.set_phrase(9, "Goodbye"));
    assert!(!reg.set_phrase(10, "OutOfRange"));
    assert_eq!(reg.phrase(0), Some("Hello \"JX2\"\\!"));
    assert_eq!(reg.phrase(1), Some(""));
    assert_eq!(reg.phrase(10), None);

    reg.ban_channel("World");
    reg.ban_channel("world");
    assert!(reg.is_channel_banned("WORLD"));
    assert!(!reg.is_channel_banned("Team"));
    assert_eq!(reg.banned_channels(), &["World".to_owned()]);

    let serialized = reg.to_script_auto_ini();
    let reparsed = parse_script_auto_ini(&serialized);
    assert_eq!(
        reparsed.version(),
        Some(ShortcutRegistry::SCRIPT_AUTO_VERSION)
    );
    assert_eq!(reparsed.min_version(), 1);
    assert_eq!(reparsed.statements().len(), 6);

    // Every emitted INI statement must be valid Lua and preserve exact arguments in ScriptVm.
    let vm = ScriptVm::new().unwrap();
    vm.exec_chunk(
        "harness",
        br#"
            captured_count = 0
            phrases = {}
            function AddCommand(k, n, s) captured_count = captured_count + 1 end
            function RegisterFunctionAlias(...) captured_count = captured_count + 1 end
            function SetPhrase(i, t)
                captured_count = captured_count + 1
                phrases[i] = t
            end
        "#,
    )
    .unwrap();
    for stmt in reparsed.statements() {
        vm.exec_chunk("ScriptAuto", stmt.as_bytes()).unwrap();
    }
    let count: usize = vm.lua().globals().get("captured_count").unwrap();
    assert_eq!(count, 6);
    let phrases: mlua::Table = vm.lua().globals().get("phrases").unwrap();
    assert_eq!(phrases.get::<String>(0).unwrap(), "Hello \"JX2\"\\!");
    assert_eq!(phrases.get::<String>(9).unwrap(), "Goodbye");
}

#[test]
fn script_auto_ini_strips_leading_utf8_bom() {
    let bom_ini =
        "\u{FEFF}[ScriptAuto]\nVersion=5\n0=AddCommand(\"ESC\", \"\", \"Open([[system]])\")\n";
    let parsed = parse_script_auto_ini(bom_ini);
    assert_eq!(parsed.version(), Some(5));
    assert_eq!(parsed.min_version(), 1);
    assert!(parsed.is_applicable());
    assert_eq!(
        parsed.statements(),
        &["AddCommand(\"ESC\", \"\", \"Open([[system]])\")".to_owned()]
    );
}

#[test]
fn parse_script_auto_ini_bytes_preserves_raw_non_utf8_tcvn3_bytes() {
    let raw_ini = b"\xEF\xBB\xBF[ScriptAuto]\r\nVersion=5\r\n0=AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")\r\n";

    let parsed: ScriptAutoBytesSection = parse_script_auto_ini_bytes(raw_ini);
    assert_eq!(parsed.version(), Some(5));
    assert_eq!(parsed.min_version(), 1);
    assert!(parsed.is_applicable());

    let expected_stmt = b"AddCommand(\"\", \"Gi\xF3p \xAE\xEC\", \"Open([[help]])\")";
    assert_eq!(parsed.statements(), &[expected_stmt.to_vec()]);
    assert_eq!(parsed.statements()[0][18], 0xF3);
    assert_eq!(parsed.statements()[0][21], 0xAE);
    assert_eq!(parsed.statements()[0][22], 0xEC);
}
