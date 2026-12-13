//! Headless GPU verification for `EntityTextureCache` mipmap chain generation.

use jx2_render::{
    entity_pipeline::downsample_rgba8_2x2, EntityTextureCache, GraphicsContext, RenderConfig,
};

#[test]
fn mipmap_256x256_allocates_9_levels_and_upload_rgba8_stays_at_1() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GPU context");
    let mut cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let rgba_256 = vec![200u8; 256 * 256 * 4];
    cache.upload_rgba8_with_mips(ctx.device(), ctx.queue(), 0x1001, 256, 256, &rgba_256);
    assert_eq!(cache.texture_mip_level_count(0x1001), Some(9));

    let rgba_64 = vec![180u8; 64 * 64 * 4];
    cache.upload_rgba8(ctx.device(), ctx.queue(), 0x1002, 64, 64, &rgba_64);
    assert_eq!(cache.texture_mip_level_count(0x1002), Some(1));
    assert_eq!(cache.fallback_texture.mip_level_count(), 1);
}

#[test]
fn mipmap_npot_13x7_downsamples_cleanly_without_validation_error() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GPU context");
    let mut cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let mut rgba_13x7 = vec![0u8; 13 * 7 * 4];
    for (idx, chunk) in rgba_13x7.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        chunk[0] = ((idx * 17) % 255) as u8;
        chunk[1] = ((idx * 31) % 255) as u8;
        chunk[2] = ((idx * 53) % 255) as u8;
        chunk[3] = 255;
    }

    cache.upload_rgba8_with_mips(ctx.device(), ctx.queue(), 0x2001, 13, 7, &rgba_13x7);
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());

    assert_eq!(cache.texture_mip_level_count(0x2001), Some(4));
}

#[test]
fn alpha_weighted_downsample_preserves_bright_rgb_without_dark_halo_bleed() {
    // 2x2 block: 1 opaque bright pixel next to 3 transparent black pixels,
    // plus a second 2x2 block of 4 transparent pixels to verify unweighted fallback.
    let src: Vec<u8> = vec![
        // Row 0 (4x2):
        255, 200, 100, 255, // (0,0) opaque bright
        0, 0, 0, 0, // (1,0) transparent black
        200, 120, 40, 0, // (2,0) transparent colored
        100, 60, 20, 0, // (3,0) transparent colored
        // Row 1 (4x2):
        0, 0, 0, 0, // (0,1) transparent black
        0, 0, 0, 0, // (1,1) transparent black
        100, 60, 20, 0, // (2,1) transparent colored
        0, 0, 0, 0, // (3,1) transparent black
    ];

    let mut dst = Vec::new();
    let (dw, dh) = downsample_rgba8_2x2(&src, 4, 2, &mut dst);
    assert_eq!((dw, dh), (2, 1));
    assert_eq!(dst.len(), 8);

    // Block 0: RGB must remain (255, 200, 100) with no dark halo from transparent black neighbors.
    assert_eq!(&dst[0..3], &[255, 200, 100]);
    assert_eq!(dst[3], 64); // (255 + 2) / 4

    // Block 1: all alphas 0 -> unweighted mean of RGB.
    assert_eq!(&dst[4..8], &[100, 60, 20, 0]);
}
