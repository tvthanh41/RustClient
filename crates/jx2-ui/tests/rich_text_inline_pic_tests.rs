mod common;

use std::io::Write;

use common::tree_from;
use jx2_ui::render::SpriteDimensions;
use jx2_ui::widgets::edit::FixedMetrics;
use jx2_ui::{
    build_draw_list_with_inline_pics, InlinePicAtlas, InlinePicEntry, InlinePicSizeTable, RectI,
    SpriteKey, UiTree, DYNAMIC_PIC_BASE_INDEX,
};

const GBK_SPRITE: &[u8] = b"\\UImage\\\xcd\xad\xb0\xe5.spr";
const BOUNDS: RectI = RectI::new(11, 17, 100, 36);

fn rich_text_tree() -> UiTree {
    tree_from(
        "[Main]\nWidth=160\nHeight=100\n\
         [Rich]\n._WndType=WndRichText\n._Parent=Main\nLeft=11\nTop=17\nWidth=100\nHeight=36\n\
         $Text=A<pic=0>B<pic=999>\n",
    )
}

fn gbk_atlas() -> InlinePicAtlas {
    let mut ini = b"[List]\r\nCount=1\r\n[Face1]\r\nSpr=".to_vec();
    ini.extend_from_slice(GBK_SPRITE);
    InlinePicAtlas::parse_ini_bytes(&ini)
}

#[test]
fn inline_pic_atlas_parses_face_sections_and_index_split() {
    let mut ini = b"[List]\r\nCount=62\r\n[Face1]\r\nSpr=\\UImage\\a.spr\r\nFrame=2\r\n".to_vec();
    for number in 2..=60 {
        write!(ini, "[Face{number}]\r\nSpr=\\UImage\\f.spr\r\n").unwrap();
    }
    ini.extend_from_slice(b"[Face61]\r\nSpr=");
    ini.extend_from_slice(GBK_SPRITE);
    ini.extend_from_slice(b"\r\nFrame=-1\r\n[Face62]\r\nSpr=\\UImage\\b.spr\r\n");
    let mut atlas = InlinePicAtlas::parse_ini_bytes(&ini);
    let dynamic = InlinePicEntry {
        spr: "dynamic.spr".into(),
        spr_gbk: b"dynamic.spr".to_vec(),
        frame: Some(4),
    };
    assert_eq!(atlas.push_dynamic(dynamic.clone()), DYNAMIC_PIC_BASE_INDEX);

    assert_eq!(atlas.static_len(), 62);
    let (first, is_dynamic) = atlas.resolve(0).unwrap();
    assert!(!is_dynamic);
    assert_eq!(first.spr, "\\UImage\\a.spr");
    assert_eq!(first.frame, Some(2));
    let (gbk, is_dynamic) = atlas.resolve(60).unwrap();
    assert!(!is_dynamic);
    assert_eq!(gbk.spr, "\\UImage\\铜板.spr");
    assert_eq!(gbk.spr_gbk, GBK_SPRITE);
    assert_eq!(gbk.frame, None);
    assert_eq!(gbk.sprite_key(), SpriteKey::from_path_bytes(GBK_SPRITE, 0));
    assert_eq!(atlas.resolve(0x1000), Some((&dynamic, true)));
    assert!(atlas.resolve(999).is_none());
    assert!(atlas.resolve(0x1001).is_none());

    let incomplete = InlinePicAtlas::parse_ini(
        "[List]\r\nCount=3\r\n[Face1]\r\nSpr=a.spr\r\n[Face2]\r\nFrame=0\r\n[Face3]\r\nSpr=c.spr\r\n",
    );
    assert_eq!(incomplete.static_len(), 1);
}

#[test]
fn rich_text_inline_pic_emits_quad_with_gbk_key_and_reserves_layout() {
    let atlas = gbk_atlas();
    let metrics = FixedMetrics { per_char: 6 };
    let mut sizes = InlinePicSizeTable::default();
    sizes.insert(0, 24.0, 24.0);
    let list =
        build_draw_list_with_inline_pics(&rich_text_tree(), 0, &metrics, Some((&atlas, &sizes)));

    let quads: Vec<_> = list.quads().collect();
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].key, atlas.resolve(0).unwrap().0.sprite_key());
    assert_eq!(quads[0].key, SpriteKey::from_path_bytes(GBK_SPRITE, 0));
    assert_eq!(quads[0].dst, RectI::new(BOUNDS.x + 6, BOUNDS.y, 24, 24));
    assert_eq!(quads[0].scissor, BOUNDS);
    assert_eq!(list.stats.quads, 1);
}

struct MissingDimensions;

impl SpriteDimensions for MissingDimensions {
    fn canvas_size(&mut self, _hash: u32) -> Option<(u16, u16)> {
        None
    }
}

#[test]
fn missing_inline_pic_sprite_skips_cleanly_without_panic() {
    let atlas = gbk_atlas();
    let sizes = atlas.measure_sizes(&mut MissingDimensions);
    assert!(sizes.is_empty());
    let metrics = FixedMetrics { per_char: 6 };
    let list =
        build_draw_list_with_inline_pics(&rich_text_tree(), 0, &metrics, Some((&atlas, &sizes)));
    assert_eq!(list.quads().count(), 0);
    assert_eq!(list.texts().count(), 1);
}
