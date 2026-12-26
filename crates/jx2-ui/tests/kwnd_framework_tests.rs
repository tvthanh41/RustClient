use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    image_spec, parse_layout, DawnUiShell, FadeOutTextState, ImageEffectState, WidgetFlags,
};

fn synthetic_shell(hash: u32, ini: &str) -> DawnUiShell {
    let doc = parse_layout(ini.as_bytes(), hash);
    DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (1280, 720),
        Box::new(MemoryClipboard::default()),
    )
}

#[test]
fn fade_out_text_and_image_effect_tick_timed_states() {
    let mut shell = synthetic_shell(
        0x1015_0201,
        "[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=400\n\
Height=300\n\
[FadeTxt]\n\
._WndType=WndFadeOutText\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=120\n\
Height=20\n\
$Text=Hello\n\
[FxImg]\n\
._WndType=WndImageEffect\n\
._Parent=Main\n\
Left=10\n\
Top=40\n\
Width=64\n\
Height=64\n\
Image=fx.spr\n",
    );
    assert!(shell.open(0x1015_0201));

    let txt = shell.screens()[0].tree.find("FadeTxt").unwrap();
    let fx = shell.screens()[0].tree.find("FxImg").unwrap();

    shell.screens_mut()[0]
        .tree
        .set_fade_out_text_state(txt, FadeOutTextState::new(100, 500));
    shell.screens_mut()[0]
        .tree
        .set_image_effect_state(fx, ImageEffectState::new(100, 500));

    // Exact boundary `start + duration` must not trigger clear or hide.
    assert!(!shell.tick(600).redraw);
    assert_eq!(
        shell.screens()[0]
            .tree
            .widget(txt)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("Hello")
    );
    assert!(!shell.screens()[0]
        .tree
        .widget(fx)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    // Past boundary `start + duration + 1` clears text and hides effect.
    assert!(shell.tick(601).redraw);
    assert_eq!(
        shell.screens()[0]
            .tree
            .widget(txt)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("")
    );
    assert!(
        shell.screens()[0]
            .tree
            .fade_out_text_state(txt)
            .unwrap()
            .cleared
    );
    assert!(shell.screens()[0]
        .tree
        .widget(fx)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(
        shell.screens()[0]
            .tree
            .image_effect_state(fx)
            .unwrap()
            .hidden
    );

    // Subsequent ticks do not re-trigger redraw.
    assert!(!shell.tick(700).redraw);

    // `remove_subtree` prunes both state map entries.
    assert_eq!(shell.screens_mut()[0].tree.remove_subtree(txt), 1);
    assert_eq!(shell.screens_mut()[0].tree.remove_subtree(fx), 1);
    assert!(shell.screens()[0].tree.fade_out_text_state(txt).is_none());
    assert!(shell.screens()[0].tree.image_effect_state(fx).is_none());
}

#[test]
fn set_value_image_frame_updates_only_value_image_widgets() {
    let mut shell = synthetic_shell(
        0x1015_0202,
        "[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=400\n\
Height=300\n\
[ValImg]\n\
._WndType=WndValueImage\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=32\n\
Height=32\n\
Image=v.spr\n\
Value=0\n\
[PlainImg]\n\
._WndType=WndImage\n\
._Parent=Main\n\
Left=50\n\
Top=10\n\
Width=32\n\
Height=32\n\
Image=a.spr\n",
    );
    assert!(shell.open(0x1015_0202));

    let screen = &mut shell.screens_mut()[0];
    let val_id = screen.tree.find("ValImg").unwrap();
    let plain_id = screen.tree.find("PlainImg").unwrap();

    assert!(screen.set_value_image_frame(val_id, 5));
    assert_eq!(
        image_spec(screen.tree.widget(val_id).unwrap())
            .unwrap()
            .key
            .frame,
        5
    );

    assert!(!screen.set_value_image_frame(plain_id, 5));
    assert!(!screen
        .tree
        .widget(plain_id)
        .unwrap()
        .props
        .contains("Value"));
}
