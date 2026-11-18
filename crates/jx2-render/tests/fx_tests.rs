//! Integration tests for Task-07-08: Visual Effects (3D Particle .3e, Blade Trails & Afterimages).

use std::path::Path;

use jx2_render::{
    catmull_rom_midpoint, AfterimageTrail, BladeBinaryFile, BladeRibbonVertex, BladeTrail,
    BladeTrailConfig, Effect3eFile, BLADE_BINARY_MAGIC,
};
use jx2_vfs::PakArchive;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_ac1_real_client_3e_effects_parsing() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    }

    let image_pak = client_path.join("data").join("image.pak");
    if !image_pak.exists() {
        return;
    }
    let pak = PakArchive::open(&image_pak).expect("Must open image.pak");

    // 1. Check 主角升级.3e (hash 0xfd8cfd9a)
    let hash_upgrade = 0xfd8cfd9a;
    let data_upgrade = pak
        .read_file_by_hash(hash_upgrade)
        .expect("Read 主角升级.3e");
    let fx_upgrade = Effect3eFile::parse(&data_upgrade).expect("Parse 主角升级.3e");

    assert_eq!(fx_upgrade.version, 0);
    assert_eq!(fx_upgrade.duration_ms, 1000);
    assert_eq!(
        fx_upgrade.emitters.len(),
        16,
        "主角升级.3e must have exactly 16 emitters"
    );

    // Check Emitter 0: type 6 (Billboard/Sprite), verify SPR path
    let emitter0 = &fx_upgrade.emitters[0];
    assert_eq!(emitter0.emitter_type, 6);
    assert!(emitter0.spr_path.is_some());
    let spr = emitter0.spr_path.as_ref().unwrap();
    assert!(spr.contains("SPR"), "SPR path must contain 'SPR': {}", spr);
    assert_eq!(emitter0.tracks.pos_times.len(), 4);
    assert_eq!(emitter0.tracks.scale_times.len(), 3);
    assert_eq!(emitter0.tracks.color_times.len(), 4);
    assert_eq!(emitter0.tracks.alpha_times.len(), 1);

    // 2. Check 技能招式发.3e (hash 0x2c1fbc11)
    let hash_cast = 0x2c1fbc11;
    let data_cast = pak
        .read_file_by_hash(hash_cast)
        .expect("Read 技能招式发.3e");
    let fx_cast = Effect3eFile::parse(&data_cast).expect("Parse 技能招式发.3e");
    assert_eq!(fx_cast.emitters.len(), 1);
    assert_eq!(fx_cast.duration_ms, 195);
    assert_eq!(fx_cast.emitters[0].tracks.color_times.len(), 5);
    assert_eq!(fx_cast.emitters[0].tracks.velocity_times.len(), 3);

    // 3. Check 技能招式被.3e (hash 0x40b358da)
    let hash_hit = 0x40b358da;
    let data_hit = pak.read_file_by_hash(hash_hit).expect("Read 技能招式被.3e");
    let fx_hit = Effect3eFile::parse(&data_hit).expect("Parse 技能招式被.3e");
    assert_eq!(fx_hit.emitters.len(), 2);
    assert_eq!(fx_hit.duration_ms, 273);

    // 4. Check 主角上线.3e (hash 0xd4a5cbfc)
    let hash_login = 0xd4a5cbfc;
    let data_login = pak.read_file_by_hash(hash_login).expect("Read 主角上线.3e");
    let fx_login = Effect3eFile::parse(&data_login).expect("Parse 主角上线.3e");
    assert_eq!(
        fx_login.emitters.len(),
        7,
        "主角上线.3e must have 7 emitters"
    );
    assert_eq!(fx_login.duration_ms, 2000);
}

#[test]
fn test_ac2_blade_trail_parsing_and_catmull_rom() {
    // 1. INI Format parsing
    let blade_ini = b"[Main]\r\nLifeTime=300\r\nTexture=\\image\\effect\\sfx\\blade01.spr\r\n";
    let config = BladeTrailConfig::parse_ini(blade_ini).expect("Parse INI blade");
    assert_eq!(config.lifetime_ms, 300.0);
    assert_eq!(config.texture_path, r"\image\effect\sfx\blade01.spr");

    // 2. Binary Format parsing
    let mut bin = Vec::new();
    bin.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
    bin.extend_from_slice(&[0u8; 24]);
    bin.extend_from_slice(&1u32.to_le_bytes()); // 1 frame
    let mut frame = [0u8; 148];
    frame[0x28..0x2c].copy_from_slice(&100.0f32.to_le_bytes());
    frame[0x2c..0x30].copy_from_slice(&200.0f32.to_le_bytes());
    frame[0x30..0x34].copy_from_slice(&300.0f32.to_le_bytes());
    frame[0x34..0x38].copy_from_slice(&10.0f32.to_le_bytes());
    frame[0x38..0x3c].copy_from_slice(&20.0f32.to_le_bytes());
    frame[0x3c..0x40].copy_from_slice(&30.0f32.to_le_bytes());
    bin.extend_from_slice(&frame);

    let bin_file = BladeBinaryFile::parse(&bin).expect("Parse binary blade");
    assert_eq!(bin_file.frames.len(), 1);
    assert_eq!(bin_file.frames[0].tip, [100.0, 200.0, 300.0]);
    assert_eq!(bin_file.frames[0].base, [10.0, 20.0, 30.0]);

    // 3. Catmull-Rom midpoint calculation exact formula:
    // P_mid = -0.0625 * P0 + 0.5625 * P1 + 0.5625 * P2 - 0.0625 * P3
    let p0 = [10.0, 0.0, 0.0];
    let p1 = [20.0, 10.0, 0.0];
    let p2 = [40.0, 20.0, 0.0];
    let p3 = [50.0, 30.0, 0.0];

    let mid = catmull_rom_midpoint(p0, p1, p2, p3);
    let expected_x = -0.0625 * 10.0 + 0.5625 * 20.0 + 0.5625 * 40.0 - 0.0625 * 50.0;
    let expected_y = -0.0625 * 0.0 + 0.5625 * 10.0 + 0.5625 * 20.0 - 0.0625 * 30.0;
    assert!((mid[0] - expected_x).abs() < 1e-5);
    assert!((mid[1] - expected_y).abs() < 1e-5);

    // 4. Ribbon mesh generation
    let mut trail = BladeTrail::new(config);
    trail.push_sample([0.0, 0.0, 0.0], [0.0, 0.0, -5.0], 100.0);
    trail.push_sample([10.0, 5.0, 0.0], [10.0, 5.0, -5.0], 150.0);
    trail.push_sample([25.0, 15.0, 0.0], [25.0, 15.0, -5.0], 200.0);
    trail.push_sample([40.0, 30.0, 0.0], [40.0, 30.0, -5.0], 250.0);

    let vertices: Vec<BladeRibbonVertex> = trail.generate_ribbon_mesh(260.0);
    assert!(!vertices.is_empty());
    // All vertices must have valid position, UV and color
    for v in &vertices {
        assert!(v.uv[0] >= 0.0 && v.uv[0] <= 1.0);
        assert!(v.uv[1] >= 0.0 && v.uv[1] <= 1.0);
        assert!(v.color[3] >= 0.0 && v.color[3] <= 1.0);
    }
}

#[test]
fn test_ac3_afterimage_trail_circular_buffer_and_alpha() {
    let mut trail = AfterimageTrail::<String>::new(4, 40.0);

    // Insert 4 snapshots separated by >= 40ms
    assert!(trail.push_snapshot("Ghost0".into(), 0.0));
    assert!(!trail.push_snapshot("TooSoon".into(), 20.0)); // < 40ms
    assert!(trail.push_snapshot("Ghost1".into(), 50.0));
    assert!(trail.push_snapshot("Ghost2".into(), 100.0));
    assert!(trail.push_snapshot("Ghost3".into(), 150.0));

    assert_eq!(trail.len(), 4);

    // Push 5th snapshot: must evict Ghost0 and keep capacity 4
    assert!(trail.push_snapshot("Ghost4".into(), 200.0));
    assert_eq!(trail.len(), 4);

    // Verify alpha calculation formula: ((i + 1) * 255) / (count + 1)
    // For count = 4:
    // i = 0: (1 * 255) / 5 = 51
    // i = 1: (2 * 255) / 5 = 102
    // i = 2: (3 * 255) / 5 = 153
    // i = 3: (4 * 255) / 5 = 204
    assert_eq!(AfterimageTrail::<String>::snapshot_alpha_u8(0, 4), 51);
    assert_eq!(AfterimageTrail::<String>::snapshot_alpha_u8(1, 4), 102);
    assert_eq!(AfterimageTrail::<String>::snapshot_alpha_u8(2, 4), 153);
    assert_eq!(AfterimageTrail::<String>::snapshot_alpha_u8(3, 4), 204);

    let active: Vec<(&String, f32)> = trail.iter_with_alpha().collect();
    assert_eq!(active.len(), 4);
    assert_eq!(active[0].0, "Ghost1");
    assert_eq!(active[1].0, "Ghost2");
    assert_eq!(active[2].0, "Ghost3");
    assert_eq!(active[3].0, "Ghost4");

    assert!((active[0].1 - (51.0 / 255.0)).abs() < 1e-4);
    assert!((active[3].1 - (204.0 / 255.0)).abs() < 1e-4);
}

#[test]
fn test_error_resilience_and_edge_cases() {
    // Truncated .3e header
    let short_bytes = [0u8; 16];
    assert!(Effect3eFile::parse(&short_bytes).is_err());

    // Invalid magic .3e
    let bad_magic = b"badm0000000000000000000000000000";
    assert!(Effect3eFile::parse(bad_magic).is_err());

    // Truncated .blade binary
    let short_blade = [0u8; 10];
    assert!(BladeBinaryFile::parse(&short_blade).is_err());

    // Bad blade magic
    let mut bad_blade = [0u8; 32];
    bad_blade[0..4].copy_from_slice(&0x12345678u32.to_le_bytes());
    assert!(BladeBinaryFile::parse(&bad_blade).is_err());
}
