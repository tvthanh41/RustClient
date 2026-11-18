//! Integration tests for `SpriteAnimator`, anchor positioning modes, and UV clipping.

use jx2_render::{
    ClipRect, SprFile, SpriteAnchorMode, SpriteAnimator, SpriteQuadOptions, DEFAULT_TICK_MS,
};
use jx2_vfs::PakArchive;
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_ac1_animator_with_real_sprites() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return;
    }

    // 1. Single-direction sprite: spr.pak (0x022986ad, 3 frames, 1 dir)
    let spr_pak = PakArchive::open(client_path.join("data").join("spr.pak")).unwrap();
    let entry_a = spr_pak.find_entry(0x022986ad).unwrap();
    let spr_a = SprFile::parse(&spr_pak.read_entry(entry_a).unwrap()).unwrap();

    let mut anim_a = SpriteAnimator::from_spr(&spr_a);
    assert_eq!(anim_a.directions(), 1);
    assert_eq!(anim_a.frames_per_dir(), 3);
    assert_eq!(anim_a.current_frame_index(), 0);

    // Any direction mapping defaults to 0
    anim_a.set_direction(99);
    assert_eq!(anim_a.current_direction(), 0);
    anim_a.set_direction_from_64(32);
    assert_eq!(anim_a.current_direction(), 0);

    // Advance 3 frames
    anim_a.tick(DEFAULT_TICK_MS);
    assert_eq!(anim_a.current_frame_index(), 1);
    anim_a.tick(DEFAULT_TICK_MS);
    assert_eq!(anim_a.current_frame_index(), 2);
    anim_a.tick(DEFAULT_TICK_MS);
    assert_eq!(anim_a.current_frame_index(), 0); // Looped

    // 2. Multi-direction sprite: resource.pak (0x000fc809, 60 frames, 3 dirs, 20 frames/dir)
    let res_pak = PakArchive::open(client_path.join("data").join("resource.pak")).unwrap();
    let entry_c = res_pak.find_entry(0x000fc809).unwrap();
    let spr_c = SprFile::parse(&res_pak.read_entry(entry_c).unwrap()).unwrap();

    let mut anim_c = SpriteAnimator::from_spr(&spr_c);
    assert_eq!(anim_c.directions(), 3);
    assert_eq!(anim_c.frames_per_dir(), 20);

    // Direction 0: frames 0..20
    anim_c.set_direction(0);
    anim_c.set_local_frame(0);
    assert_eq!(anim_c.current_frame_index(), 0);
    anim_c.set_local_frame(19);
    assert_eq!(anim_c.current_frame_index(), 19);

    // Direction 1: frames 20..40
    anim_c.set_direction(1);
    anim_c.set_local_frame(0);
    assert_eq!(anim_c.current_frame_index(), 20);
    anim_c.set_local_frame(10);
    assert_eq!(anim_c.current_frame_index(), 30);

    // Direction 2: frames 40..60
    anim_c.set_direction(2);
    anim_c.set_local_frame(19);
    assert_eq!(anim_c.current_frame_index(), 59);
}

#[test]
fn test_ac2_anchor_modes_with_real_frame_headers() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return;
    }

    let spr_pak = PakArchive::open(client_path.join("data").join("spr.pak")).unwrap();
    let entry = spr_pak.find_entry(0x022986ad).unwrap();
    let spr = SprFile::parse(&spr_pak.read_entry(entry).unwrap()).unwrap();
    let frame_header = spr.frame_header(0).unwrap();

    let anim = SpriteAnimator::from_spr(&spr);
    let pos = (500.0, 400.0);
    let scale = (1.5, 1.5);

    // 1. RefSpot
    let q_ref = anim
        .compute_quad(&frame_header, pos, scale, SpriteAnchorMode::RefSpot, None)
        .expect("Must compute RefSpot quad");
    let exp_x_ref =
        pos.0 - (spr.header.center_x as f32) * scale.0 + (frame_header.offset_x as f32) * scale.0;
    let exp_y_ref =
        pos.1 - (spr.header.center_y as f32) * scale.1 + (frame_header.offset_y as f32) * scale.1;
    assert_eq!(q_ref.x0, exp_x_ref);
    assert_eq!(q_ref.y0, exp_y_ref);
    assert_eq!(q_ref.x1, exp_x_ref + (frame_header.width as f32) * scale.0);
    assert_eq!(q_ref.y1, exp_y_ref + (frame_header.height as f32) * scale.1);

    // 2. DirectTopLeft
    let q_top = anim
        .compute_quad(
            &frame_header,
            pos,
            scale,
            SpriteAnchorMode::DirectTopLeft,
            None,
        )
        .expect("Must compute DirectTopLeft quad");
    assert_eq!(q_top.x0, pos.0);
    assert_eq!(q_top.y0, pos.1);
    assert_eq!(q_top.x1, pos.0 + (frame_header.width as f32) * scale.0);
    assert_eq!(q_top.y1, pos.1 + (frame_header.height as f32) * scale.1);

    // 3. FrameOffsetOnly
    let q_off = anim
        .compute_quad(
            &frame_header,
            pos,
            scale,
            SpriteAnchorMode::FrameOffsetOnly,
            None,
        )
        .expect("Must compute FrameOffsetOnly quad");
    let exp_x_off = pos.0 + frame_header.offset_x as f32;
    let exp_y_off = pos.1 + frame_header.offset_y as f32;
    assert_eq!(q_off.x0, exp_x_off);
    assert_eq!(q_off.y0, exp_y_off);
    assert_eq!(q_off.x1, exp_x_off + (frame_header.width as f32) * scale.0);
    assert_eq!(q_off.y1, exp_y_off + (frame_header.height as f32) * scale.1);
}

#[test]
fn test_ac3_clip_rect_partial_and_culling() {
    let anim = SpriteAnimator::new(1, 1, 1, (0, 0));
    let frame_header = jx2_render::SprFrameHeader {
        width: 100,
        height: 100,
        offset_x: 0,
        offset_y: 0,
    };

    let pos = (100.0, 100.0);
    let scale = (1.0, 1.0);
    let base_uv = (0.1, 0.2, 0.9, 0.8);

    // Quad spans [100, 100] -> [200, 200]
    // Clip rect cuts 50% from right (right = 150)
    let clip = ClipRect::new(0.0, 0.0, 150.0, 300.0);
    let quad = anim
        .compute_quad_ext(
            &frame_header,
            &SpriteQuadOptions {
                pos,
                scale,
                anchor: SpriteAnchorMode::DirectTopLeft,
                uv: base_uv,
                clip: Some(&clip),
                ..Default::default()
            },
        )
        .expect("Must compute clipped quad");

    assert_eq!(quad.x0, 100.0);
    assert_eq!(quad.x1, 150.0);
    assert_eq!(quad.y0, 100.0);
    assert_eq!(quad.y1, 200.0);

    // UVs: horizontal span was 0.1..0.9 (width 0.8), clipped to 50% -> 0.1..0.5
    assert!((quad.u0 - 0.1).abs() < 1e-5);
    assert!((quad.u1 - 0.5).abs() < 1e-5);
    assert!((quad.v0 - 0.2).abs() < 1e-5);
    assert!((quad.v1 - 0.8).abs() < 1e-5);

    // Culling test: clip completely outside
    let clip_culled = ClipRect::new(250.0, 0.0, 300.0, 300.0);
    assert!(anim
        .compute_quad_ext(
            &frame_header,
            &SpriteQuadOptions {
                pos,
                scale,
                anchor: SpriteAnchorMode::DirectTopLeft,
                uv: base_uv,
                clip: Some(&clip_culled),
                ..Default::default()
            },
        )
        .is_none());
}
