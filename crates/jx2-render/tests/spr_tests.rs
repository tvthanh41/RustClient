//! Integration tests for `.spr` binary decoding with real Kingsoft Client data and edge case validation.

use jx2_render::spr::{DDS_HEADER_SIZE, DDS_MAGIC, SPR_MAGIC};
use jx2_render::{RenderError, SprFile};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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

fn build_test_dds_header(
    w: u32,
    h: u32,
    flags: u32,
    four_cc: [u8; 4],
    bpp: u32,
    r_mask: u32,
    a_mask: u32,
) -> Vec<u8> {
    let mut out = vec![0u8; DDS_HEADER_SIZE];
    out[0..4].copy_from_slice(&DDS_MAGIC);
    out[4..8].copy_from_slice(&124u32.to_le_bytes());
    out[12..16].copy_from_slice(&h.to_le_bytes());
    out[16..20].copy_from_slice(&w.to_le_bytes());
    out[76..80].copy_from_slice(&32u32.to_le_bytes());
    out[80..84].copy_from_slice(&flags.to_le_bytes());
    out[84..88].copy_from_slice(&four_cc);
    out[88..92].copy_from_slice(&bpp.to_le_bytes());
    out[92..96].copy_from_slice(&r_mask.to_le_bytes());
    out[104..108].copy_from_slice(&a_mask.to_le_bytes());
    out
}

struct TempSprDir(PathBuf);

impl TempSprDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("jx2_spr_vfs_test_{}_{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ui")).expect("create temp ui dir");
        Self(dir)
    }
}

impl Drop for TempSprDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn decode_frame_with_vfs_resolves_external_dds_and_classic_spr() {
    let temp = TempSprDir::new();
    let vfs = VirtualFileSystem::new(&temp.0, FindFileMode::DiskFirst);

    let classic_bytes = {
        let mut out = Vec::new();
        out.extend_from_slice(&SPR_MAGIC);
        out.extend_from_slice(&1u16.to_le_bytes()); // width
        out.extend_from_slice(&1u16.to_le_bytes()); // height
        out.extend_from_slice(&0u16.to_le_bytes()); // center_x
        out.extend_from_slice(&0u16.to_le_bytes()); // center_y
        out.extend_from_slice(&1u16.to_le_bytes()); // frame_count
        out.extend_from_slice(&256u16.to_le_bytes()); // color_count
        out.extend_from_slice(&1u16.to_le_bytes()); // directions
        out.extend_from_slice(&1u16.to_le_bytes()); // interval
        out.extend_from_slice(&[0u8; 12]); // reserved
        let mut palette = [0u8; 256 * 3];
        palette[3] = 10; // index 1: R
        palette[4] = 20; // index 1: G
        palette[5] = 30; // index 1: B
        out.extend_from_slice(&palette);
        out.extend_from_slice(&0u32.to_le_bytes()); // sproffs offset
        out.extend_from_slice(&11u32.to_le_bytes()); // sproffs length
        out.extend_from_slice(&1u16.to_le_bytes()); // fw
        out.extend_from_slice(&1u16.to_le_bytes()); // fh
        out.extend_from_slice(&0i16.to_le_bytes()); // ox
        out.extend_from_slice(&0i16.to_le_bytes()); // oy
        out.extend_from_slice(&[1, 255, 1]); // RLE: 1 pixel, alpha 255, palette index 1
        out
    };
    let classic_spr = SprFile::parse(&classic_bytes).expect("parse classic spr");
    let classic_frame = classic_spr
        .decode_frame_with_vfs(&vfs, 0, None)
        .expect("decode classic spr frame");
    assert_eq!(classic_frame.width, 1);
    assert_eq!(classic_frame.height, 1);
    assert_eq!(classic_frame.rgba, vec![10, 20, 30, 255]);

    let mut dds_spr_bytes = vec![0u8; 32 + 10];
    dds_spr_bytes[0..4].copy_from_slice(&SPR_MAGIC);
    dds_spr_bytes[12..14].copy_from_slice(&1u16.to_le_bytes());
    dds_spr_bytes[20..22].copy_from_slice(&1u16.to_le_bytes());
    dds_spr_bytes[36..38].copy_from_slice(&2u16.to_le_bytes());
    dds_spr_bytes[38..40].copy_from_slice(&1u16.to_le_bytes());
    let dds_spr = SprFile::parse(&dds_spr_bytes).expect("parse DDS-atlas spr");

    let mut dds_bytes = build_test_dds_header(2, 1, 0x41, [0; 4], 32, 0x00FF_0000, 0xFF00_0000);
    dds_bytes.extend_from_slice(&[10, 20, 30, 250, 40, 50, 60, 128]);
    std::fs::write(temp.0.join("ui").join("test_atlas.dds"), &dds_bytes)
        .expect("write external DDS");

    let dds_frame = dds_spr
        .decode_frame_with_vfs(&vfs, 0, Some(r"\ui\test_atlas.spr"))
        .expect("decode external DDS frame");
    assert_eq!(dds_frame.width, 2);
    assert_eq!(dds_frame.height, 1);
    assert_eq!(dds_frame.rgba, vec![30, 20, 10, 250, 60, 50, 40, 128]);

    assert!(matches!(
        dds_spr.decode_frame_with_vfs(&vfs, 0, None),
        Err(RenderError::UnsupportedSprFormat(_))
    ));
    assert!(matches!(
        dds_spr.decode_frame_with_vfs(&vfs, 0, Some(r"\ui\missing_atlas.spr")),
        Err(RenderError::UnsupportedTextureFormat(_))
    ));
}
