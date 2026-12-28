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
    assert_eq!(emitter0.tracks.rotation_y_times.len(), 3);
    assert_eq!(emitter0.tracks.color_times.len(), 4);
    assert_eq!(emitter0.tracks.visibility_times.len(), 1);

    // 2. Check 技能招式发.3e (hash 0x2c1fbc11)
    let hash_cast = 0x2c1fbc11;
    let data_cast = pak
        .read_file_by_hash(hash_cast)
        .expect("Read 技能招式发.3e");
    let fx_cast = Effect3eFile::parse(&data_cast).expect("Parse 技能招式发.3e");
    assert_eq!(fx_cast.emitters.len(), 1);
    assert_eq!(fx_cast.duration_ms, 195);
    assert_eq!(fx_cast.emitters[0].tracks.color_times.len(), 5);
    assert_eq!(fx_cast.emitters[0].tracks.scale_xyz_times.len(), 3);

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

    // 2. Binary Format parsing (+0x08 num_frames, +0x0c data_offset = 0x20, stride 0x94)
    let mut bin = Vec::new();
    bin.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
    bin.extend_from_slice(&[0u8; 4]);
    bin.extend_from_slice(&1u32.to_le_bytes()); // num_frames at +0x08
    bin.extend_from_slice(&0x20u32.to_le_bytes()); // data_offset at +0x0c
    bin.extend_from_slice(&[0u8; 16]);
    let mut frame = [0u8; 0x94];
    frame[0x00..0x04].copy_from_slice(&77u32.to_le_bytes());
    frame[0x28..0x2c].copy_from_slice(&100.0f32.to_le_bytes());
    frame[0x2c..0x30].copy_from_slice(&200.0f32.to_le_bytes());
    frame[0x30..0x34].copy_from_slice(&300.0f32.to_le_bytes());
    frame[0x34..0x38].copy_from_slice(&10.0f32.to_le_bytes());
    frame[0x38..0x3c].copy_from_slice(&20.0f32.to_le_bytes());
    frame[0x3c..0x40].copy_from_slice(&30.0f32.to_le_bytes());
    bin.extend_from_slice(&frame);

    let bin_file = BladeBinaryFile::parse(&bin).expect("Parse binary blade");
    assert_eq!(bin_file.frames.len(), 1);
    assert_eq!(bin_file.frames[0].time_or_flag, 77);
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
fn blade_binary_rejects_legacy_0x1c_header_layout() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
    buf.extend_from_slice(&[0u8; 24]); // +0x08..+0x10 are zero (data_offset = 0)
    buf.extend_from_slice(&1u32.to_le_bytes()); // legacy num_frames at +0x1c
    buf.extend_from_slice(&[0u8; 0x94]);
    assert!(BladeBinaryFile::parse(&buf).is_err());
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

#[test]
fn test_3e_emitter_types_1_to_6_spr_path_and_common_fields() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(jx2_render::EFFECT_3E_MAGIC_3DE);
    bytes.extend_from_slice(&0u32.to_le_bytes()); // version
    bytes.extend_from_slice(&6u32.to_le_bytes()); // num_emitters
    bytes.extend_from_slice(&1200u32.to_le_bytes()); // duration_ms
    bytes.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    bytes.extend_from_slice(&[0u8; 12]); // header padding to 32 bytes

    for emitter_type in 1u8..=6u8 {
        let def_size = if emitter_type == 6 { 440 } else { 144 };
        let mut def = vec![0u8; def_size];
        def[0] = emitter_type;
        let name = format!("emit_{emitter_type}");
        def[4..4 + name.len()].copy_from_slice(name.as_bytes());
        let base_offset = [
            f32::from(emitter_type) * 1.0,
            f32::from(emitter_type) * 2.0,
            f32::from(emitter_type) * 3.0,
        ];
        def[0x24..0x28].copy_from_slice(&base_offset[0].to_le_bytes());
        def[0x28..0x2c].copy_from_slice(&base_offset[1].to_le_bytes());
        def[0x2c..0x30].copy_from_slice(&base_offset[2].to_le_bytes());
        let base_size = [
            10.0 + f32::from(emitter_type),
            20.0 + f32::from(emitter_type),
        ];
        def[0x30..0x34].copy_from_slice(&base_size[0].to_le_bytes());
        def[0x34..0x38].copy_from_slice(&base_size[1].to_le_bytes());
        let spr = format!("\\image\\effect\\sfx\\type{emitter_type}.spr");
        def[0x44..0x44 + spr.len()].copy_from_slice(spr.as_bytes());
        let flags = 0x100u32 + u32::from(emitter_type);
        def[0x84..0x88].copy_from_slice(&flags.to_le_bytes());

        if emitter_type == 6 {
            let mesh = b"\\effect\\mesh\\sword.mesh";
            def[0x90..0x90 + mesh.len()].copy_from_slice(mesh);
            let ani = b"\\effect\\ani\\sword.ani";
            def[0x130..0x130 + ani.len()].copy_from_slice(ani);
        }
        bytes.extend_from_slice(&def);
    }

    // 6 empty keyframe track headers (24 bytes each)
    bytes.extend_from_slice(&[0u8; 6 * 24]);

    let parsed = Effect3eFile::parse(&bytes).expect("parse 6-emitter .3e");
    assert_eq!(parsed.emitters.len(), 6);
    for (idx, emitter) in parsed.emitters.iter().enumerate() {
        let t = (idx + 1) as u8;
        assert_eq!(emitter.emitter_type, t);
        assert_eq!(emitter.name, format!("emit_{t}"));
        assert_eq!(
            emitter.base_offset,
            [f32::from(t), f32::from(t) * 2.0, f32::from(t) * 3.0]
        );
        assert_eq!(
            emitter.base_size,
            [10.0 + f32::from(t), 20.0 + f32::from(t)]
        );
        assert_eq!(
            emitter.spr_path.as_deref(),
            Some(format!("\\image\\effect\\sfx\\type{t}.spr").as_str())
        );
        assert_eq!(emitter.flags, 0x100 + u32::from(t));
        if t == 6 {
            assert_eq!(
                emitter.mesh_path.as_deref(),
                Some("\\effect\\mesh\\sword.mesh")
            );
            assert_eq!(
                emitter.ani_path.as_deref(),
                Some("\\effect\\ani\\sword.ani")
            );
        } else {
            assert_eq!(emitter.mesh_path, None);
            assert_eq!(emitter.ani_path, None);
        }
    }
}

#[test]
fn test_real_client_non_type6_3e_emitters_extract_spr_path() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let image_pak = client_path.join("data").join("image.pak");
    if !image_pak.exists() {
        eprintln!(
            "Skipping real client test: {} not found",
            image_pak.display()
        );
        return;
    }
    let pak = PakArchive::open(&image_pak).expect("Must open image.pak");

    // Verify real `.3e` files containing non-type-6 emitters extract `+0x44` spr_path.
    let mut non_type6_with_spr = 0usize;
    for hash in [0xfd8cfd9a, 0x2c1fbc11, 0x40b358da, 0xd4a5cbfc] {
        let data = pak.read_file_by_hash(hash).expect("Read real .3e");
        let fx = Effect3eFile::parse(&data).expect("Parse real .3e");
        for emitter in &fx.emitters {
            if emitter.emitter_type != 6 && emitter.spr_path.is_some() {
                non_type6_with_spr += 1;
            }
        }
    }
    assert!(
        non_type6_with_spr > 0,
        "expected at least one non-type-6 emitter with +0x44 spr_path in real PAK .3e files"
    );
}

#[test]
fn test_3e_unterminated_spr_path_bounded_at_0x84() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(jx2_render::EFFECT_3E_MAGIC_3DE);
    bytes.extend_from_slice(&0u32.to_le_bytes()); // version
    bytes.extend_from_slice(&2u32.to_le_bytes()); // num_emitters
    bytes.extend_from_slice(&500u32.to_le_bytes()); // duration_ms
    bytes.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    bytes.extend_from_slice(&[0u8; 12]); // header padding to 32 bytes

    // Emitter 1 (non-type-6, 144 bytes): fill entire 64-byte spr_path slot [0x44..0x84] with non-NUL bytes
    // and populate flags [0x84..0x88] with non-NUL ASCII bytes to verify parsing stops at 0x84.
    let mut def1 = vec![0u8; 144];
    def1[0] = 1;
    def1[4..9].copy_from_slice(b"emit1");
    def1[0x44..0x84].fill(b'a');
    def1[0x84..0x88].copy_from_slice(b"FLG1");
    bytes.extend_from_slice(&def1);

    // Emitter 2 (type-6, 440 bytes): fill [0x44..0x84] with non-NUL bytes and populate flags/mesh/ani.
    let mut def6 = vec![0u8; 440];
    def6[0] = 6;
    def6[4..9].copy_from_slice(b"emit6");
    def6[0x44..0x84].fill(b'b');
    def6[0x84..0x88].copy_from_slice(b"FLG6");
    def6[0x90..0x9a].copy_from_slice(b"blade.mesh");
    def6[0x130..0x139].copy_from_slice(b"blade.ani");
    bytes.extend_from_slice(&def6);

    // 2 * 6 empty keyframe track counts
    bytes.extend_from_slice(&[0u8; 2 * 24]);

    let parsed = Effect3eFile::parse(&bytes).expect("parse unterminated spr_path .3e");
    assert_eq!(parsed.emitters.len(), 2);

    assert_eq!(
        parsed.emitters[0].spr_path.as_deref(),
        Some("a".repeat(64).as_str())
    );
    assert_eq!(parsed.emitters[0].flags, u32::from_le_bytes(*b"FLG1"));

    assert_eq!(
        parsed.emitters[1].spr_path.as_deref(),
        Some("b".repeat(64).as_str())
    );
    assert_eq!(parsed.emitters[1].flags, u32::from_le_bytes(*b"FLG6"));
    assert_eq!(parsed.emitters[1].mesh_path.as_deref(), Some("blade.mesh"));
    assert_eq!(parsed.emitters[1].ani_path.as_deref(), Some("blade.ani"));
}

#[test]
fn test_3e_color_bias_and_bright_additive_flags() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(jx2_render::EFFECT_3E_MAGIC_3DE);
    bytes.extend_from_slice(&0u32.to_le_bytes()); // version
    bytes.extend_from_slice(&2u32.to_le_bytes()); // num_emitters
    bytes.extend_from_slice(&400u32.to_le_bytes()); // duration_ms
    bytes.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    bytes.extend_from_slice(&[0u8; 12]);

    // Emitter 0: negative signed color_bias (-64 = 0xC0) and flags & 0xff == 3.
    let mut def0 = vec![0u8; 144];
    def0[0x00] = 1;
    def0[0x01] = (-64i8) as u8;
    def0[0x84..0x88].copy_from_slice(&0x0103u32.to_le_bytes());
    bytes.extend_from_slice(&def0);

    // Emitter 1: positive signed color_bias (+64) and flags & 0xff == 1 (not bright additive).
    let mut def1 = vec![0u8; 144];
    def1[0x00] = 2;
    def1[0x01] = 64u8;
    def1[0x84..0x88].copy_from_slice(&0x0101u32.to_le_bytes());
    bytes.extend_from_slice(&def1);

    bytes.extend_from_slice(&[0u8; 2 * 24]);

    let parsed = Effect3eFile::parse(&bytes).expect("parse color_bias .3e");
    assert_eq!(parsed.emitters[0].color_bias, -64);
    assert!(parsed.emitters[0].is_bright_additive());
    assert_eq!(parsed.emitters[1].color_bias, 64);
    assert!(!parsed.emitters[1].is_bright_additive());
}

#[test]
fn weather_table_parses_kweather_rain_and_snow_classes() {
    use jx2_render::{WeatherKind, WeatherTable};

    let ini = concat!(
        "[Weather000]\r\n",
        "ParticleNum=0\r\n",
        "[Weather001]\r\n",
        "LifeTimeMin=500\r\n",
        "LifeTimeMax=1200\r\n",
        "ParticleNum=180\r\n",
        "DownSpeed=420\r\n",
        "WindSpeed=-95\r\n",
        "FlareTime=2.5\r\n",
        "LenRate=1.5\r\n",
        "[Weather002]\r\n",
        "LifeTime=3000\r\n",
        "ParticleNum=90\r\n",
        "DownSpeed=45\r\n",
        "WindSpeed=12\r\n",
    );
    let table = WeatherTable::parse_ini(ini.as_bytes());

    let clear = table.get(0).expect("Weather000");
    assert_eq!(clear.kind, WeatherKind::None);

    let rain = table.get(1).expect("Weather001");
    assert_eq!(rain.kind, WeatherKind::Rain);
    assert!((rain.life_time_min - 500.0).abs() < 1e-4);
    assert!((rain.life_time_max - 1200.0).abs() < 1e-4);
    assert!((rain.flare_time - 2.5).abs() < 1e-4);
    assert!((rain.len_rate - 1.5).abs() < 1e-4);

    let snow = table.get(2).expect("Weather002");
    assert_eq!(snow.kind, WeatherKind::Snow);
    assert!((snow.life_time_min - 3000.0).abs() < 1e-4);
    assert!((snow.life_time_max - 3000.0).abs() < 1e-4);
    assert_eq!(snow.particle_num, 90);
}
