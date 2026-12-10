//! Kiểm thử draw list thuần CPU (không cần GPU).

mod common;

use common::tree_from;
use jx2_ui::render::{
    build_draw_list, build_draw_list_at, collect_sprite_keys, cooldown_sweep_fan_points, DrawItem,
    DrawList, SpriteKey, UiCooldownSweep, UiRenderer, UiSpriteAtlas,
};
use jx2_ui::{RectI, UiTree, WidgetFlags, WidgetId, WidgetState};

fn quad_keys(tree: &UiTree) -> Vec<SpriteKey> {
    build_draw_list(tree).quads().map(|quad| quad.key).collect()
}

fn texts(tree: &UiTree) -> Vec<String> {
    build_draw_list(tree)
        .texts()
        .map(|cmd| cmd.text.to_string())
        .collect()
}

#[test]
fn draw_order_is_declaration_order_parent_first() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nImage=panel.spr\n\
         [A]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=a.spr\n\
         [B]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=b.spr\n",
    );
    let keys = quad_keys(&tree);
    assert_eq!(keys.len(), 3, "Main + A + B đều có Image");
    assert_eq!(
        keys,
        vec![
            SpriteKey::from_path("panel.spr", 0),
            SpriteKey::from_path("a.spr", 0),
            SpriteKey::from_path("b.spr", 0),
        ],
        "cha vẽ trước con, anh em theo thứ tự khai báo"
    );
}

#[test]
fn hidden_and_dummy_subtrees_are_not_drawn() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nImage=panel.spr\n\
         [Hidden]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=h.spr\nHide=1\n\
         [HiddenChild]\n._WndType=WndImage\n._Parent=Hidden\nWidth=10\nHeight=10\nImage=hc.spr\n\
         [Dummy]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=d.spr\nDummyWnd=1\n",
    );
    let list = build_draw_list(&tree);
    assert_eq!(list.quads().count(), 1, "chỉ còn nền của Main");
    assert!(list.stats.skipped_hidden >= 2);
}

#[test]
fn zero_size_image_still_emits_quad_for_natural_size() {
    // `KWndImage::Init` lấy kích thước gốc của `.spr` khi `Width=0`/`Height=0`
    // (64 widget thật trong `ui.pak`) ⇒ draw list **phải** phát quad, renderer sẽ
    // dùng `entry.width/height` thay cho `dst` rỗng.
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nImage=panel.spr\n\
         [Empty]\n._WndType=WndImage\n._Parent=Main\nWidth=0\nHeight=0\nImage=e.spr\n",
    );
    let list = build_draw_list(&tree);
    assert_eq!(list.quads().count(), 2, "widget ảnh 0×0 vẫn phải được phát");
    let empty = list
        .quads()
        .find(|quad| quad.key == SpriteKey::from_path("e.spr", 0))
        .expect("quad của widget 0×0");
    assert_eq!(empty.dst.width, 0);
    assert!(!empty.stretch, "không có Strentch ⇒ không co giãn");
    assert_eq!(
        list.stats.skipped_clipped, 0,
        "không bị loại vì kích thước 0"
    );
}

#[test]
fn jigsaw2_keeps_segment_as_source_rect() {
    let tree = tree_from(
        "[Main]\nWidth=470\nHeight=400\nImage=main.spr\nStrentch=0\n\
         [Panel]\n._WndType=Jigsaw2\n._Parent=Main\nLeft=0\nTop=0\nWidth=470\nHeight=400\n\
         Image=main.spr\nStrentch=0\nSegment=30,30,480,300\n",
    );
    let list = build_draw_list(&tree);
    let panel = list
        .quads()
        .find(|quad| quad.widget == tree.find("Panel").unwrap())
        .expect("Jigsaw2 phải phát quad");
    assert_eq!(panel.src, Some(RectI::new(30, 30, 480, 300)));
    assert!(!panel.stretch);
    assert_eq!(
        panel.dst,
        RectI::new(0, 0, 470, 400),
        "Jigsaw2 giữ nguyên khung widget, không bị ép theo kích thước .spr"
    );
}

#[test]
fn scissor_follows_clipping_parent() {
    let tree = tree_from(
        "[Main]\nLeft=10\nTop=20\nWidth=200\nHeight=100\nImage=panel.spr\n\
         [Scroll]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=5\nTop=5\nWidth=50\nHeight=40\n\
         [Row]\n._WndType=WndImage\n._Parent=Scroll\nLeft=10\nTop=0\nWidth=20\nHeight=20\nImage=r.spr\n",
    );
    let list = build_draw_list(&tree);
    let main = tree.find("Main").unwrap();
    let scroll = tree.find("Scroll").unwrap();

    let row_quad = list
        .quads()
        .find(|quad| quad.key == SpriteKey::from_path("r.spr", 0))
        .expect("Row phải có quad (bị cắt khi vẽ, không bị bỏ)");
    let expected = tree
        .widget(main)
        .unwrap()
        .absolute
        .intersect(&tree.widget(scroll).unwrap().absolute);
    assert_eq!(
        row_quad.scissor, expected,
        "con của scroll panel bị cắt theo khung panel ∩ khung cha"
    );
    assert_eq!(expected, RectI::new(15, 25, 50, 40));

    let root_quad = list
        .quads()
        .find(|quad| quad.key == SpriteKey::from_path("panel.spr", 0))
        .unwrap();
    assert_eq!(
        root_quad.scissor,
        RectI::UNBOUNDED,
        "gốc KHÔNG tự cắt theo khung cửa sổ (clip chỉ do lớp CLIPS_CHILDREN); \
         tầng GPU kẹp theo viewport"
    );
}

#[test]
fn text_uses_expected_source_keys() {
    let tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [Label]\n._WndType=WndText\n._Parent=Main\nWidth=100\nHeight=20\n$Text=Xin chào\n\
         [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nWidth=40\nHeight=20\n$Label=go\n\
         [Plain]\n._WndType=WndButton\n._Parent=Main\nWidth=20\nHeight=20\n$Label=icon-only\n\
         [Rich]\n._WndType=WndRichText\n._Parent=Main\nWidth=100\nHeight=20\n$Text=<color=red>đỏ<color>\n\
         [Edit]\n._WndType=WndEdit\n._Parent=Main\nWidth=100\nHeight=20\n$Text=nhập\n\
         [Empty]\n._WndType=WndText\n._Parent=Main\nWidth=100\nHeight=20\n$Text=\n",
    );
    let all = texts(&tree);
    assert!(all.contains(&"Xin chào".to_string()));
    assert!(all.contains(&"go".to_string()));
    assert!(all.contains(&"icon-only".to_string()));
    assert!(all.contains(&"nhập".to_string()));
    assert!(
        !all.iter().any(|text| text.is_empty()),
        "chuỗi rỗng không sinh lệnh vẽ"
    );
}

#[test]
fn prefix_text_is_joined_before_main_text() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Value]\n._WndType=WndPrefixText\n._Parent=Main\nWidth=80\nHeight=20\n$PrefixText=Tên: \n$Text=Kiếm\n",
    );
    assert_eq!(texts(&tree), vec!["Tên: Kiếm".to_string()]);
}

#[test]
fn wnd_text_ignores_prefix_text() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Name0]\n._WndType=WndText\n._Parent=Main\nWidth=80\nHeight=20\n$PrefixText=Tên\n$Text=cbtest\n",
    );
    assert_eq!(texts(&tree), vec!["cbtest".to_string()]);
}

#[test]
fn button_frame_follows_state() {
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=40\nHeight=20\n\
         Image=btn.spr\nUp=0\nDown=1\nOver=2\nOverFrame=3\nDisableFrame=-1\n",
    );
    let btn = tree.find("Btn").unwrap();
    assert_eq!(
        quad_keys(&tree),
        vec![SpriteKey::from_path("btn.spr", 0)],
        "trạng thái thường dùng Up"
    );

    tree.widget_mut(btn).unwrap().state = WidgetState::Hover;
    assert_eq!(quad_keys(&tree), vec![SpriteKey::from_path("btn.spr", 2)]);

    tree.widget_mut(btn).unwrap().state = WidgetState::Pressed;
    assert_eq!(quad_keys(&tree), vec![SpriteKey::from_path("btn.spr", 1)]);

    let mut flags = tree.widget(btn).unwrap().flags;
    flags.insert(WidgetFlags::DISABLED);
    tree.widget_mut(btn).unwrap().flags = flags;
    assert_eq!(
        quad_keys(&tree),
        vec![SpriteKey::from_path("btn.spr", 0)],
        "DisableFrame=-1 ⇒ quay về Up, không dùng Down/Over"
    );
}

#[test]
fn disabled_button_uses_disable_frame_when_present() {
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=40\nHeight=20\n\
         Image=btn.spr\nUp=0\nDisableFrame=4\n",
    );
    let btn = tree.find("Btn").unwrap();
    let mut flags = tree.widget(btn).unwrap().flags;
    flags.insert(WidgetFlags::DISABLED);
    tree.widget_mut(btn).unwrap().flags = flags;
    assert_eq!(quad_keys(&tree), vec![SpriteKey::from_path("btn.spr", 4)]);
}

#[test]
fn negative_frame_is_clamped_to_zero() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Img]\n._WndType=WndImage\n._Parent=Main\nWidth=20\nHeight=20\nImage=x.spr\nFrame=-5\n",
    );
    assert_eq!(quad_keys(&tree), vec![SpriteKey::from_path("x.spr", 0)]);
}

#[test]
fn text_style_properties_are_carried() {
    let tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [T]\n._WndType=WndText\n._Parent=Main\nLeft=5\nTop=6\nWidth=100\nHeight=20\n\
         Font=16\nColor=166,255,202\nBorderColor=0,0,0\nHAlign=1\nVAlign=2\nMultiLine=1\nRowSpace=2\n$Text=abc\n",
    );
    let cmd = build_draw_list(&tree)
        .texts()
        .next()
        .cloned()
        .expect("phải có lệnh chữ");
    assert_eq!(cmd.text.as_ref(), "abc");
    assert_eq!(cmd.font, 16);
    assert_eq!(cmd.color, [166, 255, 202]);
    assert_eq!(cmd.border, Some([0, 0, 0]));
    assert_eq!(cmd.h_align, 1);
    assert_eq!(cmd.v_align, 2);
    assert!(cmd.multiline);
    assert_eq!(cmd.row_space, 2);
    assert_eq!(cmd.rect, RectI::new(5, 6, 100, 20));
}

#[test]
fn collect_sprite_keys_includes_every_state_frame() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=40\nHeight=20\nImage=btn.spr\n\
         Up=0\nDown=1\nOver=2\nOverFrame=3\nDisableFrame=4\nFrame=5\n\
         [Hidden]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=hidden.spr\nHide=1\n",
    );
    let keys = collect_sprite_keys(&tree);
    let frames: Vec<u16> = keys
        .iter()
        .filter(|key| key.hash == SpriteKey::from_path("btn.spr", 0).hash)
        .map(|key| key.frame)
        .collect();
    assert_eq!(frames, vec![0, 1, 2, 3, 4, 5], "gồm mọi khung trạng thái");
    assert!(
        !keys
            .iter()
            .any(|key| key.hash == SpriteKey::from_path("hidden.spr", 0).hash),
        "widget ẩn không cần nạp sprite"
    );
}

#[test]
fn draw_list_is_deterministic() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nImage=p.spr\n\
         [T]\n._WndType=WndText\n._Parent=Main\nWidth=40\nHeight=20\n$Text=a\n",
    );
    let first = build_draw_list(&tree);
    let second = build_draw_list(&tree);
    assert_eq!(first.items, second.items);
}

#[test]
fn sprite_key_uses_raw_gbk_bytes_for_hashing() {
    let gbk = jx2_text::utf8_to_gbk("\\UImage\\第三版\\x.spr").expect("GBK");
    let mut ini = Vec::new();
    ini.extend_from_slice(
        b"[Main]\nWidth=10\nHeight=10\n[Img]\n._WndType=WndImage\n._Parent=Main\nWidth=10\nHeight=10\nImage=",
    );
    ini.extend_from_slice(&gbk);
    ini.extend_from_slice(b"\n");
    let tree = UiTree::from_layout(&jx2_ui::parse_layout(&ini, 1));
    let keys = quad_keys(&tree);
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].hash, jx2_vfs::hash_bytes(&gbk));
}

#[test]
fn stats_count_skips() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nImage=p.spr\n\
         [H]\n._Parent=Main\nWidth=10\nHeight=10\nHide=1\n\
         [Z]\n._Parent=Main\nWidth=0\nHeight=0\nImage=z.spr\n\
         [T]\n._WndType=WndText\n._Parent=Main\nWidth=40\nHeight=20\n$Text=x\n",
    );
    let list = build_draw_list(&tree);
    assert_eq!(list.stats.visited, 4);
    assert_eq!(
        list.stats.quads, 2,
        "ảnh Width=0 vẫn phát quad (dùng kích thước gốc của .spr)"
    );
    assert_eq!(list.stats.texts, 1);
    assert!(list.stats.skipped_hidden >= 1);
    assert_eq!(
        list.stats.skipped_clipped, 0,
        "không widget nào bị cắt: clip gốc là UNBOUNDED"
    );
}

#[test]
fn moving_image_changes_frame_with_time() {
    let tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [Anim]\n._WndType=WndMovingImage\n._Parent=Main\nWidth=40\nHeight=40\n\
         _Image01=a.spr\n_Image02=b.spr\n_ImageSpeed=100\n_OffsetX=5\n_OffsetY=7\n",
    );
    let first = build_draw_list_at(&tree, 0);
    let second = build_draw_list_at(&tree, 150);

    let first_key = first.quads().next().expect("khung 1").key;
    let second_key = second.quads().next().expect("khung 2").key;
    assert_eq!(first_key, SpriteKey::from_path("a.spr", 0));
    assert_eq!(second_key, SpriteKey::from_path("b.spr", 0));

    let main = tree.find("Main").unwrap();
    let anim = tree.find("Anim").unwrap();
    let expected = tree.widget(anim).unwrap().absolute.translate(5, 7);
    assert_eq!(first.quads().next().unwrap().dst, expected, "áp _OffsetX/Y");
    let _ = main;
}

#[test]
fn collect_sprite_keys_includes_moving_frames() {
    let tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\n\
         [Anim]\n._WndType=WndMovingImage\n._Parent=Main\nWidth=40\nHeight=40\n\
         _Image01=a.spr\n_Image02=b.spr\n_ImageSpeed=100\n",
    );
    let keys = collect_sprite_keys(&tree);
    assert!(keys.contains(&SpriteKey::from_path("a.spr", 0)));
    assert!(keys.contains(&SpriteKey::from_path("b.spr", 0)));
}

#[test]
fn items_keep_interleaved_order_of_sprites_and_text() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=100\nHeight=100\nImage=bg.spr\n\
         [Caption]\n._WndType=WndText\n._Parent=Main\nWidth=100\nHeight=20\n$Text=cap\n\
         [Fg]\n._WndType=WndImage\n._Parent=Main\nWidth=20\nHeight=20\nImage=fg.spr\n",
    );
    let list = build_draw_list(&tree);
    assert_eq!(list.items.len(), 3);
    match &list.items[1] {
        DrawItem::Text(text) => assert_eq!(text.text.as_ref(), "cap"),
        other => panic!("mục giữa phải là chữ, nhận {other:?}"),
    }
    assert!(matches!(list.items[0], DrawItem::Quad(_)));
    assert!(matches!(list.items[2], DrawItem::Quad(_)));
}

#[test]
fn labeled_button_label_is_ellipsized_and_scissored_to_the_button() {
    let btn = "._WndType=WndLabeledBtn\n._Parent=Main\nTop=30\nWidth=57\nHeight=20\nFont=12\n";
    let tree = tree_from(&format!(
        "[Main]\nWidth=300\nHeight=100\n[Tab]\n{btn}Left=170\n$Label=Phó Mật tịch\n[Fit]\n{btn}Left=5\n$Label=Mật tịch\n"
    ));
    let list = build_draw_list(&tree);
    let text_of = |n: &str| {
        let id = tree.find(n).unwrap();
        list.texts().find(|t| t.widget == id).cloned().unwrap()
    };
    let (tab, abs) = (
        text_of("Tab"),
        tree.widget(tree.find("Tab").unwrap()).unwrap().absolute,
    );
    assert_eq!(tab.text.as_ref(), "Phó Mật..");
    assert_eq!((tab.scissor.x, tab.scissor.width), (abs.x, abs.width));
    assert_eq!(text_of("Fit").text.as_ref(), "Mật tịch");
}

#[test]
fn cooldown_sweep_fan_points_counts_and_quadrants() {
    let dst = RectI::new(10, 20, 40, 40);
    let approx =
        |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;

    let p0 = cooldown_sweep_fan_points(dst, 0.0);
    assert_eq!(p0.len(), 7);
    assert!(approx(p0[0], [30.0, 40.0]));
    assert!(approx(*p0.last().unwrap(), [30.0, 20.0]));

    let p0125 = cooldown_sweep_fan_points(dst, 0.125);
    assert_eq!(p0125.len(), 6);
    assert!(approx(*p0125.last().unwrap(), [50.0, 20.0]));

    let p025 = cooldown_sweep_fan_points(dst, 0.25);
    assert_eq!(p025.len(), 6);
    assert!(approx(*p025.last().unwrap(), [50.0, 40.0]));

    let p05 = cooldown_sweep_fan_points(dst, 0.5);
    assert_eq!(p05.len(), 5);
    assert!(approx(*p05.last().unwrap(), [30.0, 60.0]));

    let p075 = cooldown_sweep_fan_points(dst, 0.75);
    assert_eq!(p075.len(), 4);
    assert!(approx(*p075.last().unwrap(), [10.0, 40.0]));

    let p09 = cooldown_sweep_fan_points(dst, 0.9);
    assert_eq!(p09.len(), 3);
    let last09 = *p09.last().unwrap();
    assert!(last09[0] > 10.0 && last09[0] < 30.0);
    assert!((last09[1] - 20.0).abs() < 1e-3);

    assert!(cooldown_sweep_fan_points(dst, 1.0).is_empty());
    assert!(cooldown_sweep_fan_points(dst, 1.5).is_empty());
    assert!(cooldown_sweep_fan_points(dst, f32::NAN).is_empty());
    assert!(cooldown_sweep_fan_points(RectI::new(0, 0, 0, 10), 0.5).is_empty());

    let mut list = DrawList::default();
    let sweep = UiCooldownSweep {
        widget: WidgetId::new(7, 0),
        dst,
        progress: 0.5,
        tint: [0, 0, 0, 128],
        scissor: dst,
    };
    list.items.push(DrawItem::CooldownSweep(sweep.clone()));
    assert_eq!(list.items[0].widget(), WidgetId::new(7, 0));
    assert_eq!(list.cooldown_sweeps().collect::<Vec<_>>(), vec![&sweep]);
}

#[test]
fn cooldown_sweep_headless_renderer_pixel_coverage() {
    let Ok(context) = jx2_render::GraphicsContext::new_headless(64, 64, Default::default()) else {
        return;
    };
    let atlas = UiSpriteAtlas::new(64);
    let fonts = jx2_text::FontSet::default();
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (64, 64),
    )
    .unwrap();
    let view = context.offscreen_view.as_ref().unwrap();

    let render_sweep = |renderer: &mut UiRenderer, progress: f32| -> Vec<u8> {
        let mut list = DrawList::default();
        let full = RectI::new(0, 0, 64, 64);
        let dst = RectI::new(12, 12, 40, 40);
        list.items.push(DrawItem::Quad(jx2_ui::UiQuad {
            widget: WidgetId::new(1, 0),
            key: SpriteKey::SOLID,
            dst: full,
            tint: [255, 255, 255, 255],
            scissor: full,
            stretch: true,
            src: None,
        }));
        list.items.push(DrawItem::CooldownSweep(UiCooldownSweep {
            widget: WidgetId::new(2, 0),
            dst,
            progress,
            tint: [0, 0, 0, 128],
            scissor: full,
        }));
        renderer.draw(
            context.device(),
            context.queue(),
            view,
            &list,
            &atlas,
            Some(wgpu::Color::WHITE),
        );

        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = (64 * 4u32).div_ceil(align) * align;
        let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("sweep_readback"),
            size: u64::from(padded) * 64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder =
            context
                .device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("sweep_copy"),
                });
        encoder.copy_texture_to_buffer(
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
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        context.queue().submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        context.instance.poll_all(true);
        rx.recv().unwrap().unwrap();
        let data = slice.get_mapped_range().unwrap();
        let mut pixels = Vec::with_capacity(64 * 64 * 4);
        for row in 0..64usize {
            let start = row * padded as usize;
            pixels.extend_from_slice(&data[start..start + 64 * 4]);
        }
        drop(data);
        buffer.unmap();
        pixels
    };

    let pixel_r = |pixels: &[u8], x: usize, y: usize| pixels[(y * 64 + x) * 4];

    // At p = 0.5: left half darkened, right half clear white.
    let half_pixels = render_sweep(&mut renderer, 0.5);
    assert!(pixel_r(&half_pixels, 22, 32) < 160);
    assert!(pixel_r(&half_pixels, 42, 32) > 240);

    // At p = 0.25: top-right quadrant clear white, other 3 quadrants darkened.
    let quarter_pixels = render_sweep(&mut renderer, 0.25);
    assert!(pixel_r(&quarter_pixels, 42, 22) > 240);
    assert!(pixel_r(&quarter_pixels, 42, 42) < 160);
    assert!(pixel_r(&quarter_pixels, 22, 42) < 160);
    assert!(pixel_r(&quarter_pixels, 22, 22) < 160);
}
