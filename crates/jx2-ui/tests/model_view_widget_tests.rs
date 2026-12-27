use jx2_ui::widgets::{effect_view_spec, is_interactive_class, is_sprite_class, model_view_spec};
use jx2_ui::{
    behavior_for, parse_layout, Behavior, EffectViewSpec, EffectViewState, ExternalTextureId,
    ModelViewSpec, UiTree, WndClass,
};

#[test]
fn wndmodel_wndmodeldice_wndeffect_classes_and_specs_parse() {
    for (ini_name, variant) in [
        ("WndModel", WndClass::WndModel),
        ("WndModel_Dice", WndClass::WndModelDice),
        ("WndEffect", WndClass::WndEffect),
    ] {
        let parsed = WndClass::from_name(ini_name);
        assert_eq!(parsed, variant, "INI name {ini_name} must parse");
        assert!(parsed.is_known(), "{ini_name} must be known");
        assert_eq!(WndClass::from_name(parsed.name()), variant);
        assert_eq!(parsed.name(), ini_name);
    }

    assert_eq!(behavior_for(&WndClass::WndModel), Behavior::ModelView);
    assert_eq!(behavior_for(&WndClass::WndModelDice), Behavior::ModelView);
    assert_eq!(behavior_for(&WndClass::WndEffect), Behavior::EffectView);

    assert!(is_sprite_class(&WndClass::WndModel));
    assert!(is_sprite_class(&WndClass::WndModelDice));
    assert!(is_sprite_class(&WndClass::WndEffect));

    assert!(is_interactive_class(&WndClass::WndModel));
    assert!(is_interactive_class(&WndClass::WndModelDice));
    assert!(!is_interactive_class(&WndClass::WndEffect));

    let doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          [Model]\n\
          ._WndType=WndModel\n\
          ._Parent=Main\n\
          MeshFile=model/hero.mesh\n\
          MtlFile=model/hero.mtl\n\
          AniFile=model/hero.ani\n\
          DefaultAni=idle\n\
          Scale=1.5\n\
          Rotate=0,90,0\n\
          Translate=1,-2,3.5\n\
          CameraPos=0,10,-20\n\
          CameraLookAt=0,5,0\n\
          [Dice]\n\
          ._WndType=WndModel_Dice\n\
          ._Parent=Main\n\
          [NpcView]\n\
          ._WndType=WndNpcView\n\
          ._Parent=Main\n\
          [Label]\n\
          ._WndType=WndText\n\
          ._Parent=Main\n\
          $Text=hello\n\
          [Fx]\n\
          ._WndType=WndEffect\n\
          ._Parent=Main\n\
          AniPath=fx/a.3e\n\
          AniSpeed=2.5\n\
          [FxDefault]\n\
          ._WndType=WndEffect\n\
          ._Parent=Main\n\
          AniSpeed=0\n",
        100,
    );
    let tree = UiTree::from_layout(&doc);
    let widget = |name: &str| tree.widget(tree.find(name).expect(name)).expect(name);

    let expected_model = ModelViewSpec {
        module_offset: (0, 0),
        module_scale: 1.0,
        background: None,
        mesh_file: Some("model/hero.mesh".to_string()),
        mtl_file: Some("model/hero.mtl".to_string()),
        ani_file: Some("model/hero.ani".to_string()),
        default_ani: Some("idle".to_string()),
        scale: Some(1.5),
        rotate: Some([0.0, 90.0, 0.0]),
        translate: Some([1.0, -2.0, 3.5]),
        camera_pos: Some([0.0, 10.0, -20.0]),
        camera_look_at: Some([0.0, 5.0, 0.0]),
        roll_ani: Vec::new(),
    };
    assert_eq!(model_view_spec(widget("Model")), Some(expected_model));

    let dice_spec = model_view_spec(widget("Dice")).expect("WndModel_Dice yields ModelViewSpec");
    assert_eq!(dice_spec.module_offset, (0, 0));
    assert_eq!(dice_spec.module_scale, 1.0);
    assert_eq!(dice_spec.mesh_file, None);
    assert_eq!(dice_spec.roll_ani, Vec::<String>::new());

    assert!(model_view_spec(widget("NpcView")).is_some());
    assert!(model_view_spec(widget("Label")).is_none());
    assert!(model_view_spec(widget("Fx")).is_none());

    assert_eq!(
        effect_view_spec(widget("Fx")),
        Some(EffectViewSpec {
            ani_path: Some("fx/a.3e".to_string()),
            ani_speed: 2.5,
        })
    );
    let default_fx =
        effect_view_spec(widget("FxDefault")).expect("WndEffect yields EffectViewSpec");
    assert_eq!(default_fx.ani_path, None);
    assert_eq!(default_fx.ani_speed, 1.0);
    assert!(effect_view_spec(widget("Label")).is_none());
    assert!(effect_view_spec(widget("Model")).is_none());

    let state = EffectViewState::new();
    assert_eq!(state.scale, 1.0);
    assert_eq!(state.rotation, 0.0);
    assert_eq!(state.texture, None);
    let state_with_texture = state.with_texture(ExternalTextureId(7));
    assert_eq!(state_with_texture.texture, Some(ExternalTextureId(7)));
}

#[test]
fn wndmodel_dice_roll_ani_pattern_parses() {
    let doc = parse_layout(
        b"[Dice]\n\
          ._WndType=WndModel_Dice\n\
          RollAni_2=b.ani\n\
          RollAni_0=a.ani\n\
          RollAni_1=\n\
          RollAni_abc=ignored\n",
        101,
    );
    let tree = UiTree::from_layout(&doc);
    let widget = tree
        .widget(tree.find("Dice").expect("Dice"))
        .expect("Dice widget");
    let spec = model_view_spec(widget).expect("WndModel_Dice yields ModelViewSpec");
    assert_eq!(spec.roll_ani, vec!["a.ani", "b.ani"]);
}

#[test]
fn model_view_and_effect_view_emit_external_quad() {
    use jx2_ui::shell::loader::LayoutLoader;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{DawnUiShell, DrawItem, ModelViewState, RectI};

    let ini = "[Main]\n\
               ._WndType=WndWindow\n\
               Left=0\n\
               Top=0\n\
               Width=400\n\
               Height=300\n\
               [Model]\n\
               ._WndType=WndModel\n\
               ._Parent=Main\n\
               Left=10\n\
               Top=20\n\
               Width=100\n\
               Height=120\n\
               [Dice]\n\
               ._WndType=WndModel_Dice\n\
               ._Parent=Main\n\
               Left=120\n\
               Top=20\n\
               Width=80\n\
               Height=80\n\
               [Fx]\n\
               ._WndType=WndEffect\n\
               ._Parent=Main\n\
               Left=220\n\
               Top=20\n\
               Width=90\n\
               Height=90\n";
    let doc = parse_layout(ini.as_bytes(), 0x1019);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (400, 300),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0x1019));

    let model_id = shell.screens()[0].tree.find("Model").expect("Model");
    let dice_id = shell.screens()[0].tree.find("Dice").expect("Dice");
    let fx_id = shell.screens()[0].tree.find("Fx").expect("Fx");

    let external_quads = |shell: &DawnUiShell| -> Vec<DrawItem> {
        shell
            .draw_list(0)
            .items
            .into_iter()
            .filter(|item| matches!(item, DrawItem::ExternalQuad { .. }))
            .collect()
    };

    assert_eq!(external_quads(&shell).len(), 0);

    {
        let screen = &mut shell.screens_mut()[0];
        screen.set_model_view(model_id, ModelViewState::new());
        screen.set_effect_view(fx_id, EffectViewState::new());
    }
    assert_eq!(external_quads(&shell).len(), 0);

    {
        let screen = &mut shell.screens_mut()[0];
        screen.set_model_view(
            model_id,
            ModelViewState::new().with_texture(ExternalTextureId(10)),
        );
        screen.set_model_view(
            dice_id,
            ModelViewState::new().with_texture(ExternalTextureId(11)),
        );
        screen.set_effect_view(
            fx_id,
            EffectViewState::new().with_texture(ExternalTextureId(12)),
        );
    }

    let quads = external_quads(&shell);
    assert_eq!(quads.len(), 3);
    let expected = [
        (
            model_id,
            ExternalTextureId(10),
            RectI::new(10, 20, 100, 120),
        ),
        (dice_id, ExternalTextureId(11), RectI::new(120, 20, 80, 80)),
        (fx_id, ExternalTextureId(12), RectI::new(220, 20, 90, 90)),
    ];
    for (item, (widget, texture, dst)) in quads.iter().zip(expected) {
        match item {
            DrawItem::ExternalQuad {
                widget: got_widget,
                texture: got_texture,
                dst: got_dst,
                uv,
                tint,
                scissor,
            } => {
                assert_eq!(*got_widget, widget);
                assert_eq!(*got_texture, texture);
                assert_eq!(*got_dst, dst);
                assert_eq!(*uv, [0.0, 0.0, 1.0, 1.0]);
                assert_eq!(*tint, [255, 255, 255, 255]);
                assert_eq!(*scissor, RectI::UNBOUNDED);
            }
            other => panic!("expected ExternalQuad, got {other:?}"),
        }
    }
}

#[test]
fn remove_subtree_clears_effect_view_state() {
    let doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          Width=400\n\
          Height=300\n\
          [Fx]\n\
          ._WndType=WndEffect\n\
          ._Parent=Main\n\
          Left=220\n\
          Top=20\n\
          Width=90\n\
          Height=90\n",
        0x101A,
    );
    let mut tree = UiTree::from_layout(&doc);
    let fx_id = tree.find("Fx").expect("Fx");
    tree.set_effect_view_state(
        fx_id,
        EffectViewState::new().with_texture(ExternalTextureId(99)),
    );
    assert!(tree.effect_view_state(fx_id).is_some());
    assert!(tree.effect_view_state_mut(fx_id).is_some());

    tree.remove_subtree(fx_id);
    assert!(tree.effect_view_state(fx_id).is_none());
}
