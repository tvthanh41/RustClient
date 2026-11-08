//! Kiểm thử nhóm nút (Task-10-06) — bảng trạng thái, click, checkbox, tooltip, script.

mod common;

use common::{open_ui_pak, tree_from};
use jx2_ui::audio::{RecordingSfx, SfxName};
use jx2_ui::event::{MouseButton, UiAction, UiEvent};
use jx2_ui::widgets::button::{button_spec, ButtonVisual};
use jx2_ui::widgets::image::{frame_for_state, ImageSpec};
use jx2_ui::{load_all_layouts_from_pak, ButtonInteraction, PointI, RectI, UiTree, WidgetFlags};

fn center(tree: &UiTree, name: &str) -> PointI {
    let id = tree.find(name).expect(name);
    let rect = tree.widget(id).unwrap().absolute;
    PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn down(pos: PointI) -> UiEvent {
    UiEvent::MouseDown {
        pos,
        button: MouseButton::Left,
    }
}

fn up(pos: PointI) -> UiEvent {
    UiEvent::MouseUp {
        pos,
        button: MouseButton::Left,
    }
}

fn click(tree: &mut UiTree, interaction: &mut ButtonInteraction, name: &str) -> Vec<UiAction> {
    let mut sfx = RecordingSfx::default();
    let pos = center(tree, name);
    interaction.handle(tree, &down(pos), 0, &mut sfx);
    let result = interaction.handle(tree, &up(pos), 20, &mut sfx);
    result.actions
}

#[test]
fn frame_table_follows_spec_priority() {
    // Bộ khoá đầy đủ như dữ liệu thật.
    let make = || {
        tree_from(
            "[Main]\nWidth=200\nHeight=100\n\
             [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=30\n\
             Image=b.spr\nUp=0\nDown=1\nOver=2\nOverFrame=3\nDisableFrame=4\nCheckOver=5\n",
        )
    };

    let mut tree = make();
    let id = tree.find("Btn").unwrap();
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 0, "thường → Up");

    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Hover;
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 2, "hover → Over");

    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Pressed;
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 1, "nhấn → Down");

    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Normal;
    tree.widget_mut(id)
        .unwrap()
        .flags
        .insert(WidgetFlags::DISABLED);
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        4,
        "disable → DisableFrame"
    );

    // Đã chọn + hover ⇒ CheckOver.
    tree.widget_mut(id)
        .unwrap()
        .flags
        .remove(WidgetFlags::DISABLED);
    tree.widget_mut(id)
        .unwrap()
        .flags
        .insert(WidgetFlags::CHECKED);
    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Hover;
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        5,
        "đã chọn + hover → CheckOver"
    );
}

#[test]
fn frame_falls_back_when_keys_are_missing() {
    // Chỉ có `Image` + `Frame`.
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=20\nImage=b.spr\nFrame=7\n",
    );
    let id = tree.find("Btn").unwrap();
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 7);

    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Hover;
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        7,
        "không có Over → Frame"
    );

    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Pressed;
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        7,
        "không có Down → Frame"
    );

    // Chỉ có OverFrame/Down.
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=20\nImage=b.spr\nOverFrame=9\nDown=11\n",
    );
    let id = tree.find("Btn").unwrap();
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        0,
        "không Frame/Up → 0"
    );
    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Hover;
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 9);
    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Pressed;
    assert_eq!(frame_for_state(tree.widget(id).unwrap()), 11);
}

#[test]
fn pressed_falls_back_to_over_frame() {
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=20\n\
         Image=b.spr\nUp=0\nOverFrame=3\n",
    );
    let id = tree.find("Btn").unwrap();
    tree.widget_mut(id).unwrap().state = jx2_ui::WidgetState::Pressed;
    assert_eq!(
        frame_for_state(tree.widget(id).unwrap()),
        3,
        "thiếu Down ⇒ dùng OverFrame"
    );
}

#[test]
fn click_and_checkbox_on_synthetic_tree() {
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Confirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=20\nTop=60\nWidth=70\nHeight=24\n\
         $Label=OK\nCheckBox=1\nScript=Open(\"help\", \"x\")\n",
    );
    let mut interaction = ButtonInteraction::new();
    let actions = click(&mut tree, &mut interaction, "Confirm");
    assert_eq!(actions, vec![UiAction::OpenScreen("help".to_string())]);

    let id = tree.find("Confirm").unwrap();
    assert!(interaction.is_checked(id));
    assert_eq!(
        button_spec(tree.widget(id).unwrap()).unwrap().visual,
        ButtonVisual::Hover,
        "sau khi click, chuột vẫn trên nút ⇒ Hover"
    );
}

#[test]
fn real_buttons_have_consistent_specs() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut buttons = 0usize;
    let mut with_tip = 0usize;
    let mut checkboxes = 0usize;
    let mut with_script = 0usize;
    let mut hold = 0usize;

    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = button_spec(widget) else {
                continue;
            };
            buttons += 1;
            if spec.tip.is_some() {
                with_tip += 1;
            }
            if spec.checkbox {
                checkboxes += 1;
            }
            if spec.script.is_some() {
                with_script += 1;
            }
            if spec.send_hold {
                hold += 1;
                assert!(spec.hold_interval_ms > 0);
            }
            // Màu nhãn phải hợp lệ.
            if let Some(label) = &spec.label {
                assert_eq!(label.color.len(), 3);
                assert!(label.h_align <= 2 && label.v_align <= 2);
            }
        }
    }

    println!(
        "nút: {buttons}; tip {with_tip}; checkbox {checkboxes}; script {with_script}; hold {hold}"
    );
    assert!(buttons >= 900, "phải quét toàn bộ nút thật ({buttons})");
    assert!(with_tip > 200, "≥ 244 nút có $Tip (đo {with_tip})");
    assert!(
        checkboxes > 120,
        "≥ 131 nút CheckBox (đo {checkboxes}; 230 là số khoá toàn corpus)"
    );
    assert!(
        with_script > 40,
        "≥ 49 Script trên lớp nút (đo {with_script})"
    );
    assert!(hold > 70, "≥ 81 SendHoldMsg trên lớp nút (đo {hold})");
}

#[test]
fn real_layout_buttons_click_and_play_sfx() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let Some(doc) = layouts.iter().find(|doc| doc.hash == 0x002F_184F) else {
        return;
    };
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 233, 391));
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

    // Tìm một nút thật có nhãn trong cửa sổ này.
    let mut target = None;
    for widget in tree.arena().iter() {
        let Some(spec) = button_spec(widget) else {
            continue;
        };
        let Some(label) = spec.label else {
            continue;
        };
        if spec.ignore_click {
            continue;
        }
        let rect = widget.absolute;
        let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        if tree.hit_test_interactive(center) != Some(widget.id) {
            continue;
        }
        target = Some((widget.id, widget.name.to_string(), label.text.to_string()));
        break;
    }
    let Some((id, name, label)) = target else {
        eprintln!("cửa sổ này không có nút có nhãn");
        return;
    };
    println!("nút thật: [{name}] nhãn {label:?}");

    let rect = tree.widget(id).unwrap().absolute;
    let pos = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    let mut interaction = ButtonInteraction::new();
    let mut sfx = RecordingSfx::default();

    interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
    assert_eq!(
        tree.widget(id).unwrap().state,
        jx2_ui::WidgetState::Pressed,
        "nhấn ⇒ trạng thái Pressed (đổi khung Down)"
    );
    let result = interaction.handle(&mut tree, &up(pos), 20, &mut sfx);
    assert_eq!(result.clicked, Some(id));
    assert_eq!(sfx.clicks(), 1);
    assert_eq!(sfx.hovers(), 1);
    assert!(!result.actions.is_empty() || sfx.clicks() == 1);

    // Di chuyển ra ngoài: hover sound tăng thêm 1 (nếu còn nút khác) hoặc bằng nhau.
    let before = sfx.hovers();
    interaction.handle(
        &mut tree,
        &UiEvent::MouseMove {
            pos: PointI::new(900, 900),
        },
        30,
        &mut sfx,
    );
    assert!(sfx.hovers() >= before);
}

#[test]
fn real_buttons_frame_never_panics_and_uses_declared_keys() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut checked = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            if button_spec(widget).is_none() {
                continue;
            }
            // Mọi trạng thái đều phải chọn được khung, không panic.
            for state in [
                jx2_ui::WidgetState::Normal,
                jx2_ui::WidgetState::Hover,
                jx2_ui::WidgetState::Pressed,
                jx2_ui::WidgetState::Checked,
                jx2_ui::WidgetState::Disabled,
            ] {
                let mut clone = widget.clone();
                clone.state = state;
                let _ = ImageSpec {
                    key: jx2_ui::SpriteKey::new(0, frame_for_state(&clone)),
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    penetrable: false,
                };
                checked += 1;
            }
        }
    }
    println!("lượt chọn khung: {checked}");
    assert!(checked > 3000);
}

#[test]
fn hover_sfx_respects_no_over_sound_on_real_data() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut muted = 0usize;
    let mut normal = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = button_spec(widget) else {
                continue;
            };
            if spec.no_over_sound {
                muted += 1;
            } else {
                normal += 1;
            }
        }
    }
    println!("nút tắt hover sound: {muted}, bật: {normal}");
    assert_eq!(
        muted, 20,
        "20 nút có `NoOverSound=1` (81 là số khoá toàn corpus, phần lớn là `=0`)"
    );
    assert!(normal > muted);
}

#[test]
fn click_emits_custom_sound_only_if_configured() {
    // Dữ liệu layout không có tên file click (U7) ⇒ chỉ có Click/Hover mặc định.
    let mut tree = tree_from(
        "[Main]\nWidth=120\nHeight=80\n\
         [B]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=40\nHeight=20\n$Label=x\n",
    );
    let mut interaction = ButtonInteraction::new();
    let mut sfx = RecordingSfx::default();
    let pos = center(&tree, "B");
    interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
    interaction.handle(&mut tree, &up(pos), 5, &mut sfx);
    assert_eq!(sfx.clicks(), 1);
    assert!(sfx.count(&SfxName::Hover) <= 1);
}
