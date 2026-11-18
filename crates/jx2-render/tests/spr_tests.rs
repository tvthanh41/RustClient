//! Integration tests for `.spr` binary decoding with real Kingsoft Client data and edge case validation.

use jx2_render::{RenderError, SprFile};
use jx2_vfs::PakArchive;
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_ac1_real_pak_spr_parsing() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Real client directory not found, skipping real pak tests.");
        return;
    }

    // 1. spr.pak (0x022986ad - 3 frames, 72x38, dir=1)
    let spr_pak =
        PakArchive::open(client_path.join("data").join("spr.pak")).expect("Must open spr.pak");
    let entry_spr = spr_pak
        .find_entry(0x022986ad)
        .expect("Must find 0x022986ad in spr.pak");
    let spr_a = SprFile::parse(&spr_pak.read_entry(entry_spr).unwrap())
        .expect("Must parse spr.pak 0x022986ad");
    assert_eq!(spr_a.header.width, 72);
    assert_eq!(spr_a.header.height, 38);
    assert_eq!(spr_a.frame_count(), 3);
    assert_eq!(spr_a.palette().len(), 256);
    assert_eq!(spr_a.directions(), 1);
    assert!(!spr_a.is_dds_spr());

    // 2. uimage.pak (0x0039f62c - 1 frame, 36x36, uncompressed)
    let uimage_pak = PakArchive::open(client_path.join("data").join("uimage.pak"))
        .expect("Must open uimage.pak");
    let entry_uimg = uimage_pak
        .find_entry(0x0039f62c)
        .expect("Must find 0x0039f62c in uimage.pak");
    let spr_b = SprFile::parse(&uimage_pak.read_entry(entry_uimg).unwrap())
        .expect("Must parse uimage.pak 0x0039f62c");
    assert_eq!(spr_b.header.width, 36);
    assert_eq!(spr_b.header.height, 36);
    assert_eq!(spr_b.frame_count(), 1);
    assert_eq!(spr_b.palette().len(), 256);

    // 3. resource.pak (0x000fc809 - TYPE_FRAME multi-fragment, 60 frames, 64x64)
    let res_pak = PakArchive::open(client_path.join("data").join("resource.pak"))
        .expect("Must open resource.pak");
    let entry_res = res_pak
        .find_entry(0x000fc809)
        .expect("Must find 0x000fc809 in resource.pak");
    let spr_c = SprFile::parse(&res_pak.read_entry(entry_res).unwrap())
        .expect("Must parse resource.pak 0x000fc809");
    assert_eq!(spr_c.header.width, 64);
    assert_eq!(spr_c.header.height, 64);
    assert_eq!(spr_c.frame_count(), 60);
    assert_eq!(spr_c.directions(), 3);
}

#[test]
fn test_ac2_real_pak_spr_decoding() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return;
    }

    // Decode all frames of spr.pak (0x022986ad)
    let spr_pak = PakArchive::open(client_path.join("data").join("spr.pak")).unwrap();
    let entry_spr = spr_pak.find_entry(0x022986ad).unwrap();
    let spr_a = SprFile::parse(&spr_pak.read_entry(entry_spr).unwrap()).unwrap();
    let frames_a = spr_a
        .decode_all_frames()
        .expect("Must decode all frames of spr.pak 0x022986ad");
    assert_eq!(frames_a.len(), 3);
    for frame in &frames_a {
        assert_eq!(frame.width, 72);
        assert_eq!(frame.height, 38);
        assert_eq!(frame.rgba.len(), 72 * 38 * 4);
    }

    // Decode all 60 frames of resource.pak (0x000fc809)
    let res_pak = PakArchive::open(client_path.join("data").join("resource.pak")).unwrap();
    let entry_res = res_pak.find_entry(0x000fc809).unwrap();
    let spr_c = SprFile::parse(&res_pak.read_entry(entry_res).unwrap()).unwrap();
    let frames_c = spr_c
        .decode_all_frames()
        .expect("Must decode all 60 frames of resource.pak 0x000fc809");
    assert_eq!(frames_c.len(), 60);
    for (idx, frame) in frames_c.iter().enumerate() {
        assert_eq!(frame.width, 64, "Frame {} width must be 64", idx);
        assert_eq!(frame.height, 64, "Frame {} height must be 64", idx);
        assert_eq!(
            frame.rgba.len(),
            64 * 64 * 4,
            "Frame {} RGBA length must match",
            idx
        );
    }
}

#[test]
fn test_ac3_transparency_and_palette_colors() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return;
    }

    // Load spr.pak entry 0x0dd4b73c (24x24 icon with both transparent and opaque pixels)
    let spr_pak = PakArchive::open(client_path.join("data").join("spr.pak")).unwrap();
    let entry = spr_pak
        .find_entry(0x0dd4b73c)
        .expect("Must find 0x0dd4b73c in spr.pak");
    let spr = SprFile::parse(&spr_pak.read_entry(entry).unwrap()).unwrap();
    let frame = spr
        .decode_frame(0)
        .expect("Must decode frame 0 of 0x0dd4b73c");

    assert_eq!(frame.width, 24);
    assert_eq!(frame.height, 24);
    assert_eq!(frame.rgba.len(), 24 * 24 * 4);

    let mut trans_count = 0;
    let mut opaque_count = 0;

    for px in frame.rgba.as_chunks::<4>().0 {
        let alpha = px[3];
        if alpha == 0 {
            assert_eq!(
                *px,
                [0, 0, 0, 0],
                "Transparent pixels must have RGBA = [0, 0, 0, 0]"
            );
            trans_count += 1;
        } else {
            // Verify that this color matches at least one palette color
            let r = px[0];
            let g = px[1];
            let b = px[2];
            let matched = spr
                .palette()
                .iter()
                .any(|c| c.r == r && c.g == g && c.b == b);
            assert!(
                matched,
                "Rendered pixel ({}, {}, {}) must exist in palette",
                r, g, b
            );
            opaque_count += 1;
        }
    }

    assert_eq!(
        trans_count, 72,
        "Must contain exactly 72 transparent pixels"
    );
    assert_eq!(opaque_count, 504, "Must contain exactly 504 opaque pixels");
}

#[test]
fn test_ac4_edge_cases_and_corruption_resilience() {
    // 1. Truncated header (< 32 bytes)
    assert!(matches!(
        SprFile::parse(&[0u8; 31]),
        Err(RenderError::InvalidSprHeader(_))
    ));

    // 2. Bad magic signature
    let mut bad_magic = [0u8; 32];
    bad_magic[0..4].copy_from_slice(b"WAVE");
    assert!(matches!(
        SprFile::parse(&bad_magic),
        Err(RenderError::InvalidSprHeader(_))
    ));

    // 3. Out-of-bounds frame access
    let mut valid_header = [0u8; 32];
    valid_header[0..4].copy_from_slice(b"SPR\0");
    valid_header[12..14].copy_from_slice(&0u16.to_le_bytes()); // 0 frames
    valid_header[14..16].copy_from_slice(&0u16.to_le_bytes()); // 0 colors
    let empty_spr = SprFile::parse(&valid_header).expect("0 frames spr parses");
    assert!(matches!(
        empty_spr.decode_frame(0),
        Err(RenderError::SprFrameIndexOutOfBounds { index: 0, count: 0 })
    ));

    // 4. SPROFFS entry pointing beyond file size
    let mut bad_offset_spr = Vec::new();
    bad_offset_spr.extend_from_slice(b"SPR\0");
    bad_offset_spr.extend_from_slice(&64u16.to_le_bytes()); // w
    bad_offset_spr.extend_from_slice(&64u16.to_le_bytes()); // h
    bad_offset_spr.extend_from_slice(&0u16.to_le_bytes());
    bad_offset_spr.extend_from_slice(&0u16.to_le_bytes());
    bad_offset_spr.extend_from_slice(&1u16.to_le_bytes()); // 1 frame
    bad_offset_spr.extend_from_slice(&0u16.to_le_bytes()); // 0 colors
    bad_offset_spr.extend_from_slice(&1u16.to_le_bytes());
    bad_offset_spr.extend_from_slice(&1u16.to_le_bytes());
    bad_offset_spr.extend_from_slice(&[0u8; 12]); // reserved

    // SPROFFS: offset=100, length=50 (exceeds file)
    bad_offset_spr.extend_from_slice(&100u32.to_le_bytes());
    bad_offset_spr.extend_from_slice(&50u32.to_le_bytes());

    assert!(matches!(
        SprFile::parse(&bad_offset_spr),
        Err(RenderError::InvalidSprHeader(_))
    ));
}
