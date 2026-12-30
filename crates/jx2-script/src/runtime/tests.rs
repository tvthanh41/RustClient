use super::*;

#[test]
fn add_and_remove_command_validate_arity_and_keys() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    rt.exec_script(
        r#"
            AddCommand("ESC", "", "Open([[system]])")
            AddCommand("F3", "", "Open([[status]])")
            AddCommand("ESC")
            AddCommand("ESC", "", "ignored", "extra")
            AddCommand("BogusKeyName", "", "Open([[bad]])")
            RemoveCommand("BogusKeyName", "")
            RemoveCommand("F3")
            "#,
    )
    .expect("arity/key checks should ignore invalid calls without error");

    let esc = ShortcutRegistry::parse_key("ESC").unwrap();
    let f3 = ShortcutRegistry::parse_key("F3").unwrap();
    assert_eq!(rt.registry().commands().len(), 2);
    assert_eq!(
        rt.registry().find_by_key(esc).map(|c| c.script()),
        Some("Open([[system]])")
    );
    assert_eq!(
        rt.registry().find_by_key(f3).map(|c| c.script()),
        Some("Open([[status]])")
    );

    rt.exec_script(r#"RemoveCommand("F3", "")"#).unwrap();
    assert_eq!(rt.registry().find_by_key(f3), None);
    assert_eq!(rt.registry().commands().len(), 1);
}

#[test]
fn every_host_command_variant_is_emitted_and_forbidden_globals_remain_nil() {
    let mut rt = ShortcutRuntime::new().expect("runtime init");
    let cmds = rt
        .exec_script(
            r#"
                assert(OpenWindow == nil)
                assert(PlaySound == nil)
                Open("system")
                Focus("CommandLine")
                Focus("other")
                Switch("pk")
                Switch("run", 1)
                ShortcutSkill(2)
                DirectShortcutSkill(3)
                ShortcutUseItem(4)
                ShortcutUseItemByPage(5, 2)
                Mouse_Action()
                Mouse_Force0()
                Mouse_Force1()
                Mouse_MoveTo()
                Mouse_Menu()
                Mouse_Emote_Menu()
                Mouse_Say()
                PickNearest()
                MoveTo(24, 1)
                TurnTo(32)
                Zoom("in")
                Zoom("out")
                ClearMessage()
                PrintScreen()
                HoldCursor()
                SwitchPrivateMsgMode()
                TravelChatTab(1)
                TravelChannel(-1)
                SayPhrase(6)
                SayEmote("Alice", "World", 7)
                InviteTeam("Bob")
                JoinTeam()
                CreateTeam("Guild")
                Trade("Carol")
                SwitchScreen()
                SetFullWindow(1)
                Set3D(0)
                WeaponEffectActive()
                ExitGame()
                Exit()
                "#,
        )
        .expect("all host command emitters should execute");

    assert_eq!(
        cmds,
        vec![
            ScriptHostCommand::OpenWindow {
                target: "system".to_owned(),
                args: Vec::new(),
            },
            ScriptHostCommand::FocusCommandLine,
            ScriptHostCommand::SwitchToggle {
                target: "pk".to_owned(),
                mode: None
            },
            ScriptHostCommand::SwitchToggle {
                target: "run".to_owned(),
                mode: Some(1)
            },
            ScriptHostCommand::ShortcutSkill(2),
            ScriptHostCommand::DirectShortcutSkill(3),
            ScriptHostCommand::ShortcutUseItem(4),
            ScriptHostCommand::ShortcutUseItemByPage { slot: 5, page: 2 },
            ScriptHostCommand::MouseAction(MouseBindingKind::Action),
            ScriptHostCommand::MouseAction(MouseBindingKind::Force0),
            ScriptHostCommand::MouseAction(MouseBindingKind::Force1),
            ScriptHostCommand::MouseAction(MouseBindingKind::MoveTo),
            ScriptHostCommand::MouseAction(MouseBindingKind::Menu),
            ScriptHostCommand::MouseAction(MouseBindingKind::EmoteMenu),
            ScriptHostCommand::MouseAction(MouseBindingKind::Say),
            ScriptHostCommand::PickNearest,
            ScriptHostCommand::MoveTo { dir64: 24, mode: 1 },
            ScriptHostCommand::TurnTo(32),
            ScriptHostCommand::ZoomIn,
            ScriptHostCommand::ZoomOut,
            ScriptHostCommand::ClearMessage,
            ScriptHostCommand::PrintScreen,
            ScriptHostCommand::HoldCursor,
            ScriptHostCommand::SwitchPrivateMsgMode,
            ScriptHostCommand::TravelChatTab(1),
            ScriptHostCommand::TravelChannel(-1),
            ScriptHostCommand::SayPhrase(6),
            ScriptHostCommand::SayEmote {
                target: "Alice".to_owned(),
                channel: "World".to_owned(),
                emote_id: 7,
            },
            ScriptHostCommand::SocialAction {
                fn_name: "InviteTeam".to_owned(),
                target: Some("Bob".to_owned()),
            },
            ScriptHostCommand::SocialAction {
                fn_name: "JoinTeam".to_owned(),
                target: None,
            },
            ScriptHostCommand::SocialAction {
                fn_name: "CreateTeam".to_owned(),
                target: Some("Guild".to_owned()),
            },
            ScriptHostCommand::SocialAction {
                fn_name: "Trade".to_owned(),
                target: Some("Carol".to_owned()),
            },
            ScriptHostCommand::SwitchScreen,
            ScriptHostCommand::SetFullWindow(true),
            ScriptHostCommand::Set3D(false),
            ScriptHostCommand::WeaponEffectActive,
            ScriptHostCommand::ExitGame,
            ScriptHostCommand::ExitToLogin,
        ]
    );
}
