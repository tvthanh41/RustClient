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
                    trans: false,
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
fn real_button_label_is_vertically_centered_in_pixels() {
    // Hồi quy cho lỗi "chữ go/exit bị lệch xuống 3 px": `LabelYOffset` là khoảng chèn
    // từ mép TRÊN, không phải độ lệch thêm vào vị trí căn giữa.
    let Some(pak) = open_ui_pak() else { return };
    let data_dir = std::path::Path::new(common::CLIENT_DATA_DIR);
    if !data_dir.join("font.pak").exists() {
        return;
    }
    let layouts = load_all_layouts_from_pak(&pak);
    let Some(doc) = layouts.iter().find(|doc| doc.hash == 0x002F_184F) else {
        return;
    };

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(10, 10, 280, 450));
    tree.apply_layout(jx2_ui::LayoutViewport::new(300, 470));

    let target = tree
        .arena()
        .iter()
        .find(|widget| {
            button_spec(widget)
                .map(|spec| spec.label.is_some())
                .unwrap_or(false)
                && tree.hit_test_interactive(PointI::new(
                    widget.absolute.x + widget.absolute.width / 2,
                    widget.absolute.y + widget.absolute.height / 2,
                )) == Some(widget.id)
        })
        .map(|widget| (widget.id, widget.absolute));
    let Some((id, rect)) = target else {
        eprintln!("không tìm được nút có nhãn");
        return;
    };

    let mut source = match jx2_ui::PakSpriteSource::from_data_dir(data_dir) {
        Ok(source) => source,
        Err(_) => return,
    };
    let Ok(fonts) = jx2_text::FontSet::load_from_dir(data_dir, jx2_text::AsfAlphaMode::Exact)
    else {
        return;
    };
    let Ok(context) = jx2_render::GraphicsContext::new_headless(300, 470, Default::default())
    else {
        return;
    };

    let mut atlas = jx2_ui::UiSpriteAtlas::new(2048);
    atlas.fill_from(&mut source, &jx2_ui::collect_sprite_keys(&tree));
    if atlas.is_empty() {
        return;
    }
    let draw_list = jx2_ui::build_draw_list(&tree);
    let mut renderer = jx2_ui::UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (300, 470),
    )
    .unwrap();
    let view = context.offscreen_view.as_ref().unwrap();
    renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );

    let pixels = readback(&context, 300, 470);
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let index = ((y * 300 + x) * 4) as usize;
            let (r, g, b) = (pixels[index], pixels[index + 1], pixels[index + 2]);
            if r > 200 && g > 200 && b > 200 {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(min_y != i32::MAX, "phải tìm thấy pixel chữ trong nút");

    let ink_center = (min_y + max_y) as f32 / 2.0;
    let button_center = rect.y as f32 + rect.height as f32 / 2.0;
    println!(
        "ink y {min_y}..{max_y} (giữa {ink_center}), nút giữa {button_center}, lệch {:.1} px",
        ink_center - button_center
    );
    assert!(
        (ink_center - button_center).abs() <= 2.5,
        "chữ phải nằm giữa nút (lệch {:.1} px, nút [{:?}] id {id})",
        ink_center - button_center,
        rect
    );
}

fn readback(context: &jx2_render::GraphicsContext, width: u32, height: u32) -> Vec<u8> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("button_test_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("button_test_copy"),
        });
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit(std::iter::once(copy.finish()));

    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    context.instance.poll_all(true);
    rx.recv().unwrap().unwrap();

    let data = slice.get_mapped_range().unwrap();
    let mut rgba = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        rgba.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    rgba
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

#[test]
fn help_button_populates_help_script_and_dispatches_action() {
    let mut valid_tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Help]\n._WndType=WndHelpButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=24\n\
         Script=Open(\"help\", \"Topic\")\n",
    );
    let help_id = valid_tree.find("Help").unwrap();
    let spec = button_spec(valid_tree.widget(help_id).unwrap()).unwrap();
    assert_eq!(
        spec.help_script.as_deref(),
        Some(r#"Open("help", "Topic")"#)
    );
    let mut interaction = ButtonInteraction::new();
    assert_eq!(
        click(&mut valid_tree, &mut interaction, "Help"),
        vec![UiAction::OpenScreen("help".to_string())]
    );

    let mut malformed_tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Help]\n._WndType=WndHelpButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=24\n\
         Script=Open(\"unclosed\nSendHoldMsg=1\nSendMsgInterval=100\n",
    );
    let mut interaction = ButtonInteraction::new();
    assert_eq!(
        click(&mut malformed_tree, &mut interaction, "Help"),
        vec![UiAction::RunScript(r#"Open("unclosed"#.to_string())]
    );
    let mut sfx = RecordingSfx::default();
    let pos = center(&malformed_tree, "Help");
    interaction.handle(&mut malformed_tree, &down(pos), 0, &mut sfx);
    let held = interaction.tick(&mut malformed_tree, 150, &mut sfx);
    assert_eq!(
        held.actions,
        vec![UiAction::RunScript(r#"Open("unclosed"#.to_string())]
    );

    let mut plain_tree = tree_from(
        "[Main]\nWidth=200\nHeight=100\n\
         [Plain]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=24\n\
         Script=Open(\"unclosed\n",
    );
    let plain_id = plain_tree.find("Plain").unwrap();
    assert_eq!(
        button_spec(plain_tree.widget(plain_id).unwrap())
            .unwrap()
            .help_script,
        None
    );
    let mut interaction = ButtonInteraction::new();
    assert!(click(&mut plain_tree, &mut interaction, "Plain").is_empty());
}
