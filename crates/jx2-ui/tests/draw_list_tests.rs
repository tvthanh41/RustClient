//! Kiểm thử draw list thuần CPU (không cần GPU).

mod common;

use common::tree_from;
use jx2_ui::render::{
    build_draw_list, build_draw_list_at, collect_sprite_keys, resolve_thumb_button, DrawItem,
    SpriteKey,
};
use jx2_ui::widgets::scroll::{scroll_bar_spec, ScrollAxis, ScrollModel};
use jx2_ui::{RectI, UiTree, WidgetFlags, WidgetState};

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
fn thumb_button_resolves_to_scroll_thumb_position() {
    let tree = tree_from(
        "[Main]\nWidth=300\nHeight=320\nImage=bg.spr\n\
         [scrollData]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=20\nTop=20\nWidth=15\nHeight=200\n\
         Min=0\nMax=100\nPageSize=10\nSlideBegin=0\nSlideEnd=200\n\
         [scrollData_Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=0\nTop=0\nWidth=15\nHeight=15\nImage=thumb.spr\n",
    );
    let bar = tree.find("scrollData").unwrap();
    let button = tree.find("scrollData_Btn").unwrap();
    let mut model = scroll_bar_spec(tree.widget(bar).unwrap()).unwrap().model();

    let (resolved, delta) =
        resolve_thumb_button(&tree, bar, &model).expect("phải tìm thấy nút `*_Btn`");
    assert_eq!(resolved, button);
    assert_eq!(
        delta,
        (20, 20),
        "nút dời từ góc cửa sổ (0,0) tới đầu thanh cuộn (20,20) khi pos=0"
    );

    model.set_pos(model.max_pos());
    let (_, delta_bottom) = resolve_thumb_button(&tree, bar, &model).unwrap();
    assert!(
        delta_bottom.1 > delta.1,
        "cuộn xuống ⇒ nút thumb dời xuống: {delta:?} → {delta_bottom:?}"
    );

    // Thanh cuộn không hoạt động ⇒ không có thumb/nút thumb.
    let idle = ScrollModel::new(0, 0, 1, (0, 200), ScrollAxis::Vertical);
    assert!(resolve_thumb_button(&tree, bar, &idle).is_none());

    // Không có nút `*_Btn` ⇒ trả None để tầng vẽ dùng khối SOLID.
    let plain = tree_from(
        "[Main]\nWidth=300\nHeight=320\n\
         [scrollData]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=20\nTop=20\nWidth=15\nHeight=200\n\
         Min=0\nMax=100\nPageSize=10\nSlideBegin=0\nSlideEnd=200\n",
    );
    let plain_bar = plain.find("scrollData").unwrap();
    let plain_model = scroll_bar_spec(plain.widget(plain_bar).unwrap())
        .unwrap()
        .model();
    assert!(resolve_thumb_button(&plain, plain_bar, &plain_model).is_none());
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
         [Value]\n._WndType=WndText\n._Parent=Main\nWidth=80\nHeight=20\n$PrefixText=Tên: \n$Text=Kiếm\n",
    );
    assert_eq!(texts(&tree), vec!["Tên: Kiếm".to_string()]);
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
